use crate::application::error::AppError;
use crate::application::repository::{ProductReferenceRepository, PurchaseRepository};
use crate::application::use_case::CreateSealedProductUseCase;
use crate::domain::error::FunctionalError;
use crate::domain::purchase::{
    NewSealedProduct, Purchase, PurchaseAmount, SealedProductRequest, SealedProductSource,
    normalize_sealed_product_name,
};
use crate::domain::user::UserId;
use async_trait::async_trait;
use std::sync::Arc;

pub struct CreateSealedProductService {
    repository: Arc<dyn PurchaseRepository>,
    product_references: Arc<dyn ProductReferenceRepository>,
}

impl CreateSealedProductService {
    pub fn new(
        repository: Arc<dyn PurchaseRepository>,
        product_references: Arc<dyn ProductReferenceRepository>,
    ) -> Self {
        Self {
            repository,
            product_references,
        }
    }
}

#[async_trait]
impl CreateSealedProductUseCase for CreateSealedProductService {
    async fn create_sealed_product(
        &self,
        user_id: UserId,
        request: SealedProductRequest,
    ) -> Result<Purchase, AppError> {
        let amount = PurchaseAmount::try_new(request.amount_cents)?;

        let product = match request.source {
            SealedProductSource::Reference(id) => {
                let reference = self
                    .product_references
                    .find(id)
                    .await?
                    .ok_or(FunctionalError::ProductReferenceNotFound)?;
                NewSealedProduct::from_reference(reference, amount, request.purchased_on)
            }
            SealedProductSource::Manual {
                product_type,
                set_code,
                name,
            } => NewSealedProduct {
                product_type,
                set_code,
                name: normalize_sealed_product_name(name.as_deref()),
                product_reference_id: None,
                amount,
                purchased_on: request.purchased_on,
            },
        };

        self.repository
            .create_sealed_product(&user_id, product)
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::repository::{MockProductReferenceRepository, MockPurchaseRepository};
    use crate::application::service::purchase::test_fixtures::{booster, day};
    use crate::domain::product_reference::{ProductImageStatus, ProductReference};
    use crate::domain::purchase::SealedProductType;
    use crate::domain::set_name::SetCode;
    use uuid::Uuid;

    fn service(
        purchases: MockPurchaseRepository,
        references: MockProductReferenceRepository,
    ) -> CreateSealedProductService {
        CreateSealedProductService::new(Arc::new(purchases), Arc::new(references))
    }

    fn request(name: Option<&str>, amount_cents: i32) -> SealedProductRequest {
        SealedProductRequest {
            source: SealedProductSource::Manual {
                product_type: SealedProductType::Display,
                set_code: SetCode::new("FDN"),
                name: name.map(str::to_string),
            },
            amount_cents,
            purchased_on: day(),
        }
    }

    fn reference_request(id: Uuid) -> SealedProductRequest {
        SealedProductRequest {
            source: SealedProductSource::Reference(id),
            amount_cents: 12_000,
            purchased_on: day(),
        }
    }

    #[tokio::test]
    async fn create_sealed_product_records_it_for_the_player() {
        let mut mock_repository = MockPurchaseRepository::new();
        mock_repository
            .expect_create_sealed_product()
            .withf(|user, product| {
                user.as_str() == "user_1"
                    && product.product_type == SealedProductType::Display
                    && product.product_reference_id.is_none()
                    && product.amount.cents() == 12_000
                    && product.purchased_on == day()
            })
            .times(1)
            .returning(|_, _| Box::pin(async { Ok(booster(None)) }));

        let purchase = service(mock_repository, MockProductReferenceRepository::new())
            .create_sealed_product(UserId::new("user_1"), request(None, 12_000))
            .await
            .unwrap();

        assert_eq!(purchase, booster(None));
    }

    #[tokio::test]
    async fn create_sealed_product_stores_a_blank_name_as_absent() {
        let mut mock_repository = MockPurchaseRepository::new();
        mock_repository
            .expect_create_sealed_product()
            .withf(|_, product| product.name.is_none())
            .times(1)
            .returning(|_, _| Box::pin(async { Ok(booster(None)) }));

        service(mock_repository, MockProductReferenceRepository::new())
            .create_sealed_product(UserId::new("user_1"), request(Some("  \t"), 499))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn create_sealed_product_trims_the_name() {
        let mut mock_repository = MockPurchaseRepository::new();
        mock_repository
            .expect_create_sealed_product()
            .withf(|_, product| product.name.as_deref() == Some("Deck Bleu"))
            .times(1)
            .returning(|_, _| Box::pin(async { Ok(booster(Some("Deck Bleu"))) }));

        service(mock_repository, MockProductReferenceRepository::new())
            .create_sealed_product(UserId::new("user_1"), request(Some(" Deck Bleu "), 499))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn create_sealed_product_records_an_offered_product() {
        let mut mock_repository = MockPurchaseRepository::new();
        mock_repository
            .expect_create_sealed_product()
            .withf(|_, product| product.amount.cents() == 0)
            .times(1)
            .returning(|_, _| Box::pin(async { Ok(booster(None)) }));

        service(mock_repository, MockProductReferenceRepository::new())
            .create_sealed_product(UserId::new("user_1"), request(None, 0))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn create_sealed_product_refuses_a_negative_amount_without_touching_the_repository() {
        let service = service(
            MockPurchaseRepository::new(),
            MockProductReferenceRepository::new(),
        );

        for cents in [-1, -499] {
            let result = service
                .create_sealed_product(UserId::new("user_1"), request(None, cents))
                .await;

            match result.unwrap_err() {
                AppError::Functional(FunctionalError::InvalidPurchasePrice) => {}
                other => panic!("Expected InvalidPurchasePrice, got {other:?}"),
            }
        }
    }

    #[tokio::test]
    async fn create_sealed_product_propagates_an_unknown_set() {
        let mut mock_repository = MockPurchaseRepository::new();
        mock_repository
            .expect_create_sealed_product()
            .times(1)
            .returning(|_, _| Box::pin(async { Err(FunctionalError::SetNotFound.into()) }));

        let result = service(mock_repository, MockProductReferenceRepository::new())
            .create_sealed_product(UserId::new("user_1"), request(None, 499))
            .await;

        match result.unwrap_err() {
            AppError::Functional(FunctionalError::SetNotFound) => {}
            other => panic!("Expected SetNotFound, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn a_linked_purchase_takes_its_type_set_and_name_from_the_reference() {
        let id = Uuid::from_u128(7);
        let mut references = MockProductReferenceRepository::new();
        references.expect_find().returning(move |_| {
            Box::pin(async move {
                Ok(Some(ProductReference {
                    id,
                    set_code: SetCode::new("DSK"),
                    product_type: SealedProductType::Bundle,
                    name: "Duskmourn Bundle".to_string(),
                    tcgplayer_product_id: None,
                    cardmarket_product_id: None,
                    image_status: ProductImageStatus::Pending,
                }))
            })
        });
        let mut purchases = MockPurchaseRepository::new();
        purchases
            .expect_create_sealed_product()
            .withf(move |_, product| {
                product.product_type == SealedProductType::Bundle
                    && product.set_code == SetCode::new("DSK")
                    && product.name.as_deref() == Some("Duskmourn Bundle")
                    && product.product_reference_id == Some(id)
                    && product.amount.cents() == 12_000
            })
            .times(1)
            .returning(|_, _| Box::pin(async { Ok(booster(None)) }));

        service(purchases, references)
            .create_sealed_product(UserId::new("user_1"), reference_request(id))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn an_unknown_or_removed_reference_is_refused_without_writing() {
        let mut references = MockProductReferenceRepository::new();
        references
            .expect_find()
            .returning(|_| Box::pin(async { Ok(None) }));

        let result = service(MockPurchaseRepository::new(), references)
            .create_sealed_product(UserId::new("user_1"), reference_request(Uuid::from_u128(7)))
            .await;

        match result.unwrap_err() {
            AppError::Functional(FunctionalError::ProductReferenceNotFound) => {}
            other => panic!("Expected ProductReferenceNotFound, got {other:?}"),
        }
    }
}
