use crate::domain::language_code::LanguageCode;
use crate::domain::rarity_code::RarityCode;
use crate::domain::set_name::SetCode;
use chrono::{DateTime, Utc};
use uuid::Uuid;

/// A Collection entry of the player as a line of a ManaBox collection export: one card, one
/// finish, one binder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportedCard {
    /// `None` for an entry stored in no binder.
    pub binder_name: Option<String>,
    pub name: String,
    pub set_code: SetCode,
    pub set_name: String,
    pub collector_number: String,
    pub language_code: LanguageCode,
    pub foil: bool,
    pub rarity_code: RarityCode,
    pub quantity: u8,
    pub scryfall_id: Uuid,
    /// Price per copy in cents; `None` when the copies have no purchase price (PDR-0009).
    pub purchase_price: Option<u32>,
    pub added_at: DateTime<Utc>,
}
