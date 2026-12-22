use crate::application::error::AppError;
use crate::domain::card::ImpressionId;
use crate::domain::error::FunctionalError;
use crate::domain::language_code::LanguageCode;
use crate::domain::purchase::{
    ProfitabilityBasis, Purchase, PurchaseContentLine, PurchaseDetail, PurchaseEditRequest,
    PurchaseImpressionFilter, PurchaseKind, PurchaseKindFilter, PurchaseListItem, PurchasedCard,
    SealedProductRequest, SealedProductSource, SealedProductType,
};
use crate::domain::set_name::SetCode;
use crate::infrastructure::adapter_in::collection::dto::card_image_urls;
use crate::infrastructure::adapter_in::product_image_url;
use crate::infrastructure::adapter_in::{SetInfoResponse, default_page_size};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS, ToSchema)]
#[serde(rename = "SealedProductType", rename_all = "SCREAMING_SNAKE_CASE")]
#[ts(export)]
pub enum SealedProductTypeParam {
    Booster,
    Display,
    Bundle,
    PrereleasePack,
    PreconstructedDeck,
}

impl From<SealedProductTypeParam> for SealedProductType {
    fn from(param: SealedProductTypeParam) -> Self {
        match param {
            SealedProductTypeParam::Booster => SealedProductType::Booster,
            SealedProductTypeParam::Display => SealedProductType::Display,
            SealedProductTypeParam::Bundle => SealedProductType::Bundle,
            SealedProductTypeParam::PrereleasePack => SealedProductType::PrereleasePack,
            SealedProductTypeParam::PreconstructedDeck => SealedProductType::PreconstructedDeck,
        }
    }
}

impl From<SealedProductType> for SealedProductTypeParam {
    fn from(product_type: SealedProductType) -> Self {
        match product_type {
            SealedProductType::Booster => SealedProductTypeParam::Booster,
            SealedProductType::Display => SealedProductTypeParam::Display,
            SealedProductType::Bundle => SealedProductTypeParam::Bundle,
            SealedProductType::PrereleasePack => SealedProductTypeParam::PrereleasePack,
            SealedProductType::PreconstructedDeck => SealedProductTypeParam::PreconstructedDeck,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS, ToSchema)]
#[serde(rename = "PurchaseKind", rename_all = "snake_case")]
#[ts(export)]
pub enum PurchaseKindResponse {
    SealedProduct,
    SingleCard,
}

/// The `kind` query parameter of the list of Purchases.
#[derive(Debug, Clone, Copy, Deserialize, TS, ToSchema)]
#[serde(rename = "PurchaseKindFilter", rename_all = "snake_case")]
#[ts(export)]
pub enum PurchaseKindFilterParam {
    SealedProduct,
    SingleCard,
}

impl From<PurchaseKindFilterParam> for PurchaseKindFilter {
    fn from(param: PurchaseKindFilterParam) -> Self {
        match param {
            PurchaseKindFilterParam::SealedProduct => PurchaseKindFilter::SealedProduct,
            PurchaseKindFilterParam::SingleCard => PurchaseKindFilter::SingleCard,
        }
    }
}

#[derive(Debug, Serialize, TS, ToSchema)]
#[serde(rename = "PurchasedCard")]
#[ts(export)]
pub struct PurchasedCardResponse {
    pub set: SetInfoResponse,
    pub collector_number: String,
    pub language_code: String,
    pub name: String,
    /// Front image, relative to the frontend (e.g. `/card-images/FDN_1_EN.webp?v=gatherer`);
    /// `null` while the card's image is pending.
    pub image_url: Option<String>,
    /// Back image of a double-faced card, like `image_url`; `null` for a single-faced card.
    pub image_back_url: Option<String>,
}

impl From<PurchasedCard> for PurchasedCardResponse {
    fn from(card: PurchasedCard) -> Self {
        let (image_url, image_back_url) = card_image_urls(&card.id, card.image);

        Self {
            set: card.set.into(),
            collector_number: card.id.impression.collector_number,
            language_code: card.id.language_code.to_string(),
            name: card.name,
            image_url,
            image_back_url,
        }
    }
}

#[derive(Debug, Serialize, TS, ToSchema)]
#[serde(rename = "Purchase")]
#[ts(export)]
pub struct PurchaseResponse {
    pub id: String,
    pub kind: PurchaseKindResponse,
    /// Amount paid, in cents; 0 for an offered sealed product.
    pub amount_cents: u32,
    /// Day of the purchase, `YYYY-MM-DD`.
    #[ts(type = "string")]
    #[schema(value_type = String, format = Date)]
    pub purchased_on: NaiveDate,
    /// Sealed product only.
    #[schema(value_type = SealedProductTypeParam, required = false)]
    pub product_type: Option<SealedProductTypeParam>,
    /// Sealed product only: the optional name the player gave it.
    pub name: Option<String>,
    /// Sealed product only.
    #[schema(value_type = SetInfoResponse, required = false)]
    pub set: Option<SetInfoResponse>,
    /// Sealed product only: the Product reference it is linked to; `null` for a product the
    /// player typed in.
    pub product_reference_id: Option<String>,
    /// Sealed product only: image of the Product reference it is linked to, relative to the
    /// frontend (e.g. `/product-images/{id}.webp`); `null` for a product the player typed in, or
    /// while the reference has no image.
    pub image_url: Option<String>,
    /// Single card only.
    #[schema(value_type = PurchasedCardResponse, required = false)]
    pub card: Option<PurchasedCardResponse>,
    /// Single card only: whether the copies are foil.
    pub foil: Option<bool>,
    /// Single card only: the copies bought.
    pub quantity: Option<u32>,
    /// Sealed product, in a list only: the cards attached to it, counting the quantities. A
    /// product is opened from its first card.
    pub cards_count: Option<u32>,
    /// Sealed product, in a list only: the profitability against the amount, in cents, negative
    /// when it is worth less than was paid; computed like the one of the purchase detail. `null`
    /// for a closed product without Sealed value, and for an opened one none of whose cards has a
    /// trend price.
    pub profitability_cents: Option<i64>,
    /// The profitability as a percentage of the amount of the Purchase; `null` like the cents, and
    /// for an offered product (an amount of 0), which still has the cents and the basis.
    pub profitability_percent: Option<f64>,
    /// What the profitability is read on; `null` like the cents.
    #[schema(value_type = ProfitabilityBasisResponse, required = false)]
    pub profitability_basis: Option<ProfitabilityBasisResponse>,
}

impl From<PurchaseListItem> for PurchaseResponse {
    fn from(item: PurchaseListItem) -> Self {
        let profitability = item.profitability();
        Self {
            cards_count: item.summary.map(|summary| summary.cards_count),
            profitability_cents: profitability.map(|p| p.cents),
            profitability_percent: profitability.and_then(|p| p.percent),
            profitability_basis: profitability.map(|p| p.basis.into()),
            ..item.purchase.into()
        }
    }
}

impl From<Purchase> for PurchaseResponse {
    fn from(purchase: Purchase) -> Self {
        let response = Self {
            id: purchase.id.to_string(),
            kind: PurchaseKindResponse::SealedProduct,
            amount_cents: purchase.amount.cents(),
            purchased_on: purchase.purchased_on,
            product_type: None,
            name: None,
            set: None,
            product_reference_id: None,
            image_url: None,
            card: None,
            foil: None,
            quantity: None,
            cards_count: None,
            profitability_cents: None,
            profitability_percent: None,
            profitability_basis: None,
        };

        match purchase.kind {
            PurchaseKind::SealedProduct {
                product_type,
                name,
                set,
                product_reference_id,
                has_product_image,
            } => Self {
                product_type: Some(product_type.into()),
                name,
                set: Some(set.into()),
                image_url: product_reference_id
                    .and_then(|id| product_image_url(id, has_product_image)),
                product_reference_id: product_reference_id.map(|id| id.to_string()),
                ..response
            },
            PurchaseKind::SingleCard {
                card,
                foil,
                quantity,
            } => Self {
                kind: PurchaseKindResponse::SingleCard,
                card: Some(card.into()),
                foil: Some(foil),
                quantity: Some(quantity),
                ..response
            },
        }
    }
}

/// A card of the content of a Purchase, in a finish.
#[derive(Debug, Serialize, TS, ToSchema)]
#[serde(rename = "PurchaseContentLine")]
#[ts(export)]
pub struct PurchaseContentLineResponse {
    pub set_code: String,
    pub collector_number: String,
    pub language_code: String,
    pub name: String,
    pub rarity_code: String,
    /// Front image, `null` while it is pending.
    pub image_url: Option<String>,
    /// Back image of a double-faced card, like `image_url`; `null` for a single-faced card.
    pub image_back_url: Option<String>,
    pub foil: bool,
    /// Copies of this card and finish the Purchase brought.
    pub quantity: u32,
    /// Current Cardmarket trend price of the card in its finish, in cents; `null` when
    /// Cardmarket has none. Read on each request, never stored with the Purchase.
    pub trend_cents: Option<u32>,
}

impl From<PurchaseContentLine> for PurchaseContentLineResponse {
    fn from(line: PurchaseContentLine) -> Self {
        let (image_url, image_back_url) = card_image_urls(&line.card_id, line.image);
        Self {
            set_code: line.card_id.impression.set_code.to_string(),
            collector_number: line.card_id.impression.collector_number,
            language_code: line.card_id.language_code.to_string(),
            name: line.name,
            rarity_code: line.rarity_code.to_string(),
            image_url,
            image_back_url,
            foil: line.foil,
            quantity: line.quantity,
            trend_cents: line.trend_cents,
        }
    }
}

/// What a profitability compares the amount of a Purchase to.
#[derive(Debug, Serialize, TS, ToSchema)]
#[serde(rename = "ProfitabilityBasis", rename_all = "snake_case")]
#[ts(export)]
pub enum ProfitabilityBasisResponse {
    /// The Sealed value of the product, while no card is attached to it.
    Sealed,
    /// The value of the content, from the first card attached.
    Content,
}

impl From<ProfitabilityBasis> for ProfitabilityBasisResponse {
    fn from(basis: ProfitabilityBasis) -> Self {
        match basis {
            ProfitabilityBasis::Sealed => Self::Sealed,
            ProfitabilityBasis::Content => Self::Content,
        }
    }
}

#[derive(Debug, Serialize, TS, ToSchema)]
#[serde(rename = "PurchaseDetail")]
#[ts(export)]
pub struct PurchaseDetailResponse {
    pub purchase: PurchaseResponse,
    pub content: Vec<PurchaseContentLineResponse>,
    /// Sum of the quantities times the trend price of the lines that have one, in cents. 0 when no
    /// line has one: the value is then unknown, and the profitability is `null`.
    pub content_value_cents: u64,
    /// Lines left out of the value because they have no trend price.
    pub lines_without_trend: u32,
    /// Sealed value of the product, in cents: the current Cardmarket trend price of its Product
    /// reference. `null` for a product that is not linked, or has no Cardmarket price.
    pub sealed_value_cents: Option<u32>,
    /// Profitability: the value on its basis minus the amount of the Purchase, in cents, negative
    /// when it is worth less than was paid. `null` for a closed product without Sealed value, and
    /// for an opened one none of whose lines has a trend price.
    pub profitability_cents: Option<i64>,
    /// The profitability as a percentage of the amount of the Purchase; `null` like the cents, and
    /// for an offered product (an amount of 0), which still has the cents and the basis.
    pub profitability_percent: Option<f64>,
    /// What the profitability is read on; `null` like the cents.
    #[schema(value_type = ProfitabilityBasisResponse, required = false)]
    pub profitability_basis: Option<ProfitabilityBasisResponse>,
}

impl From<PurchaseDetail> for PurchaseDetailResponse {
    fn from(detail: PurchaseDetail) -> Self {
        let profitability = detail.profitability();
        Self {
            content_value_cents: detail.content_value_cents(),
            lines_without_trend: detail.lines_without_trend(),
            sealed_value_cents: detail.sealed_value_cents,
            profitability_cents: profitability.map(|p| p.cents),
            profitability_percent: profitability.and_then(|p| p.percent),
            profitability_basis: profitability.map(|p| p.basis.into()),
            purchase: detail.purchase.into(),
            content: detail.content.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Debug, Serialize, TS, ToSchema)]
#[serde(rename = "PaginatedPurchases")]
#[ts(export)]
pub struct PaginatedPurchasesResponse {
    pub items: Vec<PurchaseResponse>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub(crate) struct PurchasesParams {
    #[serde(default)]
    pub(crate) page: u32,
    #[serde(default = "default_page_size")]
    pub(crate) page_size: u32,
    pub(crate) kind: Option<PurchaseKindFilterParam>,
    pub(crate) set_code: Option<String>,
    pub(crate) collector_number: Option<String>,
    pub(crate) language_code: Option<String>,
}

impl PurchasesParams {
    /// The Impression the list is narrowed to (`set_code` and `collector_number`, which go
    /// together), in the given language or in any.
    pub(crate) fn impression(&self) -> Result<Option<PurchaseImpressionFilter>, AppError> {
        match (&self.set_code, &self.collector_number, &self.language_code) {
            (None, None, None) => Ok(None),
            (Some(set_code), Some(collector_number), language_code) => {
                Ok(Some(PurchaseImpressionFilter {
                    impression: ImpressionId::try_new(
                        SetCode::try_new(set_code.as_str())?,
                        collector_number.as_str(),
                    )?,
                    language_code: language_code
                        .as_deref()
                        .map(LanguageCode::try_new)
                        .transpose()?,
                }))
            }
            _ => Err(FunctionalError::InvalidRequest(
                "`set_code` and `collector_number` go together, `language_code` only comes with them"
                    .to_string(),
            )
            .into()),
        }
    }
}

#[derive(Debug, Deserialize, TS, ToSchema)]
#[serde(rename = "CreateSealedProductRequest")]
#[ts(export)]
pub(crate) struct CreateSealedProductRequest {
    /// A Product reference. The purchase then takes its type, set and name from it, so
    /// `product_type`, `set_code` and `name` cannot be given with it (`invalid_request`, 400). An
    /// unknown or removed reference fails with `product_reference_not_found` (404).
    #[serde(default)]
    #[ts(optional, type = "string")]
    #[schema(value_type = Option<String>, format = Uuid)]
    pub(crate) product_reference_id: Option<Uuid>,
    /// Without a `product_reference_id`: the type the player typed in.
    #[serde(default)]
    #[ts(optional)]
    #[schema(value_type = SealedProductTypeParam, required = false)]
    pub(crate) product_type: Option<SealedProductTypeParam>,
    /// Without a `product_reference_id`: code of a known set.
    #[serde(default)]
    #[ts(optional)]
    pub(crate) set_code: Option<String>,
    /// Without a `product_reference_id`: free-text label; a blank name is stored as absent.
    #[serde(default)]
    #[ts(optional)]
    pub(crate) name: Option<String>,
    /// Amount paid, in cents; 0 for an offered product. Signed so a negative amount fails with
    /// `invalid_purchase_price` (400).
    pub(crate) amount_cents: i32,
    /// Day of the purchase, `YYYY-MM-DD`.
    #[ts(type = "string")]
    #[schema(value_type = String, format = Date)]
    pub(crate) purchased_on: NaiveDate,
}

impl CreateSealedProductRequest {
    pub(crate) fn into_domain(
        self,
    ) -> Result<SealedProductRequest, crate::application::error::AppError> {
        let source = match (self.product_reference_id, self.product_type, self.set_code) {
            (Some(_), product_type, set_code)
                if product_type.is_some() || set_code.is_some() || self.name.is_some() =>
            {
                return Err(FunctionalError::InvalidRequest(
                    "a product reference replaces the type, set and name, which cannot be given with it"
                        .to_string(),
                )
                .into());
            }
            (Some(id), _, _) => SealedProductSource::Reference(id),
            (None, Some(product_type), Some(set_code)) => SealedProductSource::Manual {
                product_type: product_type.into(),
                set_code: SetCode::try_new(set_code)?,
                name: self.name,
            },
            (None, _, _) => {
                return Err(FunctionalError::InvalidRequest(
                    "a sealed product needs a product_reference_id, or a product_type and a set_code"
                        .to_string(),
                )
                .into());
            }
        };

        Ok(SealedProductRequest {
            source,
            amount_cents: self.amount_cents,
            purchased_on: self.purchased_on,
        })
    }
}

/// The fields of a Purchase to change; those left out are kept.
#[derive(Debug, Deserialize, TS, ToSchema)]
#[serde(rename = "UpdatePurchaseRequest")]
#[ts(export)]
pub(crate) struct UpdatePurchaseRequest {
    /// Amount paid, in cents; 0 declares a sealed product offered. A negative amount, or 0 on a
    /// single card purchase, fails with `invalid_purchase_price` (400).
    #[serde(default)]
    #[ts(optional)]
    pub(crate) amount_cents: Option<i32>,
    /// Day of the purchase, `YYYY-MM-DD`.
    #[serde(default)]
    #[ts(optional, type = "string")]
    #[schema(value_type = Option<String>, format = Date)]
    pub(crate) purchased_on: Option<NaiveDate>,
    #[serde(default)]
    #[ts(optional)]
    #[schema(value_type = SealedProductTypeParam, required = false)]
    pub(crate) product_type: Option<SealedProductTypeParam>,
    /// Code of a known set. Refused on a purchase linked to a product reference.
    #[serde(default)]
    #[ts(optional)]
    pub(crate) set_code: Option<String>,
    /// An empty name clears the stored one. Refused on a purchase linked to a product reference.
    #[serde(default)]
    #[ts(optional)]
    pub(crate) name: Option<String>,
    /// Links the purchase to this product reference, or switches it to another one: the reference's
    /// type, set and name replace the purchase's. Not combinable with `product_type`, `set_code`
    /// or `name`. Unknown or removed: `product_reference_not_found` (404). An explicit `null`
    /// would remove the reference, which is refused (`invalid_request`, 400).
    #[serde(default)]
    #[ts(optional, type = "string")]
    #[schema(value_type = Option<String>, format = Uuid, required = false)]
    pub(crate) product_reference_id: ProductReferenceChange,
}

/// Serde calls `deserialize` only for a present key: an absent one gets `Keep` from
/// `#[serde(default)]`, while an explicit `null` reads as `Unlink`.
#[derive(Debug, Default)]
pub(crate) enum ProductReferenceChange {
    #[default]
    Keep,
    Unlink,
    Link(Uuid),
}

impl<'de> Deserialize<'de> for ProductReferenceChange {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        Ok(Option::<Uuid>::deserialize(deserializer)?.map_or(Self::Unlink, Self::Link))
    }
}

impl UpdatePurchaseRequest {
    pub(crate) fn into_domain(
        self,
    ) -> Result<PurchaseEditRequest, crate::application::error::AppError> {
        let product_reference_id = match self.product_reference_id {
            ProductReferenceChange::Unlink => {
                return Err(FunctionalError::InvalidRequest(
                    "the product reference of a purchase cannot be removed".to_string(),
                )
                .into());
            }
            ProductReferenceChange::Link(id) => Some(id),
            ProductReferenceChange::Keep => None,
        };
        Ok(PurchaseEditRequest {
            product_reference_id,
            amount_cents: self.amount_cents,
            purchased_on: self.purchased_on,
            product_type: self.product_type.map(Into::into),
            set_code: self.set_code.map(SetCode::try_new).transpose()?,
            name: self.name,
        })
    }
}
