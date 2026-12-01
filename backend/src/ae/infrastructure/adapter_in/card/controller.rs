use super::dto::{
    CardOfferResponse, CardOffersParams, CardPriceHistoryParams, PaginatedCardOffersResponse,
    PriceHistoryEntryResponse,
};
use crate::application::error::AppError;
use crate::domain::card::ImpressionId;
use crate::domain::pagination::PageRequest;
use crate::infrastructure::AppState;
use crate::infrastructure::adapter_in::auth_extractor::AuthenticatedUser;
use crate::infrastructure::adapter_in::parse_copy_id;
use axum::extract::{Path, Query, State};
use axum::routing::get;

pub fn create_card_router() -> axum::Router<AppState> {
    axum::Router::new()
        .route(
            "/{set_code}/{collector_number}/price-history",
            get(get_card_price_history),
        )
        .route("/offers", get(get_card_offers))
}

#[utoipa::path(
    get,
    path = "/card/{set_code}/{collector_number}/price-history",
    params(
        ("set_code" = String, Path, description = "Impression's set code"),
        ("collector_number" = String, Path, description = "Impression's collector number"),
        ("foil" = bool, Query, description = "Whether to return the foil price series"),
        ("start_date" = Option<String>, Query, description = "Start date (ISO 8601: YYYY-MM-DD, inclusive). Defaults to end_date minus 30 days"),
        ("end_date" = Option<String>, Query, description = "End date (ISO 8601: YYYY-MM-DD, inclusive). Defaults to today"),
    ),
    responses(
        (status = 200, description = "Price history of the impression; empty when it has no Cardmarket product", body = Vec<PriceHistoryEntryResponse>),
        (status = 400, description = "Invalid date range (start_date > end_date), invalid collector number, or missing `foil`"),
        (status = 401, description = "Missing or invalid token"),
        (status = 404, description = "Impression absent from the Catalogue"),
    ),
    security(("bearer_auth" = [])),
    tag = "card",
)]
pub(crate) async fn get_card_price_history(
    AuthenticatedUser(_user): AuthenticatedUser,
    State(state): State<AppState>,
    Path((set_code, collector_number)): Path<(String, String)>,
    Query(params): Query<CardPriceHistoryParams>,
) -> Result<axum::Json<Vec<PriceHistoryEntryResponse>>, AppError> {
    let impression = ImpressionId::try_new(set_code.as_str(), collector_number)?;
    let entries = state
        .get_card_price_history_use_case
        .get_card_price_history(impression, params.foil, params.start_date, params.end_date)
        .await?;

    Ok(axum::Json(
        entries
            .into_iter()
            .map(|e| PriceHistoryEntryResponse {
                date: e.date.to_string(),
                low: e.price_guide.low.value.unwrap_or(0) as i64,
                trend: e.price_guide.trend.value.unwrap_or(0) as i64,
                avg: e.price_guide.avg.value.unwrap_or(0) as i64,
            })
            .collect(),
    ))
}

#[utoipa::path(
    get,
    path = "/card/offers",
    params(
        ("set_code" = String, Query, description = "Card's set code"),
        ("collector_number" = String, Query, description = "Card's collector number"),
        ("language_code" = String, Query, description = "Card's language code"),
        ("foil" = bool, Query, description = "Whether the card is foil"),
        ("sort_by" = Option<super::dto::CardOffersSortByParam>, Query, description = "Sort field (only selling_price supported for now)"),
        ("page" = Option<u32>, Query, description = "Page number, 0-based (default 0). `page * page_size` must not exceed 60"),
        ("page_size" = Option<u32>, Query, description = "Items per page, 1 to 100 (default 20)"),
    ),
    responses(
        (status = 200, description = "Paginated list of sale offers for this card", body = PaginatedCardOffersResponse),
        (status = 400, description = "Invalid or missing query params, or pagination out of bounds"),
        (status = 401, description = "Missing or invalid token"),
        (status = 404, description = "No card found for this CardId"),
    ),
    security(("bearer_auth" = [])),
    tag = "card",
)]
pub(crate) async fn get_card_offers(
    AuthenticatedUser(user): AuthenticatedUser,
    State(state): State<AppState>,
    Query(params): Query<CardOffersParams>,
) -> Result<axum::Json<PaginatedCardOffersResponse>, AppError> {
    let copy_id = parse_copy_id(
        &params.set_code,
        &params.collector_number,
        &params.language_code,
        params.foil,
    )?;
    let page_request = PageRequest {
        page: params.page,
        page_size: params.page_size,
    };

    let result = state
        .get_card_offers_use_case
        .get_card_offers(&user.id, copy_id, params.sort_by.into(), page_request)
        .await?;

    Ok(axum::Json(PaginatedCardOffersResponse {
        items: result
            .items
            .into_iter()
            .map(CardOfferResponse::from)
            .collect(),
        total: result.total,
        page: result.pagination.page(),
        page_size: result.pagination.page_size(),
    }))
}
