use crate::domain::trade::{
    TradeCardDetail, TradeDetail, TradePartyState, TradeStatus, TradeSummary,
};
use crate::infrastructure::adapter_in::collection::dto::{PriceGuideResponse, card_image_urls};
use crate::infrastructure::adapter_in::default_page_size;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use utoipa::ToSchema;

#[derive(Deserialize, TS, ToSchema)]
#[ts(export)]
pub(crate) struct CreateTradeRequest {
    pub(crate) respondent_username: String,
}

#[derive(Serialize, TS, ToSchema)]
#[serde(rename = "CreateTradeResponse")]
#[ts(export)]
pub struct CreateTradeResponse {
    pub id: String,
}

#[derive(Deserialize, TS, ToSchema)]
#[ts(export)]
pub(crate) struct AddTradeCardRequest {
    pub(crate) set_code: String,
    pub(crate) collector_number: String,
    pub(crate) language_code: String,
    pub(crate) foil: bool,
    pub(crate) owner_username: String,
}

#[derive(Deserialize, TS, ToSchema)]
#[ts(export)]
pub(crate) struct RemoveTradeCardRequest {
    pub(crate) set_code: String,
    pub(crate) collector_number: String,
    pub(crate) language_code: String,
    pub(crate) foil: bool,
    pub(crate) owner_username: String,
}

#[derive(Deserialize, TS, ToSchema)]
#[ts(export)]
pub(crate) struct RateTradeRequest {
    /// Rating given to the other party, from 0 to 5 inclusive.
    pub(crate) rating: u8,
}

/// One card offered in a trade, from either side. Which side it's on is conveyed by which of
/// `TradeDetailResponse::my_cards`/`partner_cards` it's found in, not by a field here.
#[derive(Serialize, TS, ToSchema)]
#[serde(rename = "TradeCard")]
#[ts(export)]
pub struct TradeCardResponse {
    pub set_code: String,
    pub collector_number: String,
    pub language_code: String,
    pub foil: bool,
    pub name: String,
    pub rarity_code: String,
    pub quantity: u32,
    #[schema(value_type = PriceGuideResponse, required = false)]
    pub price_guide: Option<PriceGuideResponse>,
    pub scryfall_id: String,
    /// Front image, relative to the frontend; `null` while the card's image is pending.
    pub image_url: Option<String>,
    /// Back image of a double-faced card; `null` for a single-faced card.
    pub image_back_url: Option<String>,
    /// Share of the Commander decks listed by EDHREC that play the card, from 0 to 100, the same
    /// for every printing and language of its name; absent while unknown.
    #[schema(value_type = f64, required = false)]
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub inclusion_rate: Option<f64>,
}

impl From<TradeCardDetail> for TradeCardResponse {
    fn from(c: TradeCardDetail) -> Self {
        let (image_url, image_back_url) = card_image_urls(&c.card_id.card_id, c.image);
        Self {
            set_code: c.card_id.card_id.impression.set_code.to_string(),
            collector_number: c.card_id.card_id.impression.collector_number,
            language_code: c.card_id.card_id.language_code.to_string(),
            foil: c.card_id.foil,
            name: c.name,
            rarity_code: c.rarity_code.to_string(),
            quantity: c.quantity,
            price_guide: c.price_guide.map(PriceGuideResponse::from),
            scryfall_id: c.scryfall_id.to_string(),
            image_url,
            image_back_url,
            inclusion_rate: c.inclusion_rate.and_then(|rate| rate.percentage()),
        }
    }
}

/// One party's acceptance/confirmation/rating state, already resolved from the caller's point
/// of view (`me` vs `partner`) — see `TradeDetailResponse`.
#[derive(Serialize, Debug, TS, ToSchema)]
#[serde(rename = "TradePartyState")]
#[ts(export)]
pub struct TradePartyStateResponse {
    pub accepted: bool,
    pub confirmed: bool,
    pub rating: Option<u8>,
    pub abandoned: bool,
}

impl From<TradePartyState> for TradePartyStateResponse {
    fn from(s: TradePartyState) -> Self {
        Self {
            accepted: s.accepted,
            confirmed: s.confirmed,
            rating: s.rating,
            abandoned: s.abandoned,
        }
    }
}

#[derive(Serialize, TS, ToSchema)]
#[serde(rename = "TradeDetail")]
#[ts(export)]
pub struct TradeDetailResponse {
    pub id: String,
    pub status: String,
    pub partner_username: String,
    pub my_cards: Vec<TradeCardResponse>,
    pub partner_cards: Vec<TradeCardResponse>,
    pub me: TradePartyStateResponse,
    pub partner: TradePartyStateResponse,
}

impl From<TradeDetail> for TradeDetailResponse {
    fn from(d: TradeDetail) -> Self {
        Self {
            id: d.id.to_string(),
            status: d.status.as_db_str().to_string(),
            partner_username: d.partner_username,
            my_cards: d
                .my_cards
                .into_iter()
                .map(TradeCardResponse::from)
                .collect(),
            partner_cards: d
                .partner_cards
                .into_iter()
                .map(TradeCardResponse::from)
                .collect(),
            me: d.me.into(),
            partner: d.partner.into(),
        }
    }
}

#[derive(Serialize, Debug, TS, ToSchema)]
#[serde(rename = "TradeSummary")]
#[ts(export)]
pub struct TradeSummaryResponse {
    pub id: String,
    pub status: String,
    pub partner_username: String,
    pub my_card_count: u32,
    pub partner_card_count: u32,
    /// RFC 3339 timestamp
    pub updated_at: String,
}

impl From<TradeSummary> for TradeSummaryResponse {
    fn from(s: TradeSummary) -> Self {
        Self {
            id: s.id.to_string(),
            status: s.status.as_db_str().to_string(),
            partner_username: s.partner_username,
            my_card_count: s.my_card_count,
            partner_card_count: s.partner_card_count,
            updated_at: s.updated_at.to_rfc3339(),
        }
    }
}

#[derive(Serialize, Debug, TS, ToSchema)]
#[serde(rename = "PaginatedTrades")]
#[ts(export)]
pub struct PaginatedTradesResponse {
    pub items: Vec<TradeSummaryResponse>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

/// Status filter values for `GET /trades`, repeated for multiple statuses
/// (e.g. `?status=PENDING&status=CLOSED`).
#[derive(Deserialize, Debug, PartialEq, TS, ToSchema)]
#[serde(rename = "TradeStatusParam", rename_all = "SCREAMING_SNAKE_CASE")]
#[ts(export)]
pub enum TradeStatusParam {
    Pending,
    OneAccepted,
    FullyAccepted,
    Completed,
    Closed,
    Abandoned,
}

impl From<TradeStatusParam> for TradeStatus {
    fn from(p: TradeStatusParam) -> Self {
        match p {
            TradeStatusParam::Pending => TradeStatus::Pending,
            TradeStatusParam::OneAccepted => TradeStatus::OneAccepted,
            TradeStatusParam::FullyAccepted => TradeStatus::FullyAccepted,
            TradeStatusParam::Completed => TradeStatus::Completed,
            TradeStatusParam::Closed => TradeStatus::Closed,
            TradeStatusParam::Abandoned => TradeStatus::Abandoned,
        }
    }
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub(crate) struct ListTradesParams {
    #[serde(default)]
    pub(crate) page: u32,
    #[serde(default = "default_page_size")]
    pub(crate) page_size: u32,
    /// Status filter, repeated for multiple values (e.g. `?status=PENDING&status=CLOSED`)
    #[serde(default)]
    pub(crate) status: Vec<TradeStatusParam>,
}
