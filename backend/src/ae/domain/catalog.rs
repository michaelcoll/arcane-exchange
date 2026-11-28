use crate::domain::card::ImpressionId;
use crate::domain::rarity_code::RarityCode;
use crate::domain::set_name::SetCode;
use chrono::NaiveDate;
use serde::Serialize;
use uuid::Uuid;

/// A set as the catalog update writes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogSet {
    pub code: SetCode,
    pub name: String,
    /// The `released_at` of the oldest card of the set kept in the catalog.
    pub released_at: NaiveDate,
}

/// One card of the catalog, keyed by set and collector number: no language, no finish.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogCard {
    /// The collector number as Scryfall gives it, without leading zeros (`12`, `H13`, `★`).
    pub impression: ImpressionId,
    pub rarity: RarityCode,
    pub name: String,
    pub french_name: Option<String>,
    /// The Scryfall id of the reference object (the English one when there is one).
    pub scryfall_id: Uuid,
    pub cardmarket_id: Option<u32>,
    /// The Scryfall image (`normal`) of the reference object, its front face for a double-faced
    /// card. Stored as is and loaded by the clients from Scryfall's CDN: it does not replace the
    /// image sources of a Card. `None` when Scryfall has no image for the object.
    pub image_url: Option<String>,
}

/// What the scan index keeps of a catalog card: enough for the iOS scanner to recognize a card
/// offline. Its serialization is the wire shape of one entry of the index (the French name is left
/// out when Scryfall has none).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ScanIndexEntry {
    /// The collector number is purely numeric, as in the catalog (no leading zeros). Flattened:
    /// the wire shape keeps `set_code` and `collector_number` side by side.
    #[serde(flatten)]
    pub impression: ImpressionId,
    pub rarity: RarityCode,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub french_name: Option<String>,
}

/// The latest Cardmarket trend prices of a catalog card, in cents: one per finish, `None` when
/// Cardmarket has none (or the card has no Cardmarket id, or is not in the catalog).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrendPrices {
    pub trend_cents: Option<u32>,
    pub foil_trend_cents: Option<u32>,
}

/// The published scan index: its JSON, gzipped, and the ETag derived from its content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanIndex {
    /// Quoted entity tag (`"<hash>"`), the same for the same content.
    pub etag: String,
    pub gzipped_json: Vec<u8>,
}
