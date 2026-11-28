use crate::application::error::{AppError, InfraError};
use crate::application::use_case::{
    MockGetSetUseCase, MockListProductReferencesUseCase, MockListSetsUseCase,
};
use crate::domain::error::FunctionalError;
use crate::domain::product_reference::{ProductImageStatus, ProductReference};
use crate::domain::purchase::SealedProductType;
use crate::domain::set_name::{SetCode, SetName};
use crate::domain::user::UserId;
use crate::infrastructure::testing::{anonymous, assert_error, authed, json_of};
use crate::infrastructure::{AppState, create_router};
use axum::http::{Method, StatusCode};
use serde_json::json;
use std::sync::Arc;
use uuid::Uuid;

fn app_with(
    list_sets_use_case: MockListSetsUseCase,
    get_set_use_case: MockGetSetUseCase,
) -> axum::Router {
    create_router(AppState {
        list_sets_use_case: Arc::new(list_sets_use_case),
        get_set_use_case: Arc::new(get_set_use_case),
        ..AppState::for_testing()
    })
}

#[tokio::test]
async fn list_sets_delegates_to_use_case() {
    let mut mock_list = MockListSetsUseCase::new();
    mock_list.expect_list_sets().returning(|_| {
        Box::pin(async {
            Ok(vec![SetName {
                code: SetCode::new("ECL"),
                name: "Eclipsed".to_string(),
            }])
        })
    });

    let app = app_with(mock_list, MockGetSetUseCase::new());
    let response = anonymous(app, Method::GET, "/sets").await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        json_of(response).await,
        json!([{ "code": "ECL", "name": "Eclipsed" }])
    );
}

#[tokio::test]
async fn list_sets_without_owned_asks_for_the_whole_catalog() {
    let mut mock_list = MockListSetsUseCase::new();
    mock_list
        .expect_list_sets()
        .withf(|owner| owner.is_none())
        .times(1)
        .returning(|_| Box::pin(async { Ok(vec![]) }));

    let app = app_with(mock_list, MockGetSetUseCase::new());
    let response = anonymous(app, Method::GET, "/sets?owned=false").await;

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn list_sets_owned_passes_the_caller_to_the_use_case() {
    let mut mock_list = MockListSetsUseCase::new();
    mock_list
        .expect_list_sets()
        .withf(|owner| owner == &Some(UserId::new("test-user-id")))
        .times(1)
        .returning(|_| Box::pin(async { Ok(vec![]) }));

    let app = app_with(mock_list, MockGetSetUseCase::new());
    let response = authed(app, Method::GET, "/sets?owned=true").await;

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn list_sets_owned_requires_authentication() {
    let app = app_with(MockListSetsUseCase::new(), MockGetSetUseCase::new());
    let response = anonymous(app, Method::GET, "/sets?owned=true").await;

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn list_sets_propagates_use_case_error() {
    let mut mock_list = MockListSetsUseCase::new();
    mock_list.expect_list_sets().returning(|_| {
        Box::pin(async {
            Err(AppError::Infra(InfraError::RepositoryError(
                "db error".to_string(),
            )))
        })
    });

    let app = app_with(mock_list, MockGetSetUseCase::new());
    let response = anonymous(app, Method::GET, "/sets").await;

    assert_error(response, StatusCode::INTERNAL_SERVER_ERROR, "internal").await;
}

#[tokio::test]
async fn get_set_delegates_to_use_case() {
    let mut mock_get = MockGetSetUseCase::new();
    mock_get.expect_get_set().returning(|code| {
        let code = code.clone();
        Box::pin(async move {
            Ok(SetName {
                code,
                name: "Eclipsed".to_string(),
            })
        })
    });

    let app = app_with(MockListSetsUseCase::new(), mock_get);
    let response = anonymous(app, Method::GET, "/sets/ECL").await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        json_of(response).await,
        json!({ "code": "ECL", "name": "Eclipsed" })
    );
}

#[tokio::test]
async fn get_set_returns_bad_request_for_invalid_set_code() {
    let app = app_with(MockListSetsUseCase::new(), MockGetSetUseCase::new());
    let response = anonymous(app, Method::GET, "/sets/AB").await;

    assert_error(response, StatusCode::BAD_REQUEST, "invalid_set_code").await;
}

#[tokio::test]
async fn get_set_propagates_not_found_from_use_case() {
    let mut mock_get = MockGetSetUseCase::new();
    mock_get
        .expect_get_set()
        .returning(|_| Box::pin(async { Err(FunctionalError::SetNotFound.into()) }));

    let app = app_with(MockListSetsUseCase::new(), mock_get);
    let response = anonymous(app, Method::GET, "/sets/XXX").await;

    assert_error(response, StatusCode::NOT_FOUND, "set_not_found").await;
}

fn product_references_app(use_case: MockListProductReferencesUseCase) -> axum::Router {
    create_router(AppState {
        list_product_references_use_case: Arc::new(use_case),
        ..AppState::for_testing()
    })
}

#[tokio::test]
async fn list_product_references_gives_the_identity_type_name_and_image_of_each_reference() {
    let mut mock = MockListProductReferencesUseCase::new();
    mock.expect_list_product_references()
        .withf(|set_code| *set_code == SetCode::new("FDN"))
        .times(1)
        .returning(|set_code| {
            Box::pin(async move {
                let display = ProductReference {
                    id: Uuid::from_u128(1),
                    set_code: set_code.clone(),
                    product_type: SealedProductType::Display,
                    name: "Foundations Play Booster Display".to_string(),
                    tcgplayer_product_id: Some(27257),
                    cardmarket_product_id: Some(210128),
                    image_status: ProductImageStatus::Stored,
                };
                let without_image = ProductReference {
                    id: Uuid::from_u128(2),
                    image_status: ProductImageStatus::NotFound,
                    name: "Foundations Bundle".to_string(),
                    product_type: SealedProductType::Bundle,
                    ..display.clone()
                };
                Ok(vec![display, without_image])
            })
        });

    let response = anonymous(
        product_references_app(mock),
        Method::GET,
        "/sets/fdn/product-references",
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        json_of(response).await,
        json!([{
            "id": "00000000-0000-0000-0000-000000000001",
            "product_type": "DISPLAY",
            "name": "Foundations Play Booster Display",
            "image_url": "/product-images/00000000-0000-0000-0000-000000000001.webp"
        }, {
            "id": "00000000-0000-0000-0000-000000000002",
            "product_type": "BUNDLE",
            "name": "Foundations Bundle",
            "image_url": null
        }])
    );
}

#[tokio::test]
async fn list_product_references_returns_bad_request_for_invalid_set_code() {
    let response = anonymous(
        product_references_app(MockListProductReferencesUseCase::new()),
        Method::GET,
        "/sets/AB/product-references",
    )
    .await;

    assert_error(response, StatusCode::BAD_REQUEST, "invalid_set_code").await;
}
