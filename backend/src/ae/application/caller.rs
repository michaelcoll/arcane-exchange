use crate::application::error::AppError;
use crate::domain::card_image::CardImages;
use crate::domain::inclusion_rate::InclusionRate;
use crate::domain::language_code::LanguageCode;
use crate::domain::price::FullPriceGuide;
use crate::domain::set_name::SetCode;
use async_trait::async_trait;
use chrono::NaiveDate;
use futures::Stream;
use std::fmt::{Display, Formatter};
use std::pin::Pin;
use uuid::Uuid;

#[cfg(test)]
use mockall::automock;

#[async_trait]
#[cfg_attr(test, automock)]
pub trait CardMarketCaller: Send + Sync {
    async fn get_price_guides(&self) -> Result<(NaiveDate, Vec<FullPriceGuide>), AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait MtgJsonCaller: Send + Sync {
    /// Every sealed product of every set MTGJSON lists, whatever its category: filtering is the
    /// caller's job.
    async fn get_sealed_products(&self) -> Result<Vec<MtgJsonSealedProduct>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait TcgPlayerCaller: Send + Sync {
    /// The 1000 × 1000 image of the product, converted to WebP, or `None` when TCGplayer has none
    /// for it. A technical failure (timeout, 5xx) is an error.
    async fn get_product_image(&self, product_id: u32) -> Result<Option<Vec<u8>>, AppError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MtgJsonSealedProduct {
    pub uuid: Uuid,
    /// The code of the set MTGJSON files the product under.
    pub set_code: String,
    /// The MTGJSON category (`booster_pack`, `booster_box`, `deck`...).
    pub category: String,
    pub subtype: Option<String>,
    /// The English name.
    pub name: String,
    pub tcgplayer_product_id: Option<u32>,
    pub cardmarket_product_id: Option<u32>,
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait EdhRecCaller: Send + Sync {
    /// The inclusion rate of the card named `card_name` (English name; the front face for a
    /// double-faced card), or `None` when EDHREC has no page for it. A technical failure (timeout,
    /// 5xx, unexpected page) is an error.
    async fn get_inclusion_rate(
        &self,
        card_name: String,
    ) -> Result<Option<InclusionRate>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait ScryfallCaller: Send + Sync {
    async fn get_card_market_id(&self, id: Uuid) -> Result<Option<u32>, AppError>;

    /// The card's `normal` images (488 × 680), converted to WebP, or `None` when Scryfall does not know the
    /// card or has no image for it. A technical failure (timeout, 5xx, rate limit) is an error.
    async fn get_card_images(&self, id: Uuid) -> Result<Option<CardImages>, AppError>;

    /// Every object of the `all_cards` bulk, in the order Scryfall gives them, read as a stream so the
    /// ~2 GB file is never held in memory. The objects are only decoded: filtering is the caller's job.
    /// A failure while reading (network, truncated or malformed file) ends the stream with an error.
    async fn stream_bulk_cards(&self) -> Result<ScryfallBulkCardStream, AppError>;
}

pub type ScryfallBulkCardStream =
    Pin<Box<dyn Stream<Item = Result<ScryfallBulkCard, AppError>> + Send>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScryfallBulkCard {
    pub scryfall_id: Uuid,
    pub set_code: String,
    pub set_name: String,
    /// `token` for the set of a token (`tmkm`), whatever its code.
    pub set_type: String,
    pub collector_number: String,
    pub language: String,
    pub layout: String,
    pub rarity: String,
    pub released_at: NaiveDate,
    /// The English name.
    pub name: String,
    /// The name as printed, only on a card not printed in English. Empty on a multi-face card:
    /// Scryfall puts it on the faces then.
    pub printed_name: Option<String>,
    /// The faces of a multi-face card (transform, modal, split...), empty on a single-face one.
    pub faces: Vec<ScryfallBulkCardFace>,
    pub cardmarket_id: Option<u32>,
    pub digital: bool,
    /// The `normal` image of the object, its front face on a double-faced card.
    pub image_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScryfallBulkCardFace {
    /// The English name of the face.
    pub name: String,
    /// The name of the face as printed, only on a card not printed in English.
    pub printed_name: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GathererLookup {
    /// The images as served by Gatherer (WebP), whatever their size.
    Found(CardImages),
    /// Gatherer does not have the card, or not all its faces: the next source is tried.
    NotFound(GathererMiss),
}

/// Why Gatherer does not have a card, as logged when a card falls back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GathererMiss {
    /// 404 on the card page.
    NoPage,
    /// The page has no `og:image`.
    NoImageOnPage,
    /// 404 on the front image.
    NoImage,
    /// A double-faced card whose page gives no back image.
    NoBackOnPage,
    /// 404 on the back image.
    NoBack,
}

impl Display for GathererMiss {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            GathererMiss::NoPage => "page not found",
            GathererMiss::NoImageOnPage => "no image on the page",
            GathererMiss::NoImage => "image not found",
            GathererMiss::NoBackOnPage => "no back on the page",
            GathererMiss::NoBack => "back image not found",
        })
    }
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait GathererCaller: Send + Sync {
    /// The card's images in `language_code`, or why Gatherer does not have them. A
    /// technical failure (timeout, 5xx, rate limit) is an error.
    async fn get_card(
        &self,
        set_code: SetCode,
        collector_number: String,
        language_code: LanguageCode,
        name: String,
    ) -> Result<GathererLookup, AppError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gatherer_miss_reads_as_a_log_reason() {
        let reasons = [
            GathererMiss::NoPage,
            GathererMiss::NoImageOnPage,
            GathererMiss::NoImage,
            GathererMiss::NoBackOnPage,
            GathererMiss::NoBack,
        ]
        .map(|miss| miss.to_string());

        assert_eq!(
            reasons,
            [
                "page not found",
                "no image on the page",
                "image not found",
                "no back on the page",
                "back image not found",
            ]
        );
    }
}
