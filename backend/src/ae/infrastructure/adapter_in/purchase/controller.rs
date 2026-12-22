use super::dto::{
    CreateSealedProductRequest, PaginatedPurchasesResponse, PurchaseDetailResponse,
    PurchaseKindFilterParam, PurchaseResponse, PurchasesParams, UpdatePurchaseRequest,
};
use crate::application::error::AppError;
use crate::domain::pagination::PageRequest;
use crate::infrastructure::AppState;
use crate::infrastructure::adapter_in::auth_extractor::AuthenticatedUser;
use crate::infrastructure::adapter_in::parse_purchase_id;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::get;

/// Nested under `/purchases`: what a player bought to enrich their collection.
pub fn create_purchase_router() -> axum::Router<AppState> {
    axum::Router::new()
        .route("/", get(list_purchases).post(create_purchase))
        .route(
            "/{id}",
            get(get_purchase)
                .patch(update_purchase)
                .delete(delete_purchase),
        )
}

#[utoipa::path(
    get,
    path = "/purchases",
    params(
        ("page" = Option<u32>, Query, description = "Page number, 0-based (default 0). `page * page_size` must not exceed 2000"),
        ("page_size" = Option<u32>, Query, description = "Items per page, 1 to 100 (default 20)"),
        ("kind" = Option<PurchaseKindFilterParam>, Query, description = "Only the Purchases of this kind, in the page and in the total (default: all kinds)"),
        ("set_code" = Option<String>, Query, description = "With `collector_number`: only the Purchases whose content has a line for this Impression, normal or foil, in the page and in the total, in the language of `language_code` or, without it, in any language"),
        ("collector_number" = Option<String>, Query, description = "See `set_code`"),
        ("language_code" = Option<String>, Query, description = "With `set_code` and `collector_number`: only the lines in this language (default: every language)"),
    ),
    responses(
        (status = 200, description = "The Purchases of the authenticated user, by purchase date then creation date, most recent first. A sealed product carries `cards_count` and its profitability (cents, percent, basis), computed like the one of the purchase detail and absent for a closed product without Sealed value or an opened one none of whose cards has a trend price; a single card Purchase carries none of them", body = PaginatedPurchasesResponse),
        (status = 400, description = "Pagination out of bounds, or `kind` neither `sealed_product` nor `single_card`, `set_code` and `collector_number` not given together, `language_code` given without them, or one of them invalid"),
        (status = 401, description = "Missing or invalid token"),
    ),
    security(("bearer_auth" = [])),
    tag = "purchases",
)]
pub(crate) async fn list_purchases(
    AuthenticatedUser(user): AuthenticatedUser,
    State(state): State<AppState>,
    Query(params): Query<PurchasesParams>,
) -> Result<axum::Json<PaginatedPurchasesResponse>, AppError> {
    let impression = params.impression()?;
    let result = state
        .list_purchases_use_case
        .list_purchases(
            user.id,
            params.kind.map(Into::into),
            impression,
            PageRequest {
                page: params.page,
                page_size: params.page_size,
            },
        )
        .await?;

    Ok(axum::Json(PaginatedPurchasesResponse {
        items: result
            .items
            .into_iter()
            .map(PurchaseResponse::from)
            .collect(),
        total: result.total,
        page: result.pagination.page(),
        page_size: result.pagination.page_size(),
    }))
}

#[utoipa::path(
    get,
    path = "/purchases/{id}",
    params(("id" = uuid::Uuid, Path, description = "Purchase id")),
    responses(
        (status = 200, description = "The Purchase with its content: each line carries the current trend price of its card in its finish, when Cardmarket has one. Also the value of the content (lines without a trend price left out and counted) the Sealed value of its product reference, and the profitability against the amount, in cents and in percent: on the Sealed value while the content is empty, on the content from the first line, absent for a closed product without Sealed value, and for a content none of whose lines has a trend price. Nothing of this is stored", body = PurchaseDetailResponse),
        (status = 401, description = "Missing or invalid token"),
        (status = 404, description = "Purchase not found, or not owned by the caller; `code` is `purchase_not_found`"),
    ),
    security(("bearer_auth" = [])),
    tag = "purchases",
)]
pub(crate) async fn get_purchase(
    AuthenticatedUser(user): AuthenticatedUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<axum::Json<PurchaseDetailResponse>, AppError> {
    let detail = state
        .get_purchase_use_case
        .get_purchase(user.id, parse_purchase_id(&id)?)
        .await?;

    Ok(axum::Json(detail.into()))
}

#[utoipa::path(
    post,
    path = "/purchases",
    request_body = CreateSealedProductRequest,
    responses(
        (status = 201, description = "Sealed product recorded", body = PurchaseResponse),
        (status = 400, description = "Negative amount (`invalid_purchase_price`); neither a product reference nor a product type and a set; a product reference given with a type, set or name (`invalid_request`)"),
        (status = 401, description = "Missing or invalid token"),
        (status = 404, description = "Unknown set (`set_not_found`); unknown or removed product reference (`product_reference_not_found`)"),
    ),
    security(("bearer_auth" = [])),
    tag = "purchases",
)]
pub(crate) async fn create_purchase(
    AuthenticatedUser(user): AuthenticatedUser,
    State(state): State<AppState>,
    axum::Json(payload): axum::Json<CreateSealedProductRequest>,
) -> Result<(StatusCode, axum::Json<PurchaseResponse>), AppError> {
    let purchase = state
        .create_sealed_product_use_case
        .create_sealed_product(user.id, payload.into_domain()?)
        .await?;

    Ok((StatusCode::CREATED, axum::Json(purchase.into())))
}

#[utoipa::path(
    patch,
    path = "/purchases/{id}",
    params(("id" = uuid::Uuid, Path, description = "Purchase id")),
    request_body = UpdatePurchaseRequest,
    responses(
        (status = 200, description = "Purchase updated; the collection is untouched", body = PurchaseResponse),
        (status = 400, description = "Negative amount, or 0 on a single card purchase (`invalid_purchase_price`); type, set, name or product reference on a single card purchase, which only has an amount and a date; a type, set or name on a purchase linked to a product reference, which gets them from it; a product reference given with a type, set or name; a null product reference, which would remove it (`invalid_request`)"),
        (status = 401, description = "Missing or invalid token"),
        (status = 404, description = "Purchase not found, or not owned by the caller (`purchase_not_found`); unknown set (`set_not_found`); unknown or removed product reference (`product_reference_not_found`)"),
    ),
    security(("bearer_auth" = [])),
    tag = "purchases",
)]
pub(crate) async fn update_purchase(
    AuthenticatedUser(user): AuthenticatedUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
    axum::Json(payload): axum::Json<UpdatePurchaseRequest>,
) -> Result<axum::Json<PurchaseResponse>, AppError> {
    let purchase = state
        .update_purchase_use_case
        .update_purchase(user.id, parse_purchase_id(&id)?, payload.into_domain()?)
        .await?;

    Ok(axum::Json(purchase.into()))
}

#[utoipa::path(
    delete,
    path = "/purchases/{id}",
    params(("id" = uuid::Uuid, Path, description = "Purchase id")),
    responses(
        (status = 204, description = "Purchase deleted with its content; no card leaves the collection"),
        (status = 401, description = "Missing or invalid token"),
        (status = 404, description = "Purchase not found, or not owned by the caller; `code` is `purchase_not_found`"),
    ),
    security(("bearer_auth" = [])),
    tag = "purchases",
)]
pub(crate) async fn delete_purchase(
    AuthenticatedUser(user): AuthenticatedUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    state
        .delete_purchase_use_case
        .delete_purchase(user.id, parse_purchase_id(&id)?)
        .await?;

    Ok(StatusCode::NO_CONTENT)
}
