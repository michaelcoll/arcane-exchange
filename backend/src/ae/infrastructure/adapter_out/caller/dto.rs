use crate::application::caller::{MtgJsonSealedProduct, ScryfallBulkCard, ScryfallBulkCardFace};
use crate::domain::price::{FullPriceGuide, Price, PriceGuide};
use chrono::{DateTime, NaiveDate, Utc};

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CardmarketPriceGuides {
    pub created_at: DateTime<Utc>,
    pub price_guides: Vec<CardmarketPriceGuide>,
}

#[derive(Debug, serde::Deserialize)]
pub struct CardmarketPriceGuide {
    #[serde(rename(deserialize = "idProduct"))]
    pub id_product: u32,
    pub avg: Option<f32>,
    pub low: Option<f32>,
    pub trend: Option<f32>,
    #[serde(rename(deserialize = "avg-foil"))]
    pub avg_foil: Option<f32>,
    #[serde(rename(deserialize = "low-foil"))]
    pub low_foil: Option<f32>,
    #[serde(rename(deserialize = "trend-foil"))]
    pub trend_foil: Option<f32>,
}

impl From<Option<f32>> for Price {
    fn from(value: Option<f32>) -> Self {
        value
            .map(|v| (v * 100.0).round() as u32)
            .map(Price::from_cents)
            .unwrap_or_else(Price::empty)
    }
}

impl From<CardmarketPriceGuide> for FullPriceGuide {
    fn from(value: CardmarketPriceGuide) -> Self {
        FullPriceGuide {
            id_product: value.id_product,
            normal: PriceGuide::new(value.low, value.trend, value.avg),
            foil: PriceGuide::new(value.low_foil, value.trend_foil, value.avg_foil),
        }
    }
}

/// What `json.edhrec.com/pages/cards/<slug>.json` answers: the card page, or a redirect to the
/// page EDHREC actually gives the card (`{"redirect": "/cards/<slug>"}`).
#[derive(Debug, serde::Deserialize)]
#[serde(untagged)]
pub enum EdhRecPage {
    Redirect { redirect: String },
    Card(EdhRecCardPage),
}

/// A page of `json.edhrec.com/pages/cards/<slug>.json`: only what the inclusion rate needs.
#[derive(Debug, serde::Deserialize)]
pub struct EdhRecCardPage {
    pub container: EdhRecContainer,
}

#[derive(Debug, serde::Deserialize)]
pub struct EdhRecContainer {
    pub json_dict: EdhRecJsonDict,
}

#[derive(Debug, serde::Deserialize)]
pub struct EdhRecJsonDict {
    pub card: EdhRecCard,
}

#[derive(Debug, serde::Deserialize)]
pub struct EdhRecCard {
    pub num_decks: u32,
    pub potential_decks: u32,
}

/// The answer of `GET /bulk-data`.
#[derive(Debug, serde::Deserialize)]
pub struct ScryfallBulkDataList {
    pub data: Vec<ScryfallBulkData>,
}

#[derive(Debug, serde::Deserialize)]
pub struct ScryfallBulkData {
    #[serde(rename = "type")]
    pub kind: String,
    /// The gzipped file, one card object per line.
    pub jsonl_download_uri: Option<String>,
}

/// One line of the `all_cards` file: only what the catalog needs.
#[derive(Debug, serde::Deserialize)]
pub struct ScryfallBulkCardLine {
    pub id: uuid::Uuid,
    #[serde(rename = "set")]
    pub set_code: String,
    pub set_name: String,
    pub set_type: String,
    pub collector_number: String,
    #[serde(rename = "lang")]
    pub language: String,
    pub layout: String,
    pub rarity: String,
    pub released_at: NaiveDate,
    pub name: String,
    pub printed_name: Option<String>,
    /// Only on a multi-face card.
    #[serde(default)]
    pub card_faces: Vec<ScryfallBulkCardFaceLine>,
    pub cardmarket_id: Option<u32>,
    #[serde(default)]
    pub digital: bool,
    /// Only on a single-image card (split, adventure and flip cards included).
    pub image_uris: Option<ScryfallImageUris>,
}

#[derive(Debug, serde::Deserialize)]
pub struct ScryfallBulkCardFaceLine {
    pub name: String,
    pub printed_name: Option<String>,
    /// Only on a card with two physical faces.
    pub image_uris: Option<ScryfallImageUris>,
}

impl ScryfallBulkCardLine {
    /// The `normal` image of the card, its front face for a double-faced one.
    fn front_image_url(&self) -> Option<String> {
        self.image_uris
            .as_ref()
            .or_else(|| self.card_faces.first()?.image_uris.as_ref())
            .and_then(|uris| uris.normal.clone())
    }
}

impl From<ScryfallBulkCardLine> for ScryfallBulkCard {
    fn from(line: ScryfallBulkCardLine) -> Self {
        let image_url = line.front_image_url();
        ScryfallBulkCard {
            scryfall_id: line.id,
            set_code: line.set_code,
            set_name: line.set_name,
            set_type: line.set_type,
            collector_number: line.collector_number,
            language: line.language,
            layout: line.layout,
            rarity: line.rarity,
            released_at: line.released_at,
            name: line.name,
            printed_name: line.printed_name,
            faces: line
                .card_faces
                .into_iter()
                .map(|face| ScryfallBulkCardFace {
                    name: face.name,
                    printed_name: face.printed_name,
                })
                .collect(),
            cardmarket_id: line.cardmarket_id,
            digital: line.digital,
            image_url,
        }
    }
}

#[derive(Debug, serde::Deserialize)]
pub struct ScryfallCardInfo {
    pub cardmarket_id: Option<i32>,
    /// Set on a single-image card, split/adventure/flip cards included.
    pub image_uris: Option<ScryfallImageUris>,
    /// Each face carries its own images only on a card with two physical faces.
    #[serde(default)]
    pub card_faces: Vec<ScryfallCardFace>,
}

#[derive(Debug, serde::Deserialize)]
pub struct ScryfallCardFace {
    pub image_uris: Option<ScryfallImageUris>,
}

#[derive(Debug, serde::Deserialize)]
pub struct ScryfallImageUris {
    pub normal: Option<String>,
}

impl ScryfallCardInfo {
    /// The `normal` image URL of every face — front, then back for a double-faced card — or
    /// `None` when Scryfall has no image for the card.
    pub fn normal_image_urls(&self) -> Option<(String, Option<String>)> {
        if let Some(front) = self
            .image_uris
            .as_ref()
            .and_then(|uris| uris.normal.clone())
        {
            return Some((front, None));
        }
        let mut faces = self.card_faces.iter().map(|face| {
            face.image_uris
                .as_ref()
                .and_then(|uris| uris.normal.clone())
        });
        let front = faces.next().flatten()?;
        match faces.next() {
            None => Some((front, None)),
            Some(Some(back)) => Some((front, Some(back))),
            Some(None) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(faces: serde_json::Value) -> ScryfallCardInfo {
        serde_json::from_value(serde_json::json!({ "card_faces": faces })).unwrap()
    }

    #[test]
    fn a_single_face_with_its_own_image_has_no_back() {
        let card = card(serde_json::json!([{ "image_uris": { "normal": "front" } }]));

        assert_eq!(card.normal_image_urls(), Some(("front".to_string(), None)));
    }

    #[test]
    fn a_double_faced_card_without_a_back_image_has_no_image() {
        let card = card(serde_json::json!([
            { "image_uris": { "normal": "front" } },
            { "image_uris": null }
        ]));

        assert_eq!(card.normal_image_urls(), None);
    }
}

/// What `SetList.json` of MTGJSON answers. Only the sealed products of each set are read.
#[derive(Debug, serde::Deserialize)]
pub struct MtgJsonSetList {
    pub data: Vec<MtgJsonSet>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MtgJsonSet {
    pub code: String,
    #[serde(default)]
    pub sealed_product: Vec<MtgJsonSealedProductLine>,
}

#[derive(Debug, serde::Deserialize)]
pub struct MtgJsonSealedProductLine {
    pub uuid: uuid::Uuid,
    pub category: String,
    pub subtype: Option<String>,
    pub name: String,
    #[serde(default)]
    pub identifiers: MtgJsonIdentifiers,
}

/// The external ids of a product, which MTGJSON gives as strings.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MtgJsonIdentifiers {
    pub tcgplayer_product_id: Option<String>,
    pub mcm_id: Option<String>,
}

impl MtgJsonSet {
    pub fn into_sealed_products(self) -> impl Iterator<Item = MtgJsonSealedProduct> {
        let set_code = self.code;
        self.sealed_product
            .into_iter()
            .map(move |product| MtgJsonSealedProduct {
                uuid: product.uuid,
                set_code: set_code.clone(),
                category: product.category,
                subtype: product.subtype,
                name: product.name,
                tcgplayer_product_id: product
                    .identifiers
                    .tcgplayer_product_id
                    .and_then(|id| id.parse().ok()),
                cardmarket_product_id: product.identifiers.mcm_id.and_then(|id| id.parse().ok()),
            })
    }
}
