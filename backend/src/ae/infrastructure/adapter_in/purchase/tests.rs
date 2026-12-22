use crate::application::error::{AppError, InfraError};
use crate::application::use_case::{
    MockCreateSealedProductUseCase, MockDeletePurchaseUseCase, MockGetPurchaseUseCase,
    MockListPurchasesUseCase, MockUpdatePurchaseUseCase,
};
use crate::domain::card::{CardId, ImpressionId};
use crate::domain::card_image::{CardImage, CardImageSource};
use crate::domain::error::FunctionalError;
use crate::domain::language_code::LanguageCode;
use crate::domain::pagination::{Paginated, Pagination};
use crate::domain::purchase::{
    Purchase, PurchaseAmount, PurchaseContentLine, PurchaseDetail, PurchaseId,
    PurchaseImpressionFilter, PurchaseKind, PurchaseKindFilter, PurchaseListItem, PurchaseSummary,
    PurchasedCard, SealedProductSource, SealedProductType,
};
use crate::domain::rarity_code::RarityCode;
use crate::domain::set_name::{SetCode, SetName};
use crate::infrastructure::testing::{
    assert_error, assert_routes_refuse_anonymous, authed, authed_json, json_of,
};
use crate::infrastructure::{AppState, create_router};
use axum::http::{Method, StatusCode};
use chrono::NaiveDate;
use serde_json::json;
use std::sync::Arc;
use uuid::Uuid;

const ID: &str = "7b6c1f0e-3c6d-4d1a-9a7a-1f4f3c7d2e10";

fn day() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 13).unwrap()
}

fn purchase(name: Option<&str>) -> Purchase {
    Purchase {
        id: PurchaseId(Uuid::parse_str(ID).unwrap()),
        kind: PurchaseKind::SealedProduct {
            product_type: SealedProductType::PreconstructedDeck,
            name: name.map(str::to_string),
            set: SetName {
                code: SetCode::new("FDN"),
                name: "Foundations".to_string(),
            },
            product_reference_id: None,
            has_product_image: false,
        },
        amount: PurchaseAmount::try_new(4999).unwrap(),
        purchased_on: day(),
    }
}

fn purchase_json(name: serde_json::Value) -> serde_json::Value {
    json!({
        "id": ID,
        "kind": "sealed_product",
        "amount_cents": 4999,
        "purchased_on": "2026-11-13",
        "product_type": "PRECONSTRUCTED_DECK",
        "name": name,
        "set": { "code": "FDN", "name": "Foundations" },
        "product_reference_id": null,
        "image_url": null,
        "card": null,
        "foil": null,
        "quantity": null,
        "cards_count": null,
        "profitability_cents": null,
        "profitability_percent": null,
        "profitability_basis": null,
    })
}

fn single_card_purchase() -> Purchase {
    Purchase {
        id: PurchaseId(Uuid::parse_str(ID).unwrap()),
        kind: PurchaseKind::SingleCard {
            card: PurchasedCard {
                id: CardId::new("FDN", "87", LanguageCode::FR),
                name: "Gobelin".to_string(),
                set: SetName {
                    code: SetCode::new("FDN"),
                    name: "Foundations".to_string(),
                },
                image: Some(CardImage {
                    source: CardImageSource::GathererLocalized,
                    has_back: false,
                }),
            },
            foil: true,
            quantity: 4,
        },
        amount: PurchaseAmount::try_new(800).unwrap(),
        purchased_on: day(),
    }
}

fn single_card_purchase_json() -> serde_json::Value {
    json!({
        "id": ID,
        "kind": "single_card",
        "amount_cents": 800,
        "purchased_on": "2026-11-13",
        "product_type": null,
        "name": null,
        "set": null,
        "product_reference_id": null,
        "image_url": null,
        "card": {
            "set": { "code": "FDN", "name": "Foundations" },
            "collector_number": "87",
            "language_code": "FR",
            "name": "Gobelin",
            "image_url": "/card-images/FDN_87_FR.webp?v=gatherer",
            "image_back_url": null,
        },
        "foil": true,
        "quantity": 4,
        "cards_count": null,
        "profitability_cents": null,
        "profitability_percent": null,
        "profitability_basis": null,
    })
}

#[tokio::test]
async fn get_purchase_returns_a_single_card_with_its_card_finish_and_quantity() {
    let mut mock_uc = MockGetPurchaseUseCase::new();
    mock_uc.expect_get_purchase().times(1).returning(|_, _| {
        Box::pin(async {
            Ok(PurchaseDetail {
                purchase: single_card_purchase(),
                content: vec![],
                sealed_value_cents: None,
            })
        })
    });
    let app = create_router(AppState {
        get_purchase_use_case: Arc::new(mock_uc),
        ..AppState::for_testing()
    });

    let response = authed(app, Method::GET, &format!("/purchases/{ID}")).await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        json_of(response).await["purchase"],
        single_card_purchase_json()
    );
}

#[tokio::test]
async fn list_purchases_renders_a_single_card_with_its_card() {
    let mut mock_uc = MockListPurchasesUseCase::new();
    mock_uc
        .expect_list_purchases()
        .times(1)
        .returning(|_, _, _, page| {
            Box::pin(async move {
                Ok(Paginated {
                    items: vec![PurchaseListItem {
                        purchase: single_card_purchase(),
                        summary: None,
                    }],
                    total: 1,
                    pagination: Pagination::try_new(page.page, page.page_size, 1_000).unwrap(),
                })
            })
        });
    let app = create_router(AppState {
        list_purchases_use_case: Arc::new(mock_uc),
        ..AppState::for_testing()
    });

    let response = authed(app, Method::GET, "/purchases").await;

    assert_eq!(
        json_of(response).await["items"],
        json!([single_card_purchase_json()])
    );
}

fn db_error() -> AppError {
    AppError::Infra(InfraError::RepositoryError("DB error".to_string()))
}

#[tokio::test]
async fn list_purchases_returns_the_page() {
    let mut mock_uc = MockListPurchasesUseCase::new();
    mock_uc
        .expect_list_purchases()
        .withf(|_, kind, _, page| kind.is_none() && page.page == 1 && page.page_size == 5)
        .times(1)
        .returning(|_, _, _, page| {
            Box::pin(async move {
                Ok(Paginated {
                    items: vec![PurchaseListItem {
                        purchase: purchase(Some("Deck Bleu")),
                        summary: None,
                    }],
                    total: 6,
                    pagination: Pagination::try_new(page.page, page.page_size, 1_000).unwrap(),
                })
            })
        });
    let app = create_router(AppState {
        list_purchases_use_case: Arc::new(mock_uc),
        ..AppState::for_testing()
    });

    let response = authed(app, Method::GET, "/purchases?page=1&page_size=5").await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        json_of(response).await,
        json!({
            "items": [purchase_json(json!("Deck Bleu"))],
            "total": 6,
            "page": 1,
            "page_size": 5,
        })
    );
}

#[tokio::test]
async fn list_purchases_renders_the_summary_of_a_sealed_product() {
    let mut mock_uc = MockListPurchasesUseCase::new();
    mock_uc
        .expect_list_purchases()
        .times(1)
        .returning(|_, _, _, page| {
            Box::pin(async move {
                Ok(Paginated {
                    items: vec![
                        // 4 999 paid, 6 000 in the content: opened, read on the content.
                        PurchaseListItem {
                            purchase: purchase(None),
                            summary: Some(PurchaseSummary {
                                cards_count: 36,
                                content_value_cents: Some(6_000),
                                sealed_value_cents: Some(9_000),
                            }),
                        },
                        // Closed, read on the Sealed value.
                        PurchaseListItem {
                            purchase: purchase(None),
                            summary: Some(PurchaseSummary {
                                cards_count: 0,
                                content_value_cents: None,
                                sealed_value_cents: Some(4_000),
                            }),
                        },
                        // Closed without Sealed value.
                        PurchaseListItem {
                            purchase: purchase(None),
                            summary: Some(PurchaseSummary {
                                cards_count: 0,
                                content_value_cents: None,
                                sealed_value_cents: None,
                            }),
                        },
                    ],
                    total: 3,
                    pagination: Pagination::try_new(page.page, page.page_size, 1_000).unwrap(),
                })
            })
        });
    let app = create_router(AppState {
        list_purchases_use_case: Arc::new(mock_uc),
        ..AppState::for_testing()
    });

    let response = authed(app, Method::GET, "/purchases?kind=sealed_product").await;

    let body = json_of(response).await;
    let summary = |index: usize| {
        let item = &body["items"][index];
        (
            item["cards_count"].clone(),
            item["profitability_cents"].clone(),
            item["profitability_basis"].clone(),
        )
    };
    assert_eq!(summary(0), (json!(36), json!(1_001), json!("content")));
    assert_eq!(summary(1), (json!(0), json!(-999), json!("sealed")));
    assert_eq!(summary(2), (json!(0), json!(null), json!(null)));
    assert_eq!(body["items"][2]["profitability_percent"], json!(null));
}

#[tokio::test]
async fn list_purchases_passes_the_kind_filter() {
    let mut mock_uc = MockListPurchasesUseCase::new();
    mock_uc
        .expect_list_purchases()
        .withf(|_, kind, _, _| *kind == Some(PurchaseKindFilter::SealedProduct))
        .times(1)
        .returning(|_, _, _, page| {
            Box::pin(async move {
                Ok(Paginated {
                    items: vec![],
                    total: 0,
                    pagination: Pagination::try_new(page.page, page.page_size, 1_000).unwrap(),
                })
            })
        });
    let app = create_router(AppState {
        list_purchases_use_case: Arc::new(mock_uc),
        ..AppState::for_testing()
    });

    let response = authed(app, Method::GET, "/purchases?kind=sealed_product").await;

    assert_eq!(response.status(), StatusCode::OK);
}

/// A router whose list use case expects exactly one call, with `kind` and `impression`.
fn router_expecting_the_impression_filter(
    kind: Option<PurchaseKindFilter>,
    impression: PurchaseImpressionFilter,
) -> axum::Router {
    let mut mock_uc = MockListPurchasesUseCase::new();
    mock_uc
        .expect_list_purchases()
        .withf(move |_, k, i, _| *k == kind && *i == Some(impression.clone()))
        .times(1)
        .returning(|_, _, _, page| {
            Box::pin(async move {
                Ok(Paginated {
                    items: vec![],
                    total: 0,
                    pagination: Pagination::try_new(page.page, page.page_size, 1_000).unwrap(),
                })
            })
        });
    create_router(AppState {
        list_purchases_use_case: Arc::new(mock_uc),
        ..AppState::for_testing()
    })
}

#[tokio::test]
async fn list_purchases_passes_the_impression_filter_with_the_kind() {
    let app = router_expecting_the_impression_filter(
        Some(PurchaseKindFilter::SealedProduct),
        PurchaseImpressionFilter {
            impression: ImpressionId::new("FDN", "87"),
            language_code: Some(LanguageCode::FR),
        },
    );

    let response = authed(
        app,
        Method::GET,
        "/purchases?kind=sealed_product&set_code=FDN&collector_number=87&language_code=FR",
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn list_purchases_passes_the_impression_filter_without_a_language() {
    let app = router_expecting_the_impression_filter(
        Some(PurchaseKindFilter::SealedProduct),
        PurchaseImpressionFilter {
            impression: ImpressionId::new("FDN", "87"),
            language_code: None,
        },
    );

    let response = authed(
        app,
        Method::GET,
        "/purchases?kind=sealed_product&set_code=FDN&collector_number=87",
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn list_purchases_refuses_an_impression_filter_given_in_part() {
    for query in [
        "set_code=FDN",
        "collector_number=87",
        "language_code=FR",
        "language_code=FR&set_code=FDN",
        "language_code=FR&collector_number=87",
    ] {
        let mut mock_uc = MockListPurchasesUseCase::new();
        mock_uc.expect_list_purchases().never();
        let app = create_router(AppState {
            list_purchases_use_case: Arc::new(mock_uc),
            ..AppState::for_testing()
        });

        let response = authed(app, Method::GET, &format!("/purchases?{query}")).await;

        assert_error(response, StatusCode::BAD_REQUEST, "invalid_request").await;
    }
}

#[tokio::test]
async fn list_purchases_refuses_an_unknown_language_in_the_impression_filter() {
    let mut mock_uc = MockListPurchasesUseCase::new();
    mock_uc.expect_list_purchases().never();
    let app = create_router(AppState {
        list_purchases_use_case: Arc::new(mock_uc),
        ..AppState::for_testing()
    });

    let response = authed(
        app,
        Method::GET,
        "/purchases?set_code=FDN&collector_number=87&language_code=XX",
    )
    .await;

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn list_purchases_refuses_an_unknown_kind() {
    let mut mock_uc = MockListPurchasesUseCase::new();
    mock_uc.expect_list_purchases().never();
    let app = create_router(AppState {
        list_purchases_use_case: Arc::new(mock_uc),
        ..AppState::for_testing()
    });

    let response = authed(app, Method::GET, "/purchases?kind=booster").await;

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn list_purchases_propagates_a_pagination_refusal() {
    let mut mock_uc = MockListPurchasesUseCase::new();
    mock_uc
        .expect_list_purchases()
        .times(1)
        .returning(|_, _, _, _| {
            Box::pin(async {
                Err(FunctionalError::InvalidPageSize {
                    requested: 0,
                    max: 100,
                }
                .into())
            })
        });
    let app = create_router(AppState {
        list_purchases_use_case: Arc::new(mock_uc),
        ..AppState::for_testing()
    });

    let response = authed(app, Method::GET, "/purchases?page_size=0").await;

    assert_error(response, StatusCode::BAD_REQUEST, "invalid_page_size").await;
}

#[tokio::test]
async fn get_purchase_returns_the_purchase_with_its_content_and_profitability() {
    let mut mock_uc = MockGetPurchaseUseCase::new();
    mock_uc
        .expect_get_purchase()
        .withf(|_, id| *id == PurchaseId(Uuid::parse_str(ID).unwrap()))
        .times(1)
        .returning(|_, _| {
            Box::pin(async {
                Ok(PurchaseDetail {
                    purchase: purchase(None),
                    content: vec![
                        PurchaseContentLine {
                            card_id: CardId::new("FDN", "1", LanguageCode::FR),
                            name: "Card".to_string(),
                            rarity_code: RarityCode::M,
                            image: Some(CardImage {
                                source: CardImageSource::GathererLocalized,
                                has_back: true,
                            }),
                            foil: true,
                            quantity: 2,
                            trend_cents: Some(1000),
                        },
                        PurchaseContentLine {
                            card_id: CardId::new("FDN", "2", LanguageCode::EN),
                            name: "No price".to_string(),
                            rarity_code: RarityCode::C,
                            image: None,
                            foil: false,
                            quantity: 1,
                            trend_cents: None,
                        },
                    ],
                    sealed_value_cents: Some(12_000),
                })
            })
        });
    let app = create_router(AppState {
        get_purchase_use_case: Arc::new(mock_uc),
        ..AppState::for_testing()
    });

    let response = authed(app, Method::GET, &format!("/purchases/{ID}")).await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        json_of(response).await,
        json!({
            "purchase": purchase_json(json!(null)),
            "content": [
                {
                    "set_code": "FDN",
                    "collector_number": "1",
                    "language_code": "FR",
                    "name": "Card",
                    "rarity_code": "M",
                    "image_url": "/card-images/FDN_1_FR.webp?v=gatherer",
                    "image_back_url": "/card-images/FDN_1_FR_back.webp?v=gatherer",
                    "foil": true,
                    "quantity": 2,
                    "trend_cents": 1000,
                },
                {
                    "set_code": "FDN",
                    "collector_number": "2",
                    "language_code": "EN",
                    "name": "No price",
                    "rarity_code": "C",
                    "image_url": null,
                    "image_back_url": null,
                    "foil": false,
                    "quantity": 1,
                    "trend_cents": null,
                },
            ],
            "content_value_cents": 2000,
            "lines_without_trend": 1,
            "sealed_value_cents": 12000,
            "profitability_cents": -2999,
            "profitability_percent": -2999.0 * 100.0 / 4999.0,
            "profitability_basis": "content",
        })
    );
}

#[tokio::test]
async fn get_purchase_of_a_closed_product_reads_its_profitability_on_the_sealed_value() {
    let mut mock_uc = MockGetPurchaseUseCase::new();
    mock_uc.expect_get_purchase().times(1).returning(|_, _| {
        Box::pin(async {
            Ok(PurchaseDetail {
                purchase: purchase(None),
                content: vec![],
                sealed_value_cents: Some(5_999),
            })
        })
    });
    let app = create_router(AppState {
        get_purchase_use_case: Arc::new(mock_uc),
        ..AppState::for_testing()
    });

    let body = json_of(authed(app, Method::GET, &format!("/purchases/{ID}")).await).await;

    assert_eq!(body["sealed_value_cents"], 5999);
    assert_eq!(body["profitability_cents"], 1000);
    assert_eq!(body["profitability_basis"], "sealed");
}

#[tokio::test]
async fn get_purchase_of_a_closed_product_without_sealed_value_has_no_profitability() {
    let mut mock_uc = MockGetPurchaseUseCase::new();
    mock_uc.expect_get_purchase().times(1).returning(|_, _| {
        Box::pin(async {
            Ok(PurchaseDetail {
                purchase: purchase(None),
                content: vec![],
                sealed_value_cents: None,
            })
        })
    });
    let app = create_router(AppState {
        get_purchase_use_case: Arc::new(mock_uc),
        ..AppState::for_testing()
    });

    let body = json_of(authed(app, Method::GET, &format!("/purchases/{ID}")).await).await;

    assert_eq!(body["sealed_value_cents"], json!(null));
    assert_eq!(body["profitability_cents"], json!(null));
    assert_eq!(body["profitability_percent"], json!(null));
    assert!(body.get("profitability_basis").is_none() || body["profitability_basis"].is_null());
}

#[tokio::test]
async fn get_purchase_of_an_offered_product_has_cents_but_no_percentage() {
    let mut mock_uc = MockGetPurchaseUseCase::new();
    mock_uc.expect_get_purchase().times(1).returning(|_, _| {
        Box::pin(async {
            let mut offered = purchase(None);
            offered.amount = PurchaseAmount::try_new(0).unwrap();
            Ok(PurchaseDetail {
                purchase: offered,
                content: vec![],
                sealed_value_cents: Some(2000),
            })
        })
    });
    let app = create_router(AppState {
        get_purchase_use_case: Arc::new(mock_uc),
        ..AppState::for_testing()
    });

    let body = json_of(authed(app, Method::GET, &format!("/purchases/{ID}")).await).await;

    assert_eq!(body["purchase"]["amount_cents"], json!(0));
    assert_eq!(body["profitability_cents"], json!(2000));
    assert_eq!(body["profitability_percent"], json!(null));
    assert_eq!(body["profitability_basis"], json!("sealed"));
}

#[tokio::test]
async fn get_purchase_is_not_found_for_an_unknown_purchase() {
    let mut mock_uc = MockGetPurchaseUseCase::new();
    mock_uc
        .expect_get_purchase()
        .times(1)
        .returning(|_, _| Box::pin(async { Err(FunctionalError::PurchaseNotFound.into()) }));
    let app = create_router(AppState {
        get_purchase_use_case: Arc::new(mock_uc),
        ..AppState::for_testing()
    });

    let response = authed(app, Method::GET, &format!("/purchases/{ID}")).await;

    assert_error(response, StatusCode::NOT_FOUND, "purchase_not_found").await;
}

#[tokio::test]
async fn an_id_that_is_not_a_uuid_designates_no_purchase() {
    for method in [Method::GET, Method::DELETE] {
        let app = create_router(AppState::for_testing());

        let response = authed(app, method, "/purchases/not-a-uuid").await;

        assert_error(response, StatusCode::NOT_FOUND, "purchase_not_found").await;
    }
}

#[tokio::test]
async fn create_purchase_returns_created_with_the_purchase() {
    let mut mock_uc = MockCreateSealedProductUseCase::new();
    mock_uc
        .expect_create_sealed_product()
        .withf(|_, request| {
            request.source
                == SealedProductSource::Manual {
                    product_type: SealedProductType::PreconstructedDeck,
                    set_code: SetCode::new("FDN"),
                    name: Some("Deck Bleu".to_string()),
                }
                && request.amount_cents == 4999
                && request.purchased_on == day()
        })
        .times(1)
        .returning(|_, _| Box::pin(async { Ok(purchase(Some("Deck Bleu"))) }));
    let app = create_router(AppState {
        create_sealed_product_use_case: Arc::new(mock_uc),
        ..AppState::for_testing()
    });

    let response = authed_json(
        app,
        Method::POST,
        "/purchases",
        json!({
            "product_type": "PRECONSTRUCTED_DECK",
            "set_code": "fdn",
            "name": "Deck Bleu",
            "amount_cents": 4999,
            "purchased_on": "2026-11-13",
        }),
    )
    .await;

    assert_eq!(response.status(), StatusCode::CREATED);
    assert_eq!(json_of(response).await, purchase_json(json!("Deck Bleu")));
}

#[tokio::test]
async fn create_purchase_propagates_refusals() {
    for (error, status, code) in [
        (
            FunctionalError::InvalidPurchasePrice,
            StatusCode::BAD_REQUEST,
            "invalid_purchase_price",
        ),
        (
            FunctionalError::SetNotFound,
            StatusCode::NOT_FOUND,
            "set_not_found",
        ),
        (
            FunctionalError::ProductReferenceNotFound,
            StatusCode::NOT_FOUND,
            "product_reference_not_found",
        ),
    ] {
        let mut mock_uc = MockCreateSealedProductUseCase::new();
        mock_uc
            .expect_create_sealed_product()
            .times(1)
            .returning(move |_, _| {
                let error = error.clone();
                Box::pin(async move { Err(error.into()) })
            });
        let app = create_router(AppState {
            create_sealed_product_use_case: Arc::new(mock_uc),
            ..AppState::for_testing()
        });

        let response = authed_json(
            app,
            Method::POST,
            "/purchases",
            json!({
                "product_type": "BOOSTER",
                "set_code": "FDN",
                "amount_cents": 0,
                "purchased_on": "2026-11-13",
            }),
        )
        .await;

        assert_error(response, status, code).await;
    }
}

#[tokio::test]
async fn create_purchase_refuses_an_unreadable_body_and_a_bad_set_code() {
    for body in [
        json!({ "product_type": "BOX", "set_code": "FDN", "amount_cents": 1, "purchased_on": "2026-11-13" }),
        json!({ "product_type": "BOOSTER", "set_code": "FDN", "amount_cents": 1, "purchased_on": "13/11/2026" }),
    ] {
        let app = create_router(AppState::for_testing());

        let response = authed_json(app, Method::POST, "/purchases", body).await;

        // Unknown type, malformed date: the JSON extractor's own refusal.
        assert_error(
            response,
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_request",
        )
        .await;
    }

    let app = create_router(AppState::for_testing());
    let response = authed_json(
        app,
        Method::POST,
        "/purchases",
        json!({ "product_type": "BOOSTER", "set_code": "F", "amount_cents": 1, "purchased_on": "2026-11-13" }),
    )
    .await;
    assert_error(response, StatusCode::BAD_REQUEST, "invalid_set_code").await;
}

#[tokio::test]
async fn create_purchase_with_a_reference_sends_only_the_reference() {
    let reference_id = Uuid::from_u128(7);
    let mut mock_uc = MockCreateSealedProductUseCase::new();
    mock_uc
        .expect_create_sealed_product()
        .withf(move |_, request| {
            request.source == SealedProductSource::Reference(reference_id)
                && request.amount_cents == 4999
        })
        .times(1)
        .returning(move |_, _| {
            Box::pin(async move {
                let mut linked = purchase(Some("Duskmourn Bundle"));
                if let PurchaseKind::SealedProduct {
                    product_reference_id,
                    ..
                } = &mut linked.kind
                {
                    *product_reference_id = Some(reference_id);
                }
                Ok(linked)
            })
        });
    let app = create_router(AppState {
        create_sealed_product_use_case: Arc::new(mock_uc),
        ..AppState::for_testing()
    });

    let response = authed_json(
        app,
        Method::POST,
        "/purchases",
        json!({
            "product_reference_id": reference_id,
            "amount_cents": 4999,
            "purchased_on": "2026-11-13",
        }),
    )
    .await;

    assert_eq!(response.status(), StatusCode::CREATED);
    let body = json_of(response).await;
    assert_eq!(body["product_reference_id"], json!(reference_id));
    assert_eq!(body["name"], "Duskmourn Bundle");
}

#[tokio::test]
async fn create_purchase_refuses_a_reference_given_with_a_type_a_set_or_a_name() {
    for typed_in in [
        json!({ "product_type": "BOOSTER" }),
        json!({ "set_code": "fdn" }),
        json!({ "name": "Deck Bleu" }),
    ] {
        let mut mock_uc = MockCreateSealedProductUseCase::new();
        mock_uc.expect_create_sealed_product().never();
        let app = create_router(AppState {
            create_sealed_product_use_case: Arc::new(mock_uc),
            ..AppState::for_testing()
        });
        let mut body = json!({
            "product_reference_id": Uuid::from_u128(7),
            "amount_cents": 4999,
            "purchased_on": "2026-11-13",
        });
        body.as_object_mut()
            .unwrap()
            .extend(typed_in.as_object().unwrap().clone());

        let response = authed_json(app, Method::POST, "/purchases", body).await;

        assert_error(response, StatusCode::BAD_REQUEST, "invalid_request").await;
    }
}

#[tokio::test]
async fn a_linked_purchase_exposes_the_image_of_its_reference_when_it_has_one() {
    let reference_id = Uuid::from_u128(7);
    let mut get = MockGetPurchaseUseCase::new();
    get.expect_get_purchase().returning(move |_, _| {
        Box::pin(async move {
            let mut linked = purchase(None);
            if let PurchaseKind::SealedProduct {
                product_reference_id,
                has_product_image,
                ..
            } = &mut linked.kind
            {
                *product_reference_id = Some(reference_id);
                *has_product_image = true;
            }
            Ok(PurchaseDetail {
                purchase: linked,
                content: vec![],
                sealed_value_cents: None,
            })
        })
    });
    let app = create_router(AppState {
        get_purchase_use_case: Arc::new(get),
        ..AppState::for_testing()
    });

    let response = authed(app, Method::GET, &format!("/purchases/{ID}")).await;

    assert_eq!(response.status(), StatusCode::OK);
    let body = json_of(response).await;
    assert_eq!(
        body["purchase"]["image_url"],
        "/product-images/00000000-0000-0000-0000-000000000007.webp"
    );
}

#[tokio::test]
async fn create_purchase_without_reference_nor_manual_entry_is_refused() {
    for body in [
        json!({ "amount_cents": 1, "purchased_on": "2026-11-13" }),
        json!({ "product_type": "BOOSTER", "amount_cents": 1, "purchased_on": "2026-11-13" }),
        json!({ "set_code": "FDN", "amount_cents": 1, "purchased_on": "2026-11-13" }),
    ] {
        let app = create_router(AppState::for_testing());

        let response = authed_json(app, Method::POST, "/purchases", body).await;

        assert_error(response, StatusCode::BAD_REQUEST, "invalid_request").await;
    }
}

#[tokio::test]
async fn update_purchase_passes_only_the_given_fields() {
    let mut mock_uc = MockUpdatePurchaseUseCase::new();
    mock_uc
        .expect_update_purchase()
        .withf(|_, id, edit| {
            *id == PurchaseId(Uuid::parse_str(ID).unwrap())
                && edit.amount_cents == Some(650)
                && edit.name.as_deref() == Some("")
                && edit.purchased_on.is_none()
                && edit.product_type.is_none()
                && edit.set_code.is_none()
                && edit.product_reference_id.is_none()
        })
        .times(1)
        .returning(|_, _, _| Box::pin(async { Ok(purchase(None)) }));
    let app = create_router(AppState {
        update_purchase_use_case: Arc::new(mock_uc),
        ..AppState::for_testing()
    });

    let response = authed_json(
        app,
        Method::PATCH,
        &format!("/purchases/{ID}"),
        json!({ "amount_cents": 650, "name": "" }),
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(json_of(response).await, purchase_json(json!(null)));
}

#[tokio::test]
async fn update_purchase_propagates_refusals() {
    for (error, status, code) in [
        (
            FunctionalError::PurchaseNotFound,
            StatusCode::NOT_FOUND,
            "purchase_not_found",
        ),
        (
            FunctionalError::InvalidPurchasePrice,
            StatusCode::BAD_REQUEST,
            "invalid_purchase_price",
        ),
        (
            FunctionalError::SetNotFound,
            StatusCode::NOT_FOUND,
            "set_not_found",
        ),
        (
            FunctionalError::InvalidRequest("a single card purchase has no type".to_string()),
            StatusCode::BAD_REQUEST,
            "invalid_request",
        ),
    ] {
        let mut mock_uc = MockUpdatePurchaseUseCase::new();
        mock_uc
            .expect_update_purchase()
            .times(1)
            .returning(move |_, _, _| {
                let error = error.clone();
                Box::pin(async move { Err(error.into()) })
            });
        let app = create_router(AppState {
            update_purchase_use_case: Arc::new(mock_uc),
            ..AppState::for_testing()
        });

        let response = authed_json(
            app,
            Method::PATCH,
            &format!("/purchases/{ID}"),
            json!({ "amount_cents": 1 }),
        )
        .await;

        assert_error(response, status, code).await;
    }
}

#[tokio::test]
async fn update_purchase_links_or_changes_the_product_reference() {
    let reference_id = Uuid::new_v4();
    let mut mock_uc = MockUpdatePurchaseUseCase::new();
    mock_uc
        .expect_update_purchase()
        .withf(move |_, _, edit| {
            edit.product_reference_id == Some(reference_id)
                && edit.amount_cents.is_none()
                && edit.name.is_none()
        })
        .times(1)
        .returning(|_, _, _| Box::pin(async { Ok(purchase(None)) }));
    let app = create_router(AppState {
        update_purchase_use_case: Arc::new(mock_uc),
        ..AppState::for_testing()
    });

    let response = authed_json(
        app,
        Method::PATCH,
        &format!("/purchases/{ID}"),
        json!({ "product_reference_id": reference_id }),
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn update_purchase_refuses_to_remove_the_product_reference() {
    let mut mock_uc = MockUpdatePurchaseUseCase::new();
    mock_uc.expect_update_purchase().never();
    let app = create_router(AppState {
        update_purchase_use_case: Arc::new(mock_uc),
        ..AppState::for_testing()
    });

    let response = authed_json(
        app,
        Method::PATCH,
        &format!("/purchases/{ID}"),
        json!({ "product_reference_id": null }),
    )
    .await;

    assert_error(response, StatusCode::BAD_REQUEST, "invalid_request").await;
}

#[tokio::test]
async fn update_purchase_refuses_an_unknown_or_removed_product_reference() {
    let mut mock_uc = MockUpdatePurchaseUseCase::new();
    mock_uc
        .expect_update_purchase()
        .times(1)
        .returning(|_, _, _| {
            Box::pin(async { Err(FunctionalError::ProductReferenceNotFound.into()) })
        });
    let app = create_router(AppState {
        update_purchase_use_case: Arc::new(mock_uc),
        ..AppState::for_testing()
    });

    let response = authed_json(
        app,
        Method::PATCH,
        &format!("/purchases/{ID}"),
        json!({ "product_reference_id": Uuid::new_v4() }),
    )
    .await;

    assert_error(
        response,
        StatusCode::NOT_FOUND,
        "product_reference_not_found",
    )
    .await;
}

#[tokio::test]
async fn delete_purchase_returns_no_content() {
    let mut mock_uc = MockDeletePurchaseUseCase::new();
    mock_uc
        .expect_delete_purchase()
        .withf(|_, id| *id == PurchaseId(Uuid::parse_str(ID).unwrap()))
        .times(1)
        .returning(|_, _| Box::pin(async { Ok(()) }));
    let app = create_router(AppState {
        delete_purchase_use_case: Arc::new(mock_uc),
        ..AppState::for_testing()
    });

    let response = authed(app, Method::DELETE, &format!("/purchases/{ID}")).await;

    assert_eq!(response.status(), StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn delete_purchase_propagates_purchase_not_found_and_failures() {
    for (error, status, code) in [
        (
            AppError::from(FunctionalError::PurchaseNotFound),
            StatusCode::NOT_FOUND,
            "purchase_not_found",
        ),
        (db_error(), StatusCode::INTERNAL_SERVER_ERROR, "internal"),
    ] {
        let mut mock_uc = MockDeletePurchaseUseCase::new();
        mock_uc
            .expect_delete_purchase()
            .times(1)
            .returning(move |_, _| {
                let error = error.clone();
                Box::pin(async move { Err(error) })
            });
        let app = create_router(AppState {
            delete_purchase_use_case: Arc::new(mock_uc),
            ..AppState::for_testing()
        });

        let response = authed(app, Method::DELETE, &format!("/purchases/{ID}")).await;

        assert_error(response, status, code).await;
    }
}

#[tokio::test]
async fn purchase_routes_refuse_anonymous_callers() {
    let item = format!("/purchases/{ID}");
    let routes = [
        (Method::GET, "/purchases"),
        (Method::POST, "/purchases"),
        (Method::GET, item.as_str()),
        (Method::PATCH, item.as_str()),
        (Method::DELETE, item.as_str()),
    ];

    assert_routes_refuse_anonymous(|| create_router(AppState::for_testing()), &routes).await;
}
