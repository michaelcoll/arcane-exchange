use super::dto::EnqueueResponse;
use crate::application::error::AppError;
use crate::infrastructure::AppState;
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::post;

pub fn create_maintenance_router() -> axum::Router<AppState> {
    axum::Router::new()
        .route("/trigger-price-update", post(trigger_price_update))
        .route("/update-cardmarket-ids", post(update_cardmarket_ids))
        .route("/update-card-images", post(update_card_images))
        .route("/update-catalog", post(update_catalog))
        .route(
            "/update-product-references",
            post(update_product_references),
        )
        .route("/update-inclusion-rates", post(update_inclusion_rates))
}

#[utoipa::path(
    post,
    path = "/maintenance/update-catalog",
    responses(
        (status = 204, description = "Catalog reloaded from the Scryfall bulk; a load already running makes this call a no-op"),
    ),
    tag = "maintenance",
)]
pub(crate) async fn update_catalog(State(state): State<AppState>) -> Result<StatusCode, AppError> {
    state.update_catalog_use_case.update_catalog().await?;

    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/maintenance/update-product-references",
    responses(
        (status = 204, description = "Product references reloaded from MTGJSON, and the pending product images queued"),
    ),
    tag = "maintenance",
)]
pub(crate) async fn update_product_references(
    State(state): State<AppState>,
) -> Result<StatusCode, AppError> {
    state
        .refresh_product_references_use_case
        .refresh_product_references()
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/maintenance/trigger-price-update",
    responses(
        (status = 204, description = "Price update triggered successfully"),
    ),
    tag = "maintenance",
)]
pub(crate) async fn trigger_price_update(
    State(state): State<AppState>,
) -> Result<StatusCode, AppError> {
    state
        .import_price_use_case
        .import_prices_for_current_date()
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/maintenance/update-cardmarket-ids",
    responses(
        (status = 202, description = "CardMarket IDs enqueued for update", body = EnqueueResponse),
    ),
    tag = "maintenance",
)]
pub(crate) async fn update_cardmarket_ids(
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<EnqueueResponse>), AppError> {
    let enqueued = state
        .enqueue_cardmarket_id_use_case
        .enqueue_pending_updates()
        .await?;

    Ok((StatusCode::ACCEPTED, Json(EnqueueResponse { enqueued })))
}

#[utoipa::path(
    post,
    path = "/maintenance/update-card-images",
    responses(
        (status = 202, description = "Cards in fallback (no Gatherer image in their language) and pending cards enqueued for a new resolution", body = EnqueueResponse),
    ),
    tag = "maintenance",
)]
pub(crate) async fn update_card_images(
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<EnqueueResponse>), AppError> {
    let enqueued = state
        .enqueue_card_image_use_case
        .enqueue_fallback_and_pending_updates()
        .await?;

    Ok((StatusCode::ACCEPTED, Json(EnqueueResponse { enqueued })))
}

#[utoipa::path(
    post,
    path = "/maintenance/update-inclusion-rates",
    responses(
        (status = 202, description = "One card per English name in a collection enqueued to refresh its EDHREC inclusion rate, as the weekly cron does", body = EnqueueResponse),
    ),
    tag = "maintenance",
)]
pub(crate) async fn update_inclusion_rates(
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<EnqueueResponse>), AppError> {
    let enqueued = state
        .enqueue_inclusion_rate_use_case
        .enqueue_collected_names()
        .await?;

    Ok((StatusCode::ACCEPTED, Json(EnqueueResponse { enqueued })))
}
