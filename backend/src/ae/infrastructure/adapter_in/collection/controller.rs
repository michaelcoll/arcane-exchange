use super::dto::{
    AddCollectionEntryRequest, CardEntriesResponse, CardImportResponse, CardImportStartedResponse,
    CollectionCardResponse, CollectionParams, CollectionStatsResponse, MoveCollectionEntryRequest,
    PaginatedCollectionResponse, ScanBatchValidatedResponse, UpdateCollectionEntryRequest,
    ValidateScanBatchRequest,
};
use crate::application::error::AppError;
use crate::domain::binder::BinderId;
use crate::domain::card::{CardId, ImpressionId};
use crate::domain::card_import::CardImportId;
use crate::domain::collection::{BinderFilter, CollectionQuery};
use crate::domain::error::FunctionalError;
use crate::domain::language_code::LanguageCode;
use crate::domain::pagination::PageRequest;
use crate::domain::purchase::PurchaseAmount;
use crate::domain::scan_batch::{ScanBatchId, ScanBatchLine};
use crate::domain::set_name::SetCode;
use crate::infrastructure::AppState;
use crate::infrastructure::adapter_in::auth_extractor::AuthenticatedUser;
use crate::infrastructure::adapter_in::card::dto::{PriceHistoryEntryResponse, PriceHistoryParams};
use crate::infrastructure::adapter_in::{parse_binder_id, parse_entry_id, parse_purchase_id};
use axum::body::to_bytes;
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::routing::{delete, get, patch, post};
use axum_extra::extract::Query;

pub fn create_collection_router() -> axum::Router<AppState> {
    axum::Router::new()
        .route("/", get(get_collection))
        .route("/import", post(import_cards).get(list_card_imports))
        .route("/import/{id}", get(get_card_import))
        .route("/export", get(export_collection))
        .route("/stats", get(get_collection_stats))
        .route("/price-history", get(get_collection_price_history))
        .route(
            "/cards/{set_code}/{collector_number}/{language_code}/entries",
            get(get_collection_entries),
        )
        .route(
            "/cards/{set_code}/{collector_number}/entries",
            get(get_impression_collection_entries),
        )
        .route("/entries", post(add_collection_entry))
        .route("/scan-batches", post(validate_scan_batch))
        .route("/entries/{id}/move", post(move_collection_entry))
        .route("/entries/{id}/purchase-price", delete(clear_purchase_price))
        .route(
            "/entries/{id}",
            patch(update_collection_entry).delete(remove_collection_entry),
        )
}

#[utoipa::path(
    post,
    path = "/collection/import",
    request_body(
        content = String,
        content_type = "text/plain",
        description = "ManaBox CSV content (max 10 MB)",
    ),
    responses(
        (status = 202, description = "Import accepted, processing in the background", body = CardImportStartedResponse),
        (status = 400, description = "Rejected file; `code` is `empty_file`, `malformed_csv`, `binder_export` or `unrecognized_format`"),
        (status = 401, description = "Missing or invalid token"),
        (status = 409, description = "An import is already in progress for this user"),
    ),
    security(("bearer_auth" = [])),
    tag = "collection",
)]
pub(crate) async fn import_cards(
    AuthenticatedUser(user): AuthenticatedUser,
    State(state): State<AppState>,
    body: axum::body::Body,
) -> Result<(StatusCode, axum::Json<CardImportStartedResponse>), AppError> {
    let bytes = to_bytes(body, 10 * 1024 * 1024)
        .await
        .map_err(|e| FunctionalError::WrongFormat(format!("Failed to read body: {}", e)))?;

    let csv = String::from_utf8(bytes.to_vec())
        .map_err(|_| FunctionalError::MalformedCsv("body is not valid UTF-8".to_string()))?;

    tracing::info!("Importing cards for user: {}", user.id);

    let id = state.import_card_use_case.start_import(&csv, user).await?;

    Ok((
        StatusCode::ACCEPTED,
        axum::Json(CardImportStartedResponse { id: id.to_string() }),
    ))
}

#[utoipa::path(
    get,
    path = "/collection/import/{id}",
    params(("id" = String, Path, description = "Import id")),
    responses(
        (status = 200, description = "Import status", body = CardImportResponse),
        (status = 401, description = "Missing or invalid token"),
        (status = 404, description = "Import not found, or not owned by the caller"),
    ),
    security(("bearer_auth" = [])),
    tag = "collection",
)]
pub(crate) async fn get_card_import(
    AuthenticatedUser(user): AuthenticatedUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<axum::Json<CardImportResponse>, AppError> {
    let id = id
        .parse()
        .map(CardImportId)
        .map_err(|_| FunctionalError::ImportNotFound)?;

    let import = state.card_import_query_use_case.find(&id, &user).await?;

    Ok(axum::Json(CardImportResponse::from(import)))
}

#[utoipa::path(
    get,
    path = "/collection/import",
    responses(
        (status = 200, description = "The caller's imports, most recent first", body = Vec<CardImportResponse>),
        (status = 401, description = "Missing or invalid token"),
    ),
    security(("bearer_auth" = [])),
    tag = "collection",
)]
pub(crate) async fn list_card_imports(
    AuthenticatedUser(user): AuthenticatedUser,
    State(state): State<AppState>,
) -> Result<axum::Json<Vec<CardImportResponse>>, AppError> {
    let imports = state.card_import_query_use_case.list(&user).await?;

    Ok(axum::Json(
        imports.into_iter().map(CardImportResponse::from).collect(),
    ))
}

#[utoipa::path(
    get,
    path = "/collection/export",
    responses(
        (status = 200, description = "The whole collection of the caller as a ManaBox collection CSV, one line per card, finish and binder; the header alone when it is empty", body = String, content_type = "text/csv"),
        (status = 401, description = "Missing or invalid token"),
        (status = 409, description = "An import is in progress for this user (`import_already_running`)"),
    ),
    security(("bearer_auth" = [])),
    tag = "collection",
)]
pub(crate) async fn export_collection(
    AuthenticatedUser(user): AuthenticatedUser,
    State(state): State<AppState>,
) -> Result<([(header::HeaderName, &'static str); 1], String), AppError> {
    let csv = state
        .export_collection_use_case
        .export_collection(&user)
        .await?;

    Ok(([(header::CONTENT_TYPE, "text/csv; charset=utf-8")], csv))
}

#[utoipa::path(
    get,
    path = "/collection",
    params(
        ("page" = Option<u32>, Query, description = "Page number, 0-based (default 0). `page * page_size` must not exceed 10000"),
        ("page_size" = Option<u32>, Query, description = "Items per page, 1 to 100 (default 20)"),
        ("sort_by" = Option<super::dto::SortByParam>, Query, description = "Sort field"),
        ("sort_dir" = Option<super::dto::SortDirParam>, Query, description = "Sort direction"),
        ("q" = Option<String>, Query, description = "Fuzzy search on card name or set"),
        ("rarity" = Option<Vec<super::dto::RarityCodeParam>>, Query, description = "Rarity codes, repeated for multiple values (e.g. rarity=C&rarity=U)"),
        ("sets" = Option<String>, Query, description = "Comma-separated set codes"),
        ("binders" = Option<String>, Query, description = "Comma-separated binder identifiers; `none` stands for the copies stored in no binder. Quantities and prices only cover the copies of these binders. An identifier that matches no binder of the player keeps nothing"),
        ("price_min" = Option<u32>, Query, description = "Minimum trend price in cents"),
        ("price_max" = Option<u32>, Query, description = "Maximum trend price in cents"),
    ),
    responses(
        (status = 200, description = "Paginated card collection", body = PaginatedCollectionResponse),
        (status = 400, description = "Pagination out of bounds, or a `binders` value that is neither an identifier nor `none`"),
        (status = 401, description = "Missing or invalid token"),
    ),
    security(("bearer_auth" = [])),
    tag = "collection",
)]
pub(crate) async fn get_collection(
    AuthenticatedUser(user): AuthenticatedUser,
    State(state): State<AppState>,
    Query(params): Query<CollectionParams>,
) -> Result<axum::Json<PaginatedCollectionResponse>, AppError> {
    let pagination = PageRequest {
        page: params.page,
        page_size: params.page_size,
    };

    let rarity = params.rarity.into_iter().map(Into::into).collect();

    let sets = params
        .sets
        .as_deref()
        .unwrap_or("")
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_uppercase)
        .collect::<Vec<_>>();

    let mut binder = BinderFilter::default();
    for value in params
        .binders
        .as_deref()
        .unwrap_or("")
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if value == "none" {
            binder.without_binder = true;
        } else {
            let id = value.parse().map(BinderId).map_err(|_| {
                FunctionalError::InvalidRequest(format!(
                    "binders: '{value}' is neither a binder identifier nor 'none'"
                ))
            })?;
            binder.binders.push(id);
        }
    }

    let query = CollectionQuery {
        pagination,
        sort_by: params.sort_by.into(),
        sort_dir: params.sort_dir.into(),
        search_query: params.q,
        rarity,
        sets,
        binder,
        price_min: params.price_min,
        price_max: params.price_max,
    };

    let result = state
        .get_collection_use_case
        .get_collection(&user.id, query)
        .await?;

    Ok(axum::Json(PaginatedCollectionResponse {
        items: result
            .items
            .into_iter()
            .map(CollectionCardResponse::from)
            .collect(),
        total: result.total,
        page: result.pagination.page(),
        page_size: result.pagination.page_size(),
    }))
}

#[utoipa::path(
    get,
    path = "/collection/stats",
    responses(
        (status = 200, description = "Collection stats for the authenticated user", body = CollectionStatsResponse),
        (status = 401, description = "Missing or invalid token"),
    ),
    security(("bearer_auth" = [])),
    tag = "collection",
)]
pub(crate) async fn get_collection_stats(
    AuthenticatedUser(user): AuthenticatedUser,
    State(state): State<AppState>,
) -> Result<axum::Json<CollectionStatsResponse>, AppError> {
    let stats = state
        .get_collection_stats_use_case
        .get_collection_stats(&user.id)
        .await?;
    Ok(axum::Json(CollectionStatsResponse::from(stats)))
}

#[utoipa::path(
    get,
    path = "/collection/price-history",
    params(
        ("start_date" = Option<String>, Query, description = "Start date (ISO 8601: YYYY-MM-DD, inclusive). Defaults to end_date minus 30 days"),
        ("end_date" = Option<String>, Query, description = "End date (ISO 8601: YYYY-MM-DD, inclusive). Defaults to today"),
    ),
    responses(
        (status = 200, description = "Collection price history", body = Vec<PriceHistoryEntryResponse>),
        (status = 400, description = "Invalid date range (start_date > end_date)"),
        (status = 401, description = "Missing or invalid token"),
    ),
    security(("bearer_auth" = [])),
    tag = "collection",
)]
pub(crate) async fn get_collection_price_history(
    AuthenticatedUser(user): AuthenticatedUser,
    State(state): State<AppState>,
    Query(params): Query<PriceHistoryParams>,
) -> Result<axum::Json<Vec<PriceHistoryEntryResponse>>, AppError> {
    let entries = state
        .get_collection_price_history_use_case
        .get_collection_price_history(&user.id, params.start_date, params.end_date)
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
    path = "/collection/cards/{set_code}/{collector_number}/{language_code}/entries",
    params(
        ("set_code" = String, Path, description = "Set code of the card"),
        ("collector_number" = String, Path, description = "Collector number of the card"),
        ("language_code" = String, Path, description = "Language code of the card"),
    ),
    responses(
        (status = 200, description = "What the caller owns of the card in both finishes, with the quantity committed by accepted trades per finish. Read from the collection itself: an edit shows at once", body = CardEntriesResponse),
        (status = 400, description = "Invalid language code or collector number"),
        (status = 401, description = "Missing or invalid token"),
    ),
    security(("bearer_auth" = [])),
    tag = "collection",
)]
pub(crate) async fn get_collection_entries(
    AuthenticatedUser(user): AuthenticatedUser,
    State(state): State<AppState>,
    Path((set_code, collector_number, language_code)): Path<(String, String, String)>,
) -> Result<axum::Json<CardEntriesResponse>, AppError> {
    let card_id = CardId::try_new(
        set_code.as_str(),
        collector_number,
        LanguageCode::try_new(&language_code)?,
    )?;

    let entries = state
        .get_collection_entries_use_case
        .get_collection_entries(&user.id, card_id)
        .await?;

    Ok(axum::Json(CardEntriesResponse::from(entries)))
}

#[utoipa::path(
    get,
    path = "/collection/cards/{set_code}/{collector_number}/entries",
    params(
        ("set_code" = String, Path, description = "Set code of the Impression"),
        ("collector_number" = String, Path, description = "Collector number of the Impression"),
    ),
    responses(
        (status = 200, description = "What the caller owns of the Impression in every language and both finishes, each entry with its language. The reserved quantity of a finish adds up the quantities committed by accepted trades in all languages. Entries are ordered by finish (normal first), language, binder (none first), then id. An empty list when the caller owns none of it", body = CardEntriesResponse),
        (status = 400, description = "Invalid set code or collector number"),
        (status = 401, description = "Missing or invalid token"),
    ),
    security(("bearer_auth" = [])),
    tag = "collection",
)]
pub(crate) async fn get_impression_collection_entries(
    AuthenticatedUser(user): AuthenticatedUser,
    State(state): State<AppState>,
    Path((set_code, collector_number)): Path<(String, String)>,
) -> Result<axum::Json<CardEntriesResponse>, AppError> {
    let impression = ImpressionId::try_new(SetCode::try_new(set_code)?, collector_number)?;

    let entries = state
        .get_impression_collection_entries_use_case
        .get_impression_collection_entries(&user.id, impression)
        .await?;

    Ok(axum::Json(CardEntriesResponse::from(entries)))
}

#[utoipa::path(
    post,
    path = "/collection/entries",
    request_body = AddCollectionEntryRequest,
    responses(
        (status = 201, description = "The entries of the card, after the addition. The copies join the entry of the same finish and binder when there is one (quantities add up, purchase price averaged, earliest added date), otherwise a new entry is written, with the `purchase_price` when given. With a `purchase_price`, a single card Purchase of the price times the quantity is recorded, dated today, in the same transaction. The card is created when it does not exist yet", body = CardEntriesResponse),
        (status = 400, description = "Quantity out of 1 to 255 (`invalid_quantity`), also when a merge goes over 255; purchase price of 0 or less (`invalid_purchase_price`); `purchase_price` together with `sealed_product_id` (`invalid_request`); invalid set code, collector number or language code"),
        (status = 401, description = "Missing or invalid token"),
        (status = 404, description = "No catalog card has this set and collector number (`card_not_in_catalog`), the binder is not one of the caller's (`binder_not_found`), or the sealed product does not exist, is another player's or is not a sealed product (`purchase_not_found`)"),
    ),
    security(("bearer_auth" = [])),
    tag = "collection",
)]
pub(crate) async fn add_collection_entry(
    AuthenticatedUser(user): AuthenticatedUser,
    State(state): State<AppState>,
    axum::Json(payload): axum::Json<AddCollectionEntryRequest>,
) -> Result<(StatusCode, axum::Json<CardEntriesResponse>), AppError> {
    let card_id = CardId::try_new(
        SetCode::try_new(payload.set_code)?,
        payload.collector_number,
        LanguageCode::try_new(&payload.language_code)?,
    )?;
    let binder_id = payload
        .binder_id
        .as_deref()
        .map(parse_binder_id)
        .transpose()?;

    let entries = state
        .add_collection_entry_use_case
        .add_collection_entry(
            &user.id,
            card_id,
            payload.foil,
            payload.quantity,
            binder_id,
            payload
                .purchase_price
                .map(PurchaseAmount::try_new)
                .transpose()?,
            payload
                .sealed_product_id
                .as_deref()
                .map(parse_purchase_id)
                .transpose()?,
        )
        .await?;

    Ok((
        StatusCode::CREATED,
        axum::Json(CardEntriesResponse::from(entries)),
    ))
}

#[utoipa::path(
    post,
    path = "/collection/scan-batches",
    request_body = ValidateScanBatchRequest,
    responses(
        (status = 201, description = "The batch was added to the collection, all or none, in one transaction. Each line adds its copies like `POST /collection/entries` without purchase price (the card is created when it does not exist yet, copies join the entry of the same card, finish and binder), and joins the content of the sealed product when there is one. No Purchase is recorded", body = ScanBatchValidatedResponse),
        (status = 200, description = "The batch had been validated already: nothing is written, and the answer is the one of the first send", body = ScanBatchValidatedResponse),
        (status = 400, description = "A batch without line or an identifier that is not a UUID (`invalid_request`); quantity out of 1 to 255 (`invalid_quantity`), also when a merge goes over 255; invalid set code, collector number or language code"),
        (status = 401, description = "Missing or invalid token"),
        (status = 404, description = "A line has no catalog card (`card_not_in_catalog`, with `lines` naming the cards concerned), the binder is not one of the caller's (`binder_not_found`), or the sealed product does not exist, is another player's or is a single card Purchase (`purchase_not_found`)"),
    ),
    security(("bearer_auth" = [])),
    tag = "collection",
)]
pub(crate) async fn validate_scan_batch(
    AuthenticatedUser(user): AuthenticatedUser,
    State(state): State<AppState>,
    axum::Json(payload): axum::Json<ValidateScanBatchRequest>,
) -> Result<(StatusCode, axum::Json<ScanBatchValidatedResponse>), AppError> {
    let batch_id = payload
        .batch_id
        .parse()
        .map(ScanBatchId)
        .map_err(|_| FunctionalError::InvalidRequest("batch_id is not a UUID".to_string()))?;
    let binder_id = payload
        .binder_id
        .as_deref()
        .map(parse_binder_id)
        .transpose()?;
    let sealed_product_id = payload
        .sealed_product_id
        .as_deref()
        .map(parse_purchase_id)
        .transpose()?;
    let lines = payload
        .lines
        .into_iter()
        .map(|line| {
            Ok(ScanBatchLine {
                card_id: CardId::try_new(
                    SetCode::try_new(line.set_code)?,
                    line.collector_number,
                    LanguageCode::try_new(&line.language_code)?,
                )?,
                foil: line.foil,
                quantity: line.quantity,
            })
        })
        .collect::<Result<Vec<_>, AppError>>()?;

    let outcome = state
        .validate_scan_batch_use_case
        .validate_scan_batch(&user.id, batch_id, binder_id, sealed_product_id, lines)
        .await?;

    let status = if outcome.already_validated {
        StatusCode::OK
    } else {
        StatusCode::CREATED
    };
    Ok((
        status,
        axum::Json(ScanBatchValidatedResponse {
            copies_added: outcome.copies_added,
        }),
    ))
}

#[utoipa::path(
    patch,
    path = "/collection/entries/{id}",
    params(("id" = String, Path, description = "Collection entry id")),
    request_body = UpdateCollectionEntryRequest,
    responses(
        (status = 200, description = "The entries of the card, after the edit. A finish change onto an existing entry merges the two: quantities add up, purchase price is the average of the prices present weighted by quantity, added date is the earliest", body = CardEntriesResponse),
        (status = 400, description = "Quantity out of 1 to 255 (`invalid_quantity`), also when a merge goes over 255; purchase price of 0 or less (`invalid_purchase_price`)"),
        (status = 401, description = "Missing or invalid token"),
        (status = 404, description = "Entry not found, or not owned by the caller (`collection_entry_not_found`)"),
        (status = 409, description = "The edit would take the owned copies under what accepted trades committed (`reserved_quantity_exceeded`)"),
    ),
    security(("bearer_auth" = [])),
    tag = "collection",
)]
pub(crate) async fn update_collection_entry(
    AuthenticatedUser(user): AuthenticatedUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
    axum::Json(payload): axum::Json<UpdateCollectionEntryRequest>,
) -> Result<axum::Json<CardEntriesResponse>, AppError> {
    let entries = state
        .update_collection_entry_use_case
        .update_collection_entry(
            &user.id,
            parse_entry_id(&id)?,
            payload.quantity,
            payload.foil,
            payload
                .purchase_price
                .map(PurchaseAmount::try_new)
                .transpose()?,
        )
        .await?;

    Ok(axum::Json(CardEntriesResponse::from(entries)))
}

#[utoipa::path(
    post,
    path = "/collection/entries/{id}/move",
    params(("id" = String, Path, description = "Collection entry id")),
    request_body = MoveCollectionEntryRequest,
    responses(
        (status = 200, description = "The entries of the card, after the move. The copies merge into the entry already in the target binder, with the same finish: quantities add up, purchase price is the average of the prices present weighted by quantity, added date is the earliest. The source entry is removed when it empties. A reserved card may be moved: the owned copies do not change", body = CardEntriesResponse),
        (status = 400, description = "Quantity of 0 or over the entry's (`invalid_quantity`), also when a merge goes over 255"),
        (status = 401, description = "Missing or invalid token"),
        (status = 404, description = "Entry not found, or not owned by the caller (`collection_entry_not_found`); binder not found, also another player's (`binder_not_found`)"),
    ),
    security(("bearer_auth" = [])),
    tag = "collection",
)]
pub(crate) async fn move_collection_entry(
    AuthenticatedUser(user): AuthenticatedUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
    axum::Json(payload): axum::Json<MoveCollectionEntryRequest>,
) -> Result<axum::Json<CardEntriesResponse>, AppError> {
    let binder_id = payload
        .binder_id
        .as_deref()
        .map(parse_binder_id)
        .transpose()?;

    let entries = state
        .move_collection_entry_use_case
        .move_collection_entry(&user.id, parse_entry_id(&id)?, binder_id, payload.quantity)
        .await?;

    Ok(axum::Json(CardEntriesResponse::from(entries)))
}

#[utoipa::path(
    delete,
    path = "/collection/entries/{id}/purchase-price",
    params(("id" = String, Path, description = "Collection entry id")),
    responses(
        (status = 200, description = "The entries of the card, after the purchase price of the entry is emptied. An entry without purchase price is returned as is. No Purchase is created or changed, and copies committed to accepted trades do not block it", body = CardEntriesResponse),
        (status = 401, description = "Missing or invalid token"),
        (status = 404, description = "Entry not found, or not owned by the caller (`collection_entry_not_found`)"),
    ),
    security(("bearer_auth" = [])),
    tag = "collection",
)]
pub(crate) async fn clear_purchase_price(
    AuthenticatedUser(user): AuthenticatedUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<axum::Json<CardEntriesResponse>, AppError> {
    let entries = state
        .clear_purchase_price_use_case
        .clear_purchase_price(&user.id, parse_entry_id(&id)?)
        .await?;

    Ok(axum::Json(CardEntriesResponse::from(entries)))
}

#[utoipa::path(
    delete,
    path = "/collection/entries/{id}",
    params(("id" = String, Path, description = "Collection entry id")),
    responses(
        (status = 204, description = "Entry removed"),
        (status = 401, description = "Missing or invalid token"),
        (status = 404, description = "Entry not found, or not owned by the caller (`collection_entry_not_found`)"),
        (status = 409, description = "The removal would take the owned copies under what accepted trades committed (`reserved_quantity_exceeded`)"),
    ),
    security(("bearer_auth" = [])),
    tag = "collection",
)]
pub(crate) async fn remove_collection_entry(
    AuthenticatedUser(user): AuthenticatedUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    state
        .remove_collection_entry_use_case
        .remove_collection_entry(&user.id, parse_entry_id(&id)?)
        .await?;

    Ok(StatusCode::NO_CONTENT)
}
