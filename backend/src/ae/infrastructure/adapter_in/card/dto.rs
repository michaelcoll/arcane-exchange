use crate::domain::card::CollectionEntry;
use crate::domain::card_offer::CardOfferSortField;
use crate::infrastructure::adapter_in::default_page_size;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use utoipa::ToSchema;

/// Params for `/collection/price-history`; both dates are optional and defaulted by the use case
/// (last 30 days when absent).
#[derive(Deserialize, TS)]
#[ts(export)]
pub(crate) struct PriceHistoryParams {
    /// ISO 8601 date string (YYYY-MM-DD)
    #[ts(optional, type = "string")]
    pub(crate) start_date: Option<NaiveDate>,
    /// ISO 8601 date string (YYYY-MM-DD)
    #[ts(optional, type = "string")]
    pub(crate) end_date: Option<NaiveDate>,
}

/// Params for `/card/{set_code}/{collector_number}/price-history`. Unlike [`PriceHistoryParams`], `foil` is
/// required: the catalog doesn't know a card's finish, so the caller must say which series
/// (normal or foil) it wants.
#[derive(Deserialize, TS)]
#[ts(export)]
pub(crate) struct CardPriceHistoryParams {
    pub(crate) foil: bool,
    /// ISO 8601 date string (YYYY-MM-DD)
    #[ts(optional, type = "string")]
    pub(crate) start_date: Option<NaiveDate>,
    /// ISO 8601 date string (YYYY-MM-DD)
    #[ts(optional, type = "string")]
    pub(crate) end_date: Option<NaiveDate>,
}

#[derive(Serialize, Debug, TS, ToSchema)]
#[serde(rename = "PriceHistoryEntry")]
#[ts(export)]
pub struct PriceHistoryEntryResponse {
    /// ISO 8601 date string (YYYY-MM-DD)
    pub date: String,
    pub low: i64,
    pub trend: i64,
    pub avg: i64,
}

#[derive(Deserialize, Default, TS, ToSchema)]
#[serde(rename = "CardOffersSortBy", rename_all = "snake_case")]
#[ts(export)]
pub(crate) enum CardOffersSortByParam {
    #[default]
    SellingPrice,
}

impl From<CardOffersSortByParam> for CardOfferSortField {
    fn from(p: CardOffersSortByParam) -> Self {
        match p {
            CardOffersSortByParam::SellingPrice => CardOfferSortField::SellingPrice,
        }
    }
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub(crate) struct CardOffersParams {
    pub(crate) set_code: String,
    pub(crate) collector_number: String,
    /// Absent: every language.
    #[ts(optional)]
    pub(crate) language_code: Option<String>,
    /// Absent: both finishes.
    #[ts(optional)]
    pub(crate) foil: Option<bool>,
    #[serde(default)]
    pub(crate) sort_by: CardOffersSortByParam,
    #[serde(default)]
    pub(crate) page: u32,
    #[serde(default = "default_page_size")]
    pub(crate) page_size: u32,
}

#[derive(Serialize, Debug, TS, ToSchema)]
#[serde(rename = "CardOffer")]
#[ts(export)]
pub struct CardOfferResponse {
    pub owner_username: String,
    /// Language of this offer. May differ from the card being viewed: one player can have
    /// several offers of the same impression, one per language and finish.
    pub language_code: String,
    /// Finish of this offer. May differ from the card being viewed (see `language_code`).
    pub foil: bool,
    /// Quantity this owner actually offers to trade — after applying their collection
    /// visibility, trade binder selection and rarity filters. Never the raw quantity they own:
    /// an owner offering `0` never appears in the list.
    pub quantity: u8,
    pub selling_price: Option<u32>,
    /// `true` if this exact copy is engaged in one of the owner's trades in `ONE_ACCEPTED` or
    /// `FULLY_ACCEPTED` status — it cannot be traded away right now.
    pub reserved: bool,
}

impl From<CollectionEntry> for CardOfferResponse {
    fn from(entry: CollectionEntry) -> Self {
        match entry {
            CollectionEntry::Owned {
                owner_username,
                language_code,
                foil,
                quantity,
                selling_price,
                reserved,
            } => Self {
                owner_username,
                language_code: language_code.to_string(),
                foil,
                quantity,
                selling_price,
                reserved,
            },
            CollectionEntry::Mine { .. } => {
                unreachable!("get_offers only ever returns CollectionEntry::Owned entries")
            }
        }
    }
}

#[derive(Serialize, Debug, TS, ToSchema)]
#[serde(rename = "PaginatedCardOffers")]
#[ts(export)]
pub struct PaginatedCardOffersResponse {
    pub items: Vec<CardOfferResponse>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}
