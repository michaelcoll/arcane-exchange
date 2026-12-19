use super::dto::*;
use crate::application::error::{AppError, InfraError};
use crate::application::use_case::{
    MockExportCollectionUseCase, MockGetCardImportUseCase, MockGetCollectionPriceHistoryUseCase,
    MockGetCollectionStatsUseCase, MockGetCollectionUseCase, MockImportCardUseCase,
};
use crate::domain::card::{Card, CollectionEntry};
use crate::domain::card_import::{CardImport, CardImportId, CardImportStatus};
use crate::domain::collection::{CollectionSortField, SortDirection};
use crate::domain::collection_stats::{BinderInfo, CollectionStats};
use crate::domain::error::FunctionalError;
use crate::domain::language_code::LanguageCode;
use crate::domain::pagination::{PageRequest, Paginated, Pagination};
use crate::domain::price::{Price, PriceGuide, PriceHistoryEntry};
use crate::domain::rarity_code::RarityCode;
use crate::domain::user::User;
use crate::infrastructure::adapter_in::default_page_size;
use crate::infrastructure::testing::{
    BEARER, assert_error, assert_routes_refuse_anonymous, authed, json_of, send,
};
use crate::infrastructure::{AppState, create_router};
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use chrono::NaiveDate;
use serde_json::json;
use std::sync::Arc;

const CSV_HEADER: &str = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added";

fn collection_app(mock: MockGetCollectionUseCase) -> axum::Router {
    create_router(AppState {
        get_collection_use_case: Arc::new(mock),
        ..AppState::for_testing()
    })
}

fn stats_app(mock: MockGetCollectionStatsUseCase) -> axum::Router {
    create_router(AppState {
        get_collection_stats_use_case: Arc::new(mock),
        ..AppState::for_testing()
    })
}

fn import_card_app(mock: MockImportCardUseCase) -> axum::Router {
    create_router(AppState {
        import_card_use_case: Arc::new(mock),
        ..AppState::for_testing()
    })
}

fn card_import_query_app(mock: MockGetCardImportUseCase) -> axum::Router {
    create_router(AppState {
        card_import_query_use_case: Arc::new(mock),
        ..AppState::for_testing()
    })
}

fn export_app(mock: MockExportCollectionUseCase) -> axum::Router {
    create_router(AppState {
        export_collection_use_case: Arc::new(mock),
        ..AppState::for_testing()
    })
}

fn price_history_app(mock: MockGetCollectionPriceHistoryUseCase) -> axum::Router {
    create_router(AppState {
        get_collection_price_history_use_case: Arc::new(mock),
        ..AppState::for_testing()
    })
}

fn make_card(set_code: &str, collector_number: &str) -> Card {
    Card::new(
        set_code,
        format!("Set {}", set_code),
        collector_number,
        LanguageCode::EN,
        false,
        "Test Card",
        RarityCode::C,
        1,
        100,
    )
}

fn make_paginated(items: Vec<Card>, page: u32, page_size: u32) -> Paginated<Card> {
    let total = items.len() as u64;
    let pagination = Pagination::try_new(page, page_size, u32::MAX).unwrap();
    Paginated {
        items,
        total,
        pagination,
    }
}

/// A mock of the collection use case that answers an empty first page to the queries matching
/// `matches`, and fails the test (no expectation matches) for any other.
fn expecting_collection(
    matches: impl Fn(&crate::domain::collection::CollectionQuery<PageRequest>) -> bool + Send + 'static,
) -> MockGetCollectionUseCase {
    let mut mock = MockGetCollectionUseCase::new();
    mock.expect_get_collection()
        .withf(move |_, q| matches(q))
        .times(1)
        .returning(|_, _| Box::pin(async { Ok(make_paginated(vec![], 0, 20)) }));
    mock
}

#[tokio::test]
async fn every_route_refuses_an_anonymous_request() {
    let routes = [
        (Method::GET, "/collection"),
        (Method::POST, "/collection/import"),
        (Method::GET, "/collection/import"),
        (
            Method::GET,
            "/collection/import/6f2f0e5e-6b52-4b3e-9f0c-0d2c3f1d9a11",
        ),
        (Method::GET, "/collection/export"),
        (Method::GET, "/collection/stats"),
        (Method::GET, "/collection/price-history"),
        (Method::GET, "/collection/cards/FDN/1/EN/entries"),
        (Method::POST, "/collection/entries"),
        (Method::POST, "/collection/scan-batches"),
        (
            Method::PATCH,
            "/collection/entries/6f2f0e5e-6b52-4b3e-9f0c-0d2c3f1d9a11",
        ),
        (
            Method::POST,
            "/collection/entries/6f2f0e5e-6b52-4b3e-9f0c-0d2c3f1d9a11/move",
        ),
        (
            Method::DELETE,
            "/collection/entries/6f2f0e5e-6b52-4b3e-9f0c-0d2c3f1d9a11",
        ),
        (
            Method::DELETE,
            "/collection/entries/6f2f0e5e-6b52-4b3e-9f0c-0d2c3f1d9a11/purchase-price",
        ),
    ];

    assert_routes_refuse_anonymous(|| create_router(AppState::for_testing()), &routes).await;
}

#[tokio::test]
async fn get_collection_returns_empty_response_when_collection_is_empty() {
    let mut mock = MockGetCollectionUseCase::new();
    mock.expect_get_collection()
        .times(1)
        .returning(|_, _| Box::pin(async { Ok(make_paginated(vec![], 0, 20)) }));

    let response = authed(collection_app(mock), Method::GET, "/collection").await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        json_of(response).await,
        json!({ "items": [], "total": 0, "page": 0, "page_size": 20 })
    );
}

#[tokio::test]
async fn get_collection_returns_empty_items_with_nonzero_total_for_page_beyond_last_result() {
    let mut mock = MockGetCollectionUseCase::new();
    mock.expect_get_collection().times(1).returning(|_, _| {
        Box::pin(async {
            Ok(Paginated {
                items: vec![],
                total: 12,
                pagination: Pagination::try_new(5, 20, u32::MAX).unwrap(),
            })
        })
    });

    let response = authed(collection_app(mock), Method::GET, "/collection?page=5").await;

    assert_eq!(response.status(), StatusCode::OK);
    let body = json_of(response).await;
    assert_eq!(body["items"], json!([]));
    assert_eq!(body["total"], 12);
}

#[tokio::test]
async fn get_collection_returns_cards_from_use_case() {
    let mut mock = MockGetCollectionUseCase::new();
    mock.expect_get_collection()
        .withf(|user_id, _| *user_id == User::for_testing().id)
        .times(1)
        .returning(|_, _| {
            Box::pin(async {
                Ok(make_paginated(
                    vec![make_card("FDN", "1"), make_card("GPT", "32")],
                    0,
                    20,
                ))
            })
        });

    let response = authed(collection_app(mock), Method::GET, "/collection").await;

    assert_eq!(response.status(), StatusCode::OK);
    let body = json_of(response).await;
    assert_eq!(body["items"].as_array().unwrap().len(), 2);
    assert_eq!(body["total"], 2);
}

#[tokio::test]
async fn get_collection_propagates_error_from_use_case() {
    let mut mock = MockGetCollectionUseCase::new();
    mock.expect_get_collection().times(1).returning(|_, _| {
        Box::pin(async {
            Err(AppError::Infra(InfraError::RepositoryError(
                "db failure".to_string(),
            )))
        })
    });

    let response = authed(collection_app(mock), Method::GET, "/collection").await;

    assert_error(response, StatusCode::INTERNAL_SERVER_ERROR, "internal").await;
}

#[tokio::test]
async fn get_collection_rejects_negative_page_with_bad_request() {
    let response = authed(
        create_router(AppState::for_testing()),
        Method::GET,
        "/collection?page=-1&page_size=20",
    )
    .await;

    assert_error(response, StatusCode::BAD_REQUEST, "invalid_request").await;
}

#[tokio::test]
async fn get_collection_rejects_non_numeric_page_size_with_bad_request() {
    let response = authed(
        create_router(AppState::for_testing()),
        Method::GET,
        "/collection?page=0&page_size=abc",
    )
    .await;

    assert_error(response, StatusCode::BAD_REQUEST, "invalid_request").await;
}

#[tokio::test]
async fn get_collection_passes_the_requested_page_to_the_use_case_unvalidated() {
    // Validating the page against the collection's depth limit is the use case's job: the
    // controller forwards whatever the client asked for, even a page the use case will reject.
    let mut mock = MockGetCollectionUseCase::new();
    mock.expect_get_collection()
        .withf(|_, q| {
            q.pagination
                == PageRequest {
                    page: 1000,
                    page_size: 9999,
                }
        })
        .times(1)
        .returning(|_, _| {
            Box::pin(async {
                Err(AppError::Functional(FunctionalError::InvalidPageSize {
                    requested: 9999,
                    max: 100,
                }))
            })
        });

    let response = authed(
        collection_app(mock),
        Method::GET,
        "/collection?page=1000&page_size=9999",
    )
    .await;

    assert_error(response, StatusCode::BAD_REQUEST, "invalid_page_size").await;
}

#[tokio::test]
async fn get_collection_passes_pagination_params_to_use_case() {
    let mut mock = MockGetCollectionUseCase::new();
    mock.expect_get_collection()
        .withf(|_, q| {
            q.pagination
                == PageRequest {
                    page: 3,
                    page_size: 5,
                }
        })
        .times(1)
        .returning(|_, q| {
            let PageRequest { page, page_size } = q.pagination;
            Box::pin(async move { Ok(make_paginated(vec![], page, page_size)) })
        });

    let response = authed(
        collection_app(mock),
        Method::GET,
        "/collection?page=3&page_size=5",
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);
    let body = json_of(response).await;
    assert_eq!(body["page"], 3);
    assert_eq!(body["page_size"], 5);
}

#[tokio::test]
async fn get_collection_maps_card_fields_correctly() {
    let mut mock = MockGetCollectionUseCase::new();
    mock.expect_get_collection().times(1).returning(|_, _| {
        Box::pin(async { Ok(make_paginated(vec![make_card("FDN", "42")], 0, 20)) })
    });

    let response = authed(collection_app(mock), Method::GET, "/collection").await;

    assert_eq!(response.status(), StatusCode::OK);
    let body = json_of(response).await;
    let item = &body["items"][0];
    assert_eq!(item["set_code"], "FDN");
    assert_eq!(item["collector_number"], "42");
    assert_eq!(item["language_code"], "EN");
    assert_eq!(item["foil"], false);
    assert_eq!(item["name"], "Test Card");
    assert_eq!(item["collection_entry"]["quantity"], 1);
    assert_eq!(item["collection_entry"]["purchase_price"], 100);
    assert!(item.get("owner_count").is_none());
    assert_eq!(item["price_guide"], json!(null));
}

#[tokio::test]
async fn get_collection_maps_foil_card_correctly() {
    let card = Card::new(
        "FDN",
        "Set FDN",
        "99",
        LanguageCode::EN,
        true,
        "Foil Card",
        RarityCode::R,
        2,
        500,
    );

    let mut mock = MockGetCollectionUseCase::new();
    mock.expect_get_collection()
        .times(1)
        .returning(move |_, _| {
            let c = card.clone();
            Box::pin(async move { Ok(make_paginated(vec![c], 0, 20)) })
        });

    let response = authed(collection_app(mock), Method::GET, "/collection").await;

    assert_eq!(response.status(), StatusCode::OK);
    let body = json_of(response).await;
    let item = &body["items"][0];
    assert_eq!(item["foil"], true);
    assert_eq!(item["name"], "Foil Card");
    assert_eq!(item["collection_entry"]["quantity"], 2);
    assert_eq!(item["collection_entry"]["purchase_price"], 500);
}

#[tokio::test]
async fn get_collection_serialises_an_absent_purchase_price_as_null() {
    let mut card = make_card("FDN", "42");
    if let CollectionEntry::Mine { purchase_price, .. } = &mut card.collection_entry {
        *purchase_price = None;
    }

    let mut mock = MockGetCollectionUseCase::new();
    mock.expect_get_collection()
        .times(1)
        .returning(move |_, _| {
            let c = card.clone();
            Box::pin(async move { Ok(make_paginated(vec![c], 0, 20)) })
        });

    let response = authed(collection_app(mock), Method::GET, "/collection").await;

    assert_eq!(response.status(), StatusCode::OK);
    let body = json_of(response).await;
    let entry = &body["items"][0]["collection_entry"];
    assert_eq!(entry["quantity"], 1);
    assert_eq!(entry["purchase_price"], json!(null));
}

#[tokio::test]
async fn get_collection_maps_price_guide_fields_when_card_has_prices() {
    let mut card = make_card("FDN", "1");
    card.price_guide = Some(PriceGuide {
        low: Price { value: Some(100) },
        avg: Price { value: Some(200) },
        trend: Price { value: Some(300) },
    });

    let mut mock = MockGetCollectionUseCase::new();
    mock.expect_get_collection()
        .times(1)
        .returning(move |_, _| {
            let c = card.clone();
            Box::pin(async move { Ok(make_paginated(vec![c], 0, 20)) })
        });

    let response = authed(collection_app(mock), Method::GET, "/collection").await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        json_of(response).await["items"][0]["price_guide"],
        json!({ "low": 100, "avg": 200, "trend": 300 })
    );
}

#[tokio::test]
async fn get_collection_preserves_total_independent_of_page_items() {
    let mut mock = MockGetCollectionUseCase::new();
    mock.expect_get_collection().times(1).returning(|_, _| {
        Box::pin(async {
            Ok(Paginated {
                items: vec![make_card("FDN", "1")],
                total: 42,
                pagination: Pagination::try_new(2, 1, u32::MAX).unwrap(),
            })
        })
    });

    let response = authed(
        collection_app(mock),
        Method::GET,
        "/collection?page=2&page_size=1",
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);
    let body = json_of(response).await;
    assert_eq!(body["total"], 42);
    assert_eq!(body["items"].as_array().unwrap().len(), 1);
    assert_eq!(body["page"], 2);
    assert_eq!(body["page_size"], 1);
}

#[tokio::test]
async fn get_collection_passes_sort_by_to_use_case() {
    let variants = [
        ("avg", CollectionSortField::Avg),
        ("trend", CollectionSortField::Trend),
        ("set_code", CollectionSortField::SetCode),
        ("language_code", CollectionSortField::LanguageCode),
    ];

    for (input, expected) in variants {
        let mock = expecting_collection({
            let value = expected.clone();
            move |q| q.sort_by == value
        });

        let response = authed(
            collection_app(mock),
            Method::GET,
            &format!("/collection?sort_by={input}"),
        )
        .await;

        assert_eq!(
            response.status(),
            StatusCode::OK,
            "sort_by={input} should pass {expected:?} to use case"
        );
    }
}

#[tokio::test]
async fn get_collection_passes_sort_dir_to_use_case() {
    let variants = [("asc", SortDirection::Asc), ("desc", SortDirection::Desc)];

    for (input, expected) in variants {
        let mock = expecting_collection({
            let value = expected.clone();
            move |q| q.sort_dir == value
        });

        let response = authed(
            collection_app(mock),
            Method::GET,
            &format!("/collection?sort_dir={input}"),
        )
        .await;

        assert_eq!(
            response.status(),
            StatusCode::OK,
            "sort_dir={input} should pass {expected:?} to use case"
        );
    }
}

#[tokio::test]
async fn get_collection_passes_search_query_to_use_case() {
    let mock = expecting_collection(|q| q.search_query == Some("gob".to_string()));

    let response = authed(collection_app(mock), Method::GET, "/collection?q=gob").await;

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn get_collection_passes_none_search_query_when_q_is_absent() {
    let mock = expecting_collection(|q| q.search_query.is_none());

    let response = authed(collection_app(mock), Method::GET, "/collection").await;

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn get_collection_parses_repeated_rarity_query_params_into_rarity_codes() {
    let mock = expecting_collection(|q| q.rarity == vec![RarityCode::C, RarityCode::U]);

    let response = authed(
        collection_app(mock),
        Method::GET,
        "/collection?rarity=C&rarity=U",
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn get_collection_defaults_rarity_to_empty_when_absent() {
    let mock = expecting_collection(|q| q.rarity.is_empty());

    let response = authed(collection_app(mock), Method::GET, "/collection").await;

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn get_collection_passes_all_query_params_to_use_case() {
    let mock = expecting_collection(|q| {
        q.pagination
            == PageRequest {
                page: 5,
                page_size: 50,
            }
            && q.sort_by == CollectionSortField::Avg
            && q.sort_dir == SortDirection::Asc
            && q.search_query == Some("goblin".to_string())
            && q.rarity == vec![RarityCode::C, RarityCode::R]
            && q.sets == vec!["FDN".to_string(), "GPT".to_string()]
            && q.price_min == Some(100)
            && q.price_max == Some(5000)
    });

    let response = authed(
        collection_app(mock),
        Method::GET,
        "/collection?page=5&page_size=50&sort_by=avg&sort_dir=asc&q=goblin&rarity=C&rarity=R&sets=FDN,GPT&price_min=100&price_max=5000",
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn get_collection_applies_the_defaults_when_no_query_param_is_given() {
    let mock = expecting_collection(|q| {
        q.pagination
            == PageRequest {
                page: 0,
                page_size: 20,
            }
            && q.sort_by == CollectionSortField::Trend
            && q.sort_dir == SortDirection::Desc
            && q.search_query.is_none()
            && q.rarity.is_empty()
            && q.sets.is_empty()
            && q.price_min.is_none()
            && q.price_max.is_none()
    });

    let response = authed(collection_app(mock), Method::GET, "/collection").await;

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn get_collection_decodes_a_plus_as_a_space_and_keeps_the_other_defaults() {
    let mock = expecting_collection(|q| {
        q.pagination
            == PageRequest {
                page: 0,
                page_size: 20,
            }
            && q.sort_by == CollectionSortField::Trend
            && q.sort_dir == SortDirection::Desc
            && q.search_query == Some("ancestral reveal".to_string())
            && q.rarity.is_empty()
            && q.sets.is_empty()
            && q.price_min == Some(1000)
            && q.price_max.is_none()
    });

    let response = authed(
        collection_app(mock),
        Method::GET,
        "/collection?q=ancestral+reveal&price_min=1000",
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);
}

fn import_request(body: impl Into<Body>) -> Request<Body> {
    Request::builder()
        .method(Method::POST)
        .uri("/collection/import")
        .header(header::AUTHORIZATION, BEARER)
        .header(header::CONTENT_TYPE, "text/plain")
        .body(body.into())
        .unwrap()
}

fn import_app_expecting(csv: &str) -> axum::Router {
    let expected = csv.to_string();
    let mut mock = MockImportCardUseCase::new();
    mock.expect_start_import()
        .withf(move |csv, user| csv == expected && *user == User::for_testing())
        .times(1)
        .returning(|_, _| Box::pin(async { Ok(CardImportId::new()) }));
    import_card_app(mock)
}

async fn assert_import_accepted(csv: String) {
    let response = send(import_app_expecting(&csv), import_request(csv)).await;

    assert_eq!(response.status(), StatusCode::ACCEPTED);
    assert!(!json_of(response).await["id"].as_str().unwrap().is_empty());
}

#[tokio::test]
async fn import_cards_succeeds_with_valid_csv() {
    assert_import_accepted(format!(
        "{CSV_HEADER}\n\
        bulk,binder,Goblin Boarders,FDN,Foundations,87,normal,common,3,101506,4409a063-bf2a-4a49-803e-3ce6bd474353,0.08,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z"
    ))
    .await;
}

#[tokio::test]
async fn import_cards_succeeds_with_multiple_cards() {
    assert_import_accepted(format!(
        "{CSV_HEADER}\n\
        bulk,binder,Goblin Boarders,FDN,Foundations,87,normal,common,3,101506,4409a063-bf2a-4a49-803e-3ce6bd474353,0.08,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z\n\
        bulk,binder,Repeal,GPT,Guildpact,32,normal,common,2,27563,9e7dd929-4bba-46a6-86c9-b8ed853eb721,0.17,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z"
    ))
    .await;
}

#[tokio::test]
async fn import_cards_succeeds_with_foil_cards() {
    assert_import_accepted(format!(
        "{CSV_HEADER}\n\
        bulk,binder,Sol Ring,FDN,Foundations,42,foil,mythic,1,101500,11111111-1111-1111-1111-111111111111,5.00,false,false,false,near_mint,en,false,EUR,2026-02-05T20:44:45.815Z"
    ))
    .await;
}

#[tokio::test]
async fn import_cards_succeeds_with_special_characters_in_card_name() {
    assert_import_accepted(format!(
        "{CSV_HEADER}\n\
        bulk,binder,\"Dwynen, Gilt-Leaf Daen\",FDN,Foundations,217,normal,uncommon,2,100086,01c00d7b-7fac-4f8c-a1ea-de2cf4d06627,0.2,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z"
    ))
    .await;
}

#[tokio::test]
async fn import_cards_fails_with_invalid_utf8() {
    let mut mock = MockImportCardUseCase::new();
    mock.expect_start_import().never();

    let response = send(
        import_card_app(mock),
        import_request(vec![0xFF, 0xFE, 0xFD]),
    )
    .await;

    assert_error(response, StatusCode::BAD_REQUEST, "malformed_csv").await;
}

#[tokio::test]
async fn import_cards_returns_conflict_when_already_running() {
    let mut mock = MockImportCardUseCase::new();
    mock.expect_start_import().times(1).returning(|_, _| {
        Box::pin(async { Err(AppError::Functional(FunctionalError::ImportAlreadyRunning)) })
    });

    let response = send(
        import_card_app(mock),
        import_request(format!(
            "{CSV_HEADER}\n\
            bulk,binder,Goblin Boarders,FDN,Foundations,87,normal,common,3,101506,4409a063-bf2a-4a49-803e-3ce6bd474353,0.08,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z"
        )),
    )
    .await;

    assert_error(response, StatusCode::CONFLICT, "import_already_running").await;
}

fn sample_card_import() -> CardImport {
    CardImport {
        id: CardImportId::new(),
        user_id: User::for_testing().id,
        status: CardImportStatus::Completed,
        source_lines: 1,
        total_lines: 1,
        processed_lines: 1,
        line_errors: vec![],
        line_error_count: 0,
        error_message: None,
        error_code: None,
        created_at: chrono::Utc::now(),
        finished_at: Some(chrono::Utc::now()),
    }
}

#[tokio::test]
async fn get_card_import_returns_the_import_when_owned_by_the_caller() {
    let import = sample_card_import();
    let import_id = import.id;

    let mut mock = MockGetCardImportUseCase::new();
    mock.expect_find()
        .withf(move |id, user| *id == import_id && *user == User::for_testing())
        .times(1)
        .returning(move |_, _| {
            let import = import.clone();
            Box::pin(async move { Ok(import) })
        });

    let response = authed(
        card_import_query_app(mock),
        Method::GET,
        &format!("/collection/import/{import_id}"),
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);
    let body = json_of(response).await;
    assert_eq!(body["id"], import_id.to_string());
    assert_eq!(body["status"], "completed");
}

#[tokio::test]
async fn get_card_import_exposes_the_error_code_of_a_failed_import() {
    let mut import = sample_card_import();
    import.status = CardImportStatus::Failed;
    import.error_message = Some("no valid line in file".to_string());
    import.error_code = Some("no_valid_line".to_string());
    let import_id = import.id;

    let mut mock = MockGetCardImportUseCase::new();
    mock.expect_find().times(1).returning(move |_, _| {
        let import = import.clone();
        Box::pin(async move { Ok(import) })
    });

    let response = authed(
        card_import_query_app(mock),
        Method::GET,
        &format!("/collection/import/{import_id}"),
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);
    let body = json_of(response).await;
    assert_eq!(body["status"], "failed");
    assert_eq!(body["error_code"], "no_valid_line");
}

#[tokio::test]
async fn get_card_import_returns_not_found_for_unknown_or_foreign_import() {
    let mut mock = MockGetCardImportUseCase::new();
    mock.expect_find().times(1).returning(|_, _| {
        Box::pin(async { Err(AppError::Functional(FunctionalError::ImportNotFound)) })
    });

    let response = authed(
        card_import_query_app(mock),
        Method::GET,
        &format!("/collection/import/{}", uuid::Uuid::new_v4()),
    )
    .await;

    assert_error(response, StatusCode::NOT_FOUND, "import_not_found").await;
}

#[tokio::test]
async fn list_card_imports_returns_the_callers_imports() {
    let import = sample_card_import();
    let import_id = import.id;

    let mut mock = MockGetCardImportUseCase::new();
    mock.expect_list()
        .withf(|user| *user == User::for_testing())
        .times(1)
        .returning(move |_| {
            let import = import.clone();
            Box::pin(async move { Ok(vec![import]) })
        });

    let response = authed(
        card_import_query_app(mock),
        Method::GET,
        "/collection/import",
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);
    let body = json_of(response).await;
    assert_eq!(body.as_array().unwrap().len(), 1);
    assert_eq!(body[0]["id"], import_id.to_string());
}

#[tokio::test]
async fn get_collection_stats_returns_stats_from_use_case() {
    let mut mock = MockGetCollectionStatsUseCase::new();
    mock.expect_get_collection_stats()
        .withf(|user_id| *user_id == User::for_testing().id)
        .times(1)
        .returning(|_| {
            Box::pin(async {
                Ok(CollectionStats {
                    total_cards: 42,
                    unique_cards: 10,
                    price_trend_min: Price::from_cents(100),
                    price_trend_max: Price::from_cents(5000),
                    binders: vec![BinderInfo {
                        name: "Trade Binder".to_string(),
                        card_count: 12,
                    }],
                })
            })
        });

    let response = authed(stats_app(mock), Method::GET, "/collection/stats").await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        json_of(response).await,
        json!({
            "total_cards": 42,
            "unique_cards": 10,
            "price_trend_min": 100,
            "price_trend_max": 5000,
            "binders": [{ "name": "Trade Binder", "card_count": 12 }],
        })
    );
}

#[tokio::test]
async fn get_collection_stats_returns_empty_for_empty_collection() {
    let mut mock = MockGetCollectionStatsUseCase::new();
    mock.expect_get_collection_stats().times(1).returning(|_| {
        Box::pin(async {
            Ok(CollectionStats {
                total_cards: 0,
                unique_cards: 0,
                price_trend_min: Price::empty(),
                price_trend_max: Price::empty(),
                binders: vec![],
            })
        })
    });

    let response = authed(stats_app(mock), Method::GET, "/collection/stats").await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        json_of(response).await,
        json!({
            "total_cards": 0,
            "unique_cards": 0,
            "price_trend_min": null,
            "price_trend_max": null,
            "binders": [],
        })
    );
}

#[tokio::test]
async fn get_collection_stats_propagates_error_from_use_case() {
    let mut mock = MockGetCollectionStatsUseCase::new();
    mock.expect_get_collection_stats().times(1).returning(|_| {
        Box::pin(async {
            Err(AppError::Infra(InfraError::RepositoryError(
                "db failure".to_string(),
            )))
        })
    });

    let response = authed(stats_app(mock), Method::GET, "/collection/stats").await;

    assert_error(response, StatusCode::INTERNAL_SERVER_ERROR, "internal").await;
}

#[tokio::test]
async fn get_collection_price_history_returns_entries() {
    let mut mock = MockGetCollectionPriceHistoryUseCase::new();
    mock.expect_get_collection_price_history()
        .withf(|user_id, start, end| {
            *user_id == User::for_testing().id
                && *start == NaiveDate::from_ymd_opt(2025, 1, 1)
                && *end == NaiveDate::from_ymd_opt(2025, 1, 31)
        })
        .times(1)
        .returning(|_, _, _| {
            Box::pin(async {
                Ok(vec![PriceHistoryEntry {
                    date: NaiveDate::from_ymd_opt(2025, 1, 15).unwrap(),
                    price_guide: PriceGuide {
                        low: Price { value: Some(100) },
                        trend: Price { value: Some(150) },
                        avg: Price { value: Some(130) },
                    },
                }])
            })
        });

    let response = authed(
        price_history_app(mock),
        Method::GET,
        "/collection/price-history?start_date=2025-01-01&end_date=2025-01-31",
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        json_of(response).await,
        json!([{ "date": "2025-01-15", "low": 100, "trend": 150, "avg": 130 }])
    );
}

#[tokio::test]
async fn get_collection_price_history_returns_empty_list() {
    let mut mock = MockGetCollectionPriceHistoryUseCase::new();
    mock.expect_get_collection_price_history()
        .times(1)
        .returning(|_, _, _| Box::pin(async { Ok(vec![]) }));

    let response = authed(
        price_history_app(mock),
        Method::GET,
        "/collection/price-history?start_date=2025-01-01&end_date=2025-01-31",
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(json_of(response).await, json!([]));
}

#[tokio::test]
async fn get_collection_price_history_propagates_use_case_error() {
    let mut mock = MockGetCollectionPriceHistoryUseCase::new();
    mock.expect_get_collection_price_history()
        .times(1)
        .returning(|_, _, _| {
            Box::pin(async {
                Err(AppError::Functional(FunctionalError::WrongFormat(
                    "start_date must be before or equal to end_date".to_string(),
                )))
            })
        });

    let response = authed(
        price_history_app(mock),
        Method::GET,
        "/collection/price-history?start_date=2025-02-01&end_date=2025-01-01",
    )
    .await;

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let body = json_of(response).await;
    assert_eq!(body["code"], "wrong_format");
    assert_eq!(
        body["error"],
        "start_date must be before or equal to end_date"
    );
}

#[tokio::test]
async fn get_collection_price_history_passes_missing_dates_through_to_use_case() {
    let mut mock = MockGetCollectionPriceHistoryUseCase::new();
    mock.expect_get_collection_price_history()
        .withf(|_, s, e| s.is_none() && e.is_none())
        .times(1)
        .returning(|_, _, _| Box::pin(async { Ok(vec![]) }));

    let response = authed(
        price_history_app(mock),
        Method::GET,
        "/collection/price-history",
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);
}

#[test]
fn sort_by_param_from_mapping_is_complete() {
    assert_eq!(
        CollectionSortField::from(SortByParam::Avg),
        CollectionSortField::Avg
    );
    assert_eq!(
        CollectionSortField::from(SortByParam::Trend),
        CollectionSortField::Trend
    );
    assert_eq!(
        CollectionSortField::from(SortByParam::SetCode),
        CollectionSortField::SetCode
    );
    assert_eq!(
        CollectionSortField::from(SortByParam::LanguageCode),
        CollectionSortField::LanguageCode
    );
    assert_eq!(
        CollectionSortField::from(SortByParam::AddedAt),
        CollectionSortField::AddedAt
    );
}

#[test]
fn sort_dir_param_from_mapping_is_complete() {
    assert_eq!(SortDirection::from(SortDirParam::Asc), SortDirection::Asc);
    assert_eq!(SortDirection::from(SortDirParam::Desc), SortDirection::Desc);
}

#[test]
fn rarity_code_param_from_mapping_is_complete() {
    assert_eq!(RarityCode::from(RarityCodeParam::C), RarityCode::C);
    assert_eq!(RarityCode::from(RarityCodeParam::U), RarityCode::U);
    assert_eq!(RarityCode::from(RarityCodeParam::R), RarityCode::R);
    assert_eq!(RarityCode::from(RarityCodeParam::M), RarityCode::M);
    assert_eq!(RarityCode::from(RarityCodeParam::S), RarityCode::S);
}

#[test]
fn default_page_size_returns_20() {
    assert_eq!(default_page_size(), 20);
}

#[test]
fn collection_params_default_values() {
    let params = CollectionParams::default();
    assert_eq!(params.page, 0);
    assert_eq!(params.page_size, 20);
    assert_eq!(params.sort_by, SortByParam::Trend);
    assert_eq!(params.sort_dir, SortDirParam::Desc);
    assert!(params.q.is_none());
    assert!(params.rarity.is_empty());
    assert!(params.sets.is_none());
    assert!(params.price_min.is_none());
    assert!(params.price_max.is_none());
}

mod entries {
    use super::*;
    use crate::application::use_case::{
        MockAddCollectionEntryUseCase, MockClearPurchasePriceUseCase,
        MockGetCollectionEntriesUseCase, MockGetImpressionCollectionEntriesUseCase,
        MockMoveCollectionEntryUseCase, MockRemoveCollectionEntryUseCase,
        MockUpdateCollectionEntryUseCase,
    };
    use crate::domain::binder::BinderId;
    use crate::domain::collection_entry::{
        CardEntries, CollectionEntryDetail, CollectionEntryId, EntryBinder,
    };
    use crate::domain::language_code::LanguageCode;
    use crate::infrastructure::testing::authed_json;
    use chrono::{TimeZone, Utc};
    use uuid::Uuid;

    const ENTRY_ID: &str = "6f2f0e5e-6b52-4b3e-9f0c-0d2c3f1d9a11";

    fn card_entries() -> CardEntries {
        CardEntries {
            entries: vec![
                CollectionEntryDetail {
                    id: CollectionEntryId(ENTRY_ID.parse().unwrap()),
                    language_code: LanguageCode::FR,
                    foil: false,
                    binder: Some(EntryBinder {
                        id: BinderId(Uuid::nil()),
                        name: "Trade".to_string(),
                    }),
                    quantity: 2,
                    purchase_price: Some(500),
                    added_at: Utc.with_ymd_and_hms(2026, 1, 2, 3, 4, 5).unwrap(),
                },
                CollectionEntryDetail {
                    id: CollectionEntryId(Uuid::nil()),
                    language_code: LanguageCode::EN,
                    foil: true,
                    binder: None,
                    quantity: 1,
                    purchase_price: None,
                    added_at: Utc.with_ymd_and_hms(2026, 1, 2, 3, 4, 5).unwrap(),
                },
            ],
            reserved_normal: 1,
            reserved_foil: 0,
        }
    }

    #[tokio::test]
    async fn get_returns_the_entries_with_the_reserved_quantity() {
        let mut mock = MockGetCollectionEntriesUseCase::new();
        mock.expect_get_collection_entries()
            .times(1)
            .withf(|_, card_id| {
                card_id.impression.collector_number == "1"
                    && card_id.impression.set_code.to_string() == "FDN"
            })
            .returning(|_, _| Box::pin(async { Ok(card_entries()) }));
        let app = create_router(AppState {
            get_collection_entries_use_case: Arc::new(mock),
            ..AppState::for_testing()
        });

        let response = authed(app, Method::GET, "/collection/cards/FDN/1/FR/entries").await;

        assert_eq!(response.status(), StatusCode::OK);
        let body = json_of(response).await;
        assert_eq!(body["reserved_quantity"], json!({ "normal": 1, "foil": 0 }));
        assert_eq!(body["entries"][0]["id"], ENTRY_ID);
        assert_eq!(
            body["entries"][0]["binder"],
            json!({ "id": Uuid::nil().to_string(), "name": "Trade" })
        );
        assert_eq!(body["entries"][0]["purchase_price"], 500);
        assert!(body["entries"][1].get("binder").is_none_or(|b| b.is_null()));
        assert!(body["entries"][1]["purchase_price"].is_null());
    }

    #[tokio::test]
    async fn get_by_card_still_answers_and_gives_the_language_of_each_entry() {
        let mut mock = MockGetCollectionEntriesUseCase::new();
        mock.expect_get_collection_entries()
            .times(1)
            .returning(|_, _| Box::pin(async { Ok(card_entries()) }));
        let app = create_router(AppState {
            get_collection_entries_use_case: Arc::new(mock),
            ..AppState::for_testing()
        });

        let response = authed(app, Method::GET, "/collection/cards/FDN/1/FR/entries").await;

        assert_eq!(response.status(), StatusCode::OK);
        let body = json_of(response).await;
        assert_eq!(body["entries"][0]["language_code"], "FR");
        assert_eq!(body["entries"][1]["language_code"], "EN");
    }

    fn impression_app(mock: MockGetImpressionCollectionEntriesUseCase) -> axum::Router {
        create_router(AppState {
            get_impression_collection_entries_use_case: Arc::new(mock),
            ..AppState::for_testing()
        })
    }

    #[tokio::test]
    async fn get_by_impression_returns_the_entries_of_every_language() {
        let mut mock = MockGetImpressionCollectionEntriesUseCase::new();
        mock.expect_get_impression_collection_entries()
            .times(1)
            .withf(|user_id, impression| {
                user_id.as_str() == "test-user-id"
                    && impression.collector_number == "1"
                    && impression.set_code.to_string() == "FDN"
            })
            .returning(|_, _| Box::pin(async { Ok(card_entries()) }));

        let response = authed(
            impression_app(mock),
            Method::GET,
            "/collection/cards/FDN/1/entries",
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        let body = json_of(response).await;
        assert_eq!(body["reserved_quantity"], json!({ "normal": 1, "foil": 0 }));
        assert_eq!(body["entries"][0]["language_code"], "FR");
        assert_eq!(body["entries"][1]["language_code"], "EN");
    }

    #[tokio::test]
    async fn get_by_impression_refuses_an_invalid_collector_number() {
        let response = authed(
            create_router(AppState::for_testing()),
            Method::GET,
            "/collection/cards/FDN/12345678901/entries",
        )
        .await;

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn get_by_impression_refuses_an_invalid_set_code() {
        let response = authed(
            create_router(AppState::for_testing()),
            Method::GET,
            "/collection/cards/X/1/entries",
        )
        .await;

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn get_by_impression_requires_a_token() {
        let request = axum::http::Request::builder()
            .method(Method::GET)
            .uri("/collection/cards/FDN/1/entries")
            .body(axum::body::Body::empty())
            .unwrap();

        let response =
            crate::infrastructure::testing::send(create_router(AppState::for_testing()), request)
                .await;

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn get_refuses_an_unknown_language() {
        let response = authed(
            create_router(AppState::for_testing()),
            Method::GET,
            "/collection/cards/FDN/1/XX/entries",
        )
        .await;

        assert_error(response, StatusCode::BAD_REQUEST, "invalid_language_code").await;
    }

    fn add_app(mock: MockAddCollectionEntryUseCase) -> axum::Router {
        create_router(AppState {
            add_collection_entry_use_case: Arc::new(mock),
            ..AppState::for_testing()
        })
    }

    #[tokio::test]
    async fn post_returns_created_and_the_entries_after_the_addition() {
        let mut mock = MockAddCollectionEntryUseCase::new();
        mock.expect_add_collection_entry()
            .times(1)
            .withf(
                |_, card_id, foil, quantity, binder_id, purchase_price, sealed_product_id| {
                    card_id.impression.set_code.to_string() == "MKM"
                        && card_id.impression.collector_number == "H13"
                        && card_id.language_code.to_string() == "JA"
                        && *foil
                        && *quantity == 4
                        && binder_id.map(|id| id.0) == Some(Uuid::nil())
                        && purchase_price.is_none()
                        && sealed_product_id.is_none()
                },
            )
            .returning(|_, _, _, _, _, _, _| Box::pin(async { Ok(card_entries()) }));

        let response = authed_json(
            add_app(mock),
            Method::POST,
            "/collection/entries",
            json!({
                "set_code": "mkm",
                "collector_number": "H13",
                "language_code": "JA",
                "foil": true,
                "quantity": 4,
                "binder_id": Uuid::nil().to_string(),
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::CREATED);
        let body = json_of(response).await;
        assert_eq!(body["entries"].as_array().unwrap().len(), 2);
        assert_eq!(body["reserved_quantity"], json!({ "normal": 1, "foil": 0 }));
    }

    #[tokio::test]
    async fn post_without_binder_adds_to_no_binder() {
        let mut mock = MockAddCollectionEntryUseCase::new();
        mock.expect_add_collection_entry()
            .times(1)
            .withf(|_, _, _, _, binder_id, _, _| binder_id.is_none())
            .returning(|_, _, _, _, _, _, _| Box::pin(async { Ok(card_entries()) }));

        let response = authed_json(
            add_app(mock),
            Method::POST,
            "/collection/entries",
            json!({
                "set_code": "MKM",
                "collector_number": "12",
                "language_code": "FR",
                "foil": false,
                "quantity": 1,
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::CREATED);
    }

    const SEALED_PRODUCT_ID: &str = "7b6c1f0e-3c6d-4d1a-9a7a-1f4f3c7d2e10";

    fn sealed_product_body(sealed_product_id: &str) -> serde_json::Value {
        json!({
            "set_code": "mkm",
            "collector_number": "H13",
            "language_code": "JA",
            "foil": true,
            "quantity": 4,
            "binder_id": Uuid::nil().to_string(),
            "sealed_product_id": sealed_product_id,
        })
    }

    #[tokio::test]
    async fn post_with_a_sealed_product_hands_it_to_the_use_case() {
        let mut mock = MockAddCollectionEntryUseCase::new();
        mock.expect_add_collection_entry()
            .times(1)
            .withf(
                |user_id, card_id, foil, quantity, binder_id, purchase_price, sealed_product_id| {
                    user_id.as_str() == "test-user-id"
                        && card_id.impression.set_code.to_string() == "MKM"
                        && *foil
                        && *quantity == 4
                        && binder_id.map(|id| id.0) == Some(Uuid::nil())
                        && purchase_price.is_none()
                        && sealed_product_id.map(|id| id.0.to_string()).as_deref()
                            == Some(SEALED_PRODUCT_ID)
                },
            )
            .returning(|_, _, _, _, _, _, _| Box::pin(async { Ok(card_entries()) }));

        let response = authed_json(
            add_app(mock),
            Method::POST,
            "/collection/entries",
            sealed_product_body(SEALED_PRODUCT_ID),
        )
        .await;

        assert_eq!(response.status(), StatusCode::CREATED);
        let body = json_of(response).await;
        assert_eq!(body["entries"].as_array().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn post_with_a_sealed_product_that_is_not_the_players_is_not_found() {
        let mut mock = MockAddCollectionEntryUseCase::new();
        mock.expect_add_collection_entry()
            .returning(|_, _, _, _, _, _, _| {
                Box::pin(async { Err(FunctionalError::PurchaseNotFound.into()) })
            });

        let response = authed_json(
            add_app(mock),
            Method::POST,
            "/collection/entries",
            sealed_product_body(SEALED_PRODUCT_ID),
        )
        .await;

        assert_error(response, StatusCode::NOT_FOUND, "purchase_not_found").await;
    }

    #[tokio::test]
    async fn post_treats_a_sealed_product_identifier_that_is_not_a_uuid_as_unknown() {
        let response = authed_json(
            create_router(AppState::for_testing()),
            Method::POST,
            "/collection/entries",
            sealed_product_body("not-a-uuid"),
        )
        .await;

        assert_error(response, StatusCode::NOT_FOUND, "purchase_not_found").await;
    }

    #[tokio::test]
    async fn post_hands_the_purchase_price_per_copy_to_the_use_case() {
        let mut mock = MockAddCollectionEntryUseCase::new();
        mock.expect_add_collection_entry()
            .times(1)
            .withf(|_, _, _, quantity, _, purchase_price, _| {
                *quantity == 4 && purchase_price.map(|price| price.cents()) == Some(200)
            })
            .returning(|_, _, _, _, _, _, _| Box::pin(async { Ok(card_entries()) }));

        let response = authed_json(
            add_app(mock),
            Method::POST,
            "/collection/entries",
            json!({
                "set_code": "MKM",
                "collector_number": "12",
                "language_code": "FR",
                "foil": false,
                "quantity": 4,
                "purchase_price": 200,
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::CREATED);
    }

    #[tokio::test]
    async fn post_refuses_a_purchase_price_of_zero_or_less_with_its_code() {
        for price in [-1, 0] {
            // No use case is called: the default mocks have no expectation.
            let response = authed_json(
                create_router(AppState::for_testing()),
                Method::POST,
                "/collection/entries",
                json!({
                    "set_code": "MKM",
                    "collector_number": "12",
                    "language_code": "FR",
                    "foil": false,
                    "quantity": 1,
                    "purchase_price": price,
                }),
            )
            .await;

            assert_error(response, StatusCode::BAD_REQUEST, "invalid_purchase_price").await;
        }
    }

    #[tokio::test]
    async fn post_maps_each_refusal_to_its_status_and_code() {
        let cases = [
            (
                FunctionalError::CardNotInCatalog,
                StatusCode::NOT_FOUND,
                "card_not_in_catalog",
            ),
            (
                FunctionalError::BinderNotFound,
                StatusCode::NOT_FOUND,
                "binder_not_found",
            ),
            (
                FunctionalError::InvalidQuantity,
                StatusCode::BAD_REQUEST,
                "invalid_quantity",
            ),
            (
                FunctionalError::InvalidRequest("exclusive".to_string()),
                StatusCode::BAD_REQUEST,
                "invalid_request",
            ),
        ];
        for (error, status, code) in cases {
            let mut mock = MockAddCollectionEntryUseCase::new();
            mock.expect_add_collection_entry()
                .returning(move |_, _, _, _, _, _, _| {
                    let error = error.clone();
                    Box::pin(async move { Err(error.into()) })
                });

            let response = authed_json(
                add_app(mock),
                Method::POST,
                "/collection/entries",
                json!({
                    "set_code": "MKM",
                    "collector_number": "12",
                    "language_code": "FR",
                    "foil": false,
                    "quantity": 1,
                }),
            )
            .await;

            assert_error(response, status, code).await;
        }
    }

    #[tokio::test]
    async fn post_treats_a_binder_identifier_that_is_not_a_uuid_as_unknown() {
        let response = authed_json(
            create_router(AppState::for_testing()),
            Method::POST,
            "/collection/entries",
            json!({
                "set_code": "MKM",
                "collector_number": "12",
                "language_code": "FR",
                "foil": false,
                "quantity": 1,
                "binder_id": "not-a-uuid",
            }),
        )
        .await;

        assert_error(response, StatusCode::NOT_FOUND, "binder_not_found").await;
    }

    #[tokio::test]
    async fn post_refuses_an_unknown_language_and_an_invalid_set_code() {
        for (set_code, language_code, code) in [
            ("MKM", "XX", "invalid_language_code"),
            ("M", "FR", "invalid_set_code"),
        ] {
            let response = authed_json(
                create_router(AppState::for_testing()),
                Method::POST,
                "/collection/entries",
                json!({
                    "set_code": set_code,
                    "collector_number": "12",
                    "language_code": language_code,
                    "foil": false,
                    "quantity": 1,
                }),
            )
            .await;

            assert_error(response, StatusCode::BAD_REQUEST, code).await;
        }
    }

    #[tokio::test]
    async fn patch_returns_the_entries_after_the_edit() {
        let mut mock = MockUpdateCollectionEntryUseCase::new();
        mock.expect_update_collection_entry()
            .times(1)
            .withf(|_, id, quantity, foil, purchase_price| {
                id.0.to_string() == ENTRY_ID
                    && *quantity == Some(3)
                    && *foil == Some(true)
                    && purchase_price.map(|price| price.cents()) == Some(250)
            })
            .returning(|_, _, _, _, _| Box::pin(async { Ok(card_entries()) }));
        let app = create_router(AppState {
            update_collection_entry_use_case: Arc::new(mock),
            ..AppState::for_testing()
        });

        let response = authed_json(
            app,
            Method::PATCH,
            &format!("/collection/entries/{ENTRY_ID}"),
            json!({ "quantity": 3, "foil": true, "purchase_price": 250 }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            json_of(response).await["entries"].as_array().unwrap().len(),
            2
        );
    }

    #[tokio::test]
    async fn patch_refuses_a_purchase_price_of_zero_or_less_with_its_code() {
        for price in [-1, 0] {
            let response = authed_json(
                create_router(AppState::for_testing()),
                Method::PATCH,
                &format!("/collection/entries/{ENTRY_ID}"),
                json!({ "purchase_price": price }),
            )
            .await;

            assert_error(response, StatusCode::BAD_REQUEST, "invalid_purchase_price").await;
        }
    }

    #[tokio::test]
    async fn patch_maps_each_refusal_to_its_status_and_code() {
        let cases = [
            (
                FunctionalError::InvalidQuantity,
                StatusCode::BAD_REQUEST,
                "invalid_quantity",
            ),
            (
                FunctionalError::CollectionEntryNotFound,
                StatusCode::NOT_FOUND,
                "collection_entry_not_found",
            ),
            (
                FunctionalError::ReservedQuantityExceeded,
                StatusCode::CONFLICT,
                "reserved_quantity_exceeded",
            ),
        ];
        for (error, status, code) in cases {
            let mut mock = MockUpdateCollectionEntryUseCase::new();
            mock.expect_update_collection_entry()
                .returning(move |_, _, _, _, _| {
                    let error = error.clone();
                    Box::pin(async move { Err(error.into()) })
                });
            let app = create_router(AppState {
                update_collection_entry_use_case: Arc::new(mock),
                ..AppState::for_testing()
            });

            let response = authed_json(
                app,
                Method::PATCH,
                &format!("/collection/entries/{ENTRY_ID}"),
                json!({ "quantity": 1 }),
            )
            .await;

            assert_error(response, status, code).await;
        }
    }

    #[tokio::test]
    async fn patch_treats_an_identifier_that_is_not_a_uuid_as_unknown() {
        let response = authed_json(
            create_router(AppState::for_testing()),
            Method::PATCH,
            "/collection/entries/not-a-uuid",
            json!({ "quantity": 1 }),
        )
        .await;

        assert_error(
            response,
            StatusCode::NOT_FOUND,
            "collection_entry_not_found",
        )
        .await;
    }

    const BINDER_ID: &str = "0b1c2d3e-4f50-4a61-8b72-93a4b5c6d7e8";

    fn move_app(mock: MockMoveCollectionEntryUseCase) -> axum::Router {
        create_router(AppState {
            move_collection_entry_use_case: Arc::new(mock),
            ..AppState::for_testing()
        })
    }

    #[tokio::test]
    async fn move_returns_the_entries_after_the_move() {
        let mut mock = MockMoveCollectionEntryUseCase::new();
        mock.expect_move_collection_entry()
            .times(1)
            .withf(|_, id, binder, quantity| {
                id.0.to_string() == ENTRY_ID
                    && binder.map(|b| b.0.to_string()).as_deref() == Some(BINDER_ID)
                    && *quantity == Some(2)
            })
            .returning(|_, _, _, _| Box::pin(async { Ok(card_entries()) }));

        let response = authed_json(
            move_app(mock),
            Method::POST,
            &format!("/collection/entries/{ENTRY_ID}/move"),
            json!({ "binder_id": BINDER_ID, "quantity": 2 }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            json_of(response).await["entries"].as_array().unwrap().len(),
            2
        );
    }

    #[tokio::test]
    async fn move_without_binder_nor_quantity_moves_everything_out_of_any_binder() {
        let mut mock = MockMoveCollectionEntryUseCase::new();
        mock.expect_move_collection_entry()
            .times(1)
            .withf(|_, _, binder, quantity| binder.is_none() && quantity.is_none())
            .returning(|_, _, _, _| Box::pin(async { Ok(card_entries()) }));

        let response = authed_json(
            move_app(mock),
            Method::POST,
            &format!("/collection/entries/{ENTRY_ID}/move"),
            json!({}),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn move_maps_each_refusal_to_its_status_and_code() {
        let cases = [
            (
                FunctionalError::InvalidQuantity,
                StatusCode::BAD_REQUEST,
                "invalid_quantity",
            ),
            (
                FunctionalError::CollectionEntryNotFound,
                StatusCode::NOT_FOUND,
                "collection_entry_not_found",
            ),
            (
                FunctionalError::BinderNotFound,
                StatusCode::NOT_FOUND,
                "binder_not_found",
            ),
        ];
        for (error, status, code) in cases {
            let mut mock = MockMoveCollectionEntryUseCase::new();
            mock.expect_move_collection_entry()
                .returning(move |_, _, _, _| {
                    let error = error.clone();
                    Box::pin(async move { Err(error.into()) })
                });

            let response = authed_json(
                move_app(mock),
                Method::POST,
                &format!("/collection/entries/{ENTRY_ID}/move"),
                json!({ "binder_id": BINDER_ID }),
            )
            .await;

            assert_error(response, status, code).await;
        }
    }

    #[tokio::test]
    async fn move_treats_identifiers_that_are_not_uuids_as_unknown() {
        let response = authed_json(
            create_router(AppState::for_testing()),
            Method::POST,
            "/collection/entries/not-a-uuid/move",
            json!({}),
        )
        .await;
        assert_error(
            response,
            StatusCode::NOT_FOUND,
            "collection_entry_not_found",
        )
        .await;

        let response = authed_json(
            create_router(AppState::for_testing()),
            Method::POST,
            &format!("/collection/entries/{ENTRY_ID}/move"),
            json!({ "binder_id": "not-a-uuid" }),
        )
        .await;
        assert_error(response, StatusCode::NOT_FOUND, "binder_not_found").await;
    }

    fn clear_purchase_price_app(mock: MockClearPurchasePriceUseCase) -> axum::Router {
        create_router(AppState {
            clear_purchase_price_use_case: Arc::new(mock),
            ..AppState::for_testing()
        })
    }

    #[tokio::test]
    async fn clear_purchase_price_returns_the_entries_of_the_card() {
        let mut mock = MockClearPurchasePriceUseCase::new();
        mock.expect_clear_purchase_price()
            .times(1)
            .withf(|_, id| id.0.to_string() == ENTRY_ID)
            .returning(|_, _| Box::pin(async { Ok(card_entries()) }));

        let response = authed(
            clear_purchase_price_app(mock),
            Method::DELETE,
            &format!("/collection/entries/{ENTRY_ID}/purchase-price"),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            json_of(response).await["entries"].as_array().unwrap().len(),
            2
        );
    }

    #[tokio::test]
    async fn clear_purchase_price_maps_an_unknown_entry_to_not_found() {
        let mut mock = MockClearPurchasePriceUseCase::new();
        mock.expect_clear_purchase_price().returning(|_, _| {
            Box::pin(async { Err(FunctionalError::CollectionEntryNotFound.into()) })
        });

        let response = authed(
            clear_purchase_price_app(mock),
            Method::DELETE,
            &format!("/collection/entries/{ENTRY_ID}/purchase-price"),
        )
        .await;

        assert_error(
            response,
            StatusCode::NOT_FOUND,
            "collection_entry_not_found",
        )
        .await;
    }

    #[tokio::test]
    async fn clear_purchase_price_treats_an_identifier_that_is_not_a_uuid_as_unknown() {
        let response = authed(
            create_router(AppState::for_testing()),
            Method::DELETE,
            "/collection/entries/not-a-uuid/purchase-price",
        )
        .await;

        assert_error(
            response,
            StatusCode::NOT_FOUND,
            "collection_entry_not_found",
        )
        .await;
    }

    #[tokio::test]
    async fn remove_returns_no_content() {
        let mut mock = MockRemoveCollectionEntryUseCase::new();
        mock.expect_remove_collection_entry()
            .times(1)
            .withf(|_, id| id.0.to_string() == ENTRY_ID)
            .returning(|_, _| Box::pin(async { Ok(()) }));
        let app = create_router(AppState {
            remove_collection_entry_use_case: Arc::new(mock),
            ..AppState::for_testing()
        });

        let response = authed(
            app,
            Method::DELETE,
            &format!("/collection/entries/{ENTRY_ID}"),
        )
        .await;

        assert_eq!(response.status(), StatusCode::NO_CONTENT);
    }

    #[tokio::test]
    async fn remove_maps_the_reservation_refusal_to_conflict() {
        let mut mock = MockRemoveCollectionEntryUseCase::new();
        mock.expect_remove_collection_entry().returning(|_, _| {
            Box::pin(async { Err(FunctionalError::ReservedQuantityExceeded.into()) })
        });
        let app = create_router(AppState {
            remove_collection_entry_use_case: Arc::new(mock),
            ..AppState::for_testing()
        });

        let response = authed(
            app,
            Method::DELETE,
            &format!("/collection/entries/{ENTRY_ID}"),
        )
        .await;

        assert_error(response, StatusCode::CONFLICT, "reserved_quantity_exceeded").await;
    }
}

mod scan_batches {
    use super::*;
    use crate::application::use_case::MockValidateScanBatchUseCase;
    use crate::domain::card::CardId;
    use crate::domain::scan_batch::ScanBatchOutcome;
    use crate::infrastructure::testing::authed_json;

    const BATCH_ID: &str = "0b6f5f0e-3c6d-4d1a-9a7a-1f4f3c7d2e10";
    const BINDER_ID: &str = "7b6c1f0e-3c6d-4d1a-9a7a-1f4f3c7d2e11";
    const SEALED_PRODUCT_ID: &str = "7b6c1f0e-3c6d-4d1a-9a7a-1f4f3c7d2e12";

    fn app(mock: MockValidateScanBatchUseCase) -> axum::Router {
        create_router(AppState {
            validate_scan_batch_use_case: Arc::new(mock),
            ..AppState::for_testing()
        })
    }

    fn body() -> serde_json::Value {
        json!({
            "batch_id": BATCH_ID,
            "binder_id": BINDER_ID,
            "sealed_product_id": SEALED_PRODUCT_ID,
            "lines": [
                { "set_code": "mkm", "collector_number": "12", "language_code": "FR",
                  "foil": false, "quantity": 2 },
                { "set_code": "MKM", "collector_number": "13", "language_code": "EN",
                  "foil": true, "quantity": 1 },
            ],
        })
    }

    fn answering(already_validated: bool) -> MockValidateScanBatchUseCase {
        let mut mock = MockValidateScanBatchUseCase::new();
        mock.expect_validate_scan_batch()
            .times(1)
            .withf(|_, batch_id, binder_id, sealed_product_id, lines| {
                batch_id.0.to_string() == BATCH_ID
                    && binder_id.map(|id| id.0.to_string()).as_deref() == Some(BINDER_ID)
                    && sealed_product_id.map(|id| id.0.to_string()).as_deref()
                        == Some(SEALED_PRODUCT_ID)
                    && lines.len() == 2
                    && lines[0].card_id == CardId::new("MKM", "12", LanguageCode::FR)
                    && !lines[0].foil
                    && lines[0].quantity == 2
                    && lines[1].foil
            })
            .returning(move |_, _, _, _, _| {
                Box::pin(async move {
                    Ok(ScanBatchOutcome {
                        copies_added: 3,
                        already_validated,
                    })
                })
            });
        mock
    }

    async fn refused_with(error: FunctionalError) -> Response {
        let mut mock = MockValidateScanBatchUseCase::new();
        mock.expect_validate_scan_batch()
            .returning(move |_, _, _, _, _| {
                let error = error.clone();
                Box::pin(async move { Err(error.into()) })
            });
        authed_json(app(mock), Method::POST, "/collection/scan-batches", body()).await
    }

    use axum::response::Response;

    #[tokio::test]
    async fn a_first_send_is_created_with_the_number_of_copies_added() {
        let response = authed_json(
            app(answering(false)),
            Method::POST,
            "/collection/scan-batches",
            body(),
        )
        .await;

        assert_eq!(response.status(), StatusCode::CREATED);
        assert_eq!(json_of(response).await, json!({ "copies_added": 3 }));
    }

    #[tokio::test]
    async fn a_send_again_is_ok_with_the_same_answer() {
        let response = authed_json(
            app(answering(true)),
            Method::POST,
            "/collection/scan-batches",
            body(),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(json_of(response).await, json!({ "copies_added": 3 }));
    }

    #[tokio::test]
    async fn binder_and_sealed_product_are_optional() {
        let mut mock = MockValidateScanBatchUseCase::new();
        mock.expect_validate_scan_batch()
            .times(1)
            .withf(|_, _, binder_id, sealed_product_id, _| {
                binder_id.is_none() && sealed_product_id.is_none()
            })
            .returning(|_, _, _, _, _| {
                Box::pin(async {
                    Ok(ScanBatchOutcome {
                        copies_added: 1,
                        already_validated: false,
                    })
                })
            });

        let response = authed_json(
            app(mock),
            Method::POST,
            "/collection/scan-batches",
            json!({
                "batch_id": BATCH_ID,
                "lines": [{ "set_code": "MKM", "collector_number": "12",
                            "language_code": "FR", "foil": false, "quantity": 1 }],
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::CREATED);
    }

    #[tokio::test]
    async fn a_batch_identifier_that_is_not_a_uuid_is_an_invalid_request() {
        let response = authed_json(
            app(MockValidateScanBatchUseCase::new()),
            Method::POST,
            "/collection/scan-batches",
            json!({ "batch_id": "not-a-uuid", "lines": [] }),
        )
        .await;

        assert_error(response, StatusCode::BAD_REQUEST, "invalid_request").await;
    }

    #[tokio::test]
    async fn an_unknown_language_code_is_refused_before_the_use_case() {
        let mut payload = body();
        payload["lines"][0]["language_code"] = json!("XX");

        let response = authed_json(
            app(MockValidateScanBatchUseCase::new()),
            Method::POST,
            "/collection/scan-batches",
            payload,
        )
        .await;

        assert_error(response, StatusCode::BAD_REQUEST, "invalid_language_code").await;
    }

    #[tokio::test]
    async fn the_refusals_of_the_use_case_keep_their_status_and_stable_code() {
        let cases = [
            (
                FunctionalError::InvalidRequest("empty".to_string()),
                StatusCode::BAD_REQUEST,
                "invalid_request",
            ),
            (
                FunctionalError::InvalidQuantity,
                StatusCode::BAD_REQUEST,
                "invalid_quantity",
            ),
            (
                FunctionalError::BinderNotFound,
                StatusCode::NOT_FOUND,
                "binder_not_found",
            ),
            (
                FunctionalError::PurchaseNotFound,
                StatusCode::NOT_FOUND,
                "purchase_not_found",
            ),
        ];

        for (error, status, code) in cases {
            assert_error(refused_with(error).await, status, code).await;
        }
    }

    #[tokio::test]
    async fn cards_the_catalog_does_not_have_are_named_in_the_response() {
        let response = refused_with(FunctionalError::CardsNotInCatalog(vec![
            CardId::new("MKM", "998", LanguageCode::FR),
            CardId::new("TMKM", "7", LanguageCode::EN),
        ]))
        .await;

        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        let body = json_of(response).await;
        assert_eq!(body["code"], "card_not_in_catalog");
        assert_eq!(
            body["lines"],
            json!([
                { "set_code": "MKM", "collector_number": "998", "language_code": "FR" },
                { "set_code": "TMKM", "collector_number": "7", "language_code": "EN" },
            ])
        );
    }
}

mod binders_filter {
    use super::*;
    use crate::domain::binder::BinderId;
    use crate::domain::collection::BinderFilter;
    use uuid::Uuid;

    const ID_A: &str = "11111111-1111-1111-1111-111111111111";
    const ID_B: &str = "22222222-2222-2222-2222-222222222222";

    fn id(raw: &str) -> BinderId {
        BinderId(Uuid::parse_str(raw).unwrap())
    }

    #[tokio::test]
    async fn binder_identifiers_are_passed_to_the_use_case() {
        let (a, b) = (id(ID_A), id(ID_B));
        let mock = expecting_collection(move |q| {
            q.binder
                == BinderFilter {
                    binders: vec![a, b],
                    without_binder: false,
                }
        });

        let response = authed(
            collection_app(mock),
            Method::GET,
            &format!("/collection?binders={ID_A},{ID_B}"),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn none_alone_selects_the_copies_without_binder() {
        let mock = expecting_collection(|q| {
            q.binder
                == BinderFilter {
                    binders: vec![],
                    without_binder: true,
                }
        });

        let response = authed(
            collection_app(mock),
            Method::GET,
            "/collection?binders=none",
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn none_combines_with_identifiers() {
        let a = id(ID_A);
        let mock = expecting_collection(move |q| {
            q.binder
                == BinderFilter {
                    binders: vec![a],
                    without_binder: true,
                }
        });

        let response = authed(
            collection_app(mock),
            Method::GET,
            &format!("/collection?binders={ID_A},none"),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn no_binders_param_means_no_binder_filter() {
        let mock = expecting_collection(|q| q.binder.is_empty());

        let response = authed(collection_app(mock), Method::GET, "/collection").await;

        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn a_value_that_is_neither_an_identifier_nor_none_is_a_bad_request() {
        let response = authed(
            create_router(AppState::for_testing()),
            Method::GET,
            "/collection?binders=staples",
        )
        .await;

        assert_error(response, StatusCode::BAD_REQUEST, "invalid_request").await;
    }
}

#[tokio::test]
async fn export_collection_answers_the_csv_of_the_caller() {
    let mut mock = MockExportCollectionUseCase::new();
    mock.expect_export_collection()
        .withf(|user| *user == User::for_testing())
        .times(1)
        .returning(|_| Box::pin(async { Ok(format!("{CSV_HEADER}\r\n")) }));

    let response = authed(export_app(mock), Method::GET, "/collection/export").await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        "text/csv; charset=utf-8"
    );
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    assert_eq!(body, format!("{CSV_HEADER}\r\n").as_bytes());
}

#[tokio::test]
async fn export_collection_returns_conflict_while_an_import_is_running() {
    let mut mock = MockExportCollectionUseCase::new();
    mock.expect_export_collection().times(1).returning(|_| {
        Box::pin(async { Err(AppError::Functional(FunctionalError::ImportAlreadyRunning)) })
    });

    let response = authed(export_app(mock), Method::GET, "/collection/export").await;

    assert_error(response, StatusCode::CONFLICT, "import_already_running").await;
}
