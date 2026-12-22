use crate::application::error::AppError;
use crate::application::repository::{ProductReferenceRepository, PurchaseRepository};
use crate::application::use_case::UpdatePurchaseUseCase;
use crate::domain::error::FunctionalError;
use crate::domain::purchase::{
    Purchase, PurchaseAmount, PurchaseChanges, PurchaseEditRequest, PurchaseId, PurchaseKind,
    normalize_sealed_product_name,
};
use crate::domain::user::UserId;
use async_trait::async_trait;
use std::sync::Arc;

pub struct UpdatePurchaseService {
    repository: Arc<dyn PurchaseRepository>,
    product_references: Arc<dyn ProductReferenceRepository>,
}

impl UpdatePurchaseService {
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
impl UpdatePurchaseUseCase for UpdatePurchaseService {
    async fn update_purchase(
        &self,
        user_id: UserId,
        id: PurchaseId,
        edit: PurchaseEditRequest,
    ) -> Result<Purchase, AppError> {
        let typed_in =
            edit.product_type.is_some() || edit.set_code.is_some() || edit.name.is_some();
        if edit.product_reference_id.is_some() && typed_in {
            return Err(FunctionalError::InvalidRequest(
                "a product reference replaces the type, set and name, which cannot be given with it"
                    .to_string(),
            )
            .into());
        }
        let amount = edit.amount_cents.map(PurchaseAmount::try_new).transpose()?;
        let describes_product = typed_in || edit.product_reference_id.is_some();
        // Only what depends on the kind of the Purchase needs it read first.
        if describes_product || amount.is_some_and(PurchaseAmount::is_offered) {
            let purchase = self.repository.find(&user_id, id).await?;
            if let Some(amount) = amount {
                purchase.kind.check_amount(amount)?;
            }
            match purchase.kind {
                PurchaseKind::SingleCard { .. } if describes_product => {
                    return Err(FunctionalError::InvalidRequest(
                        "a single card purchase has no type, set or name".to_string(),
                    )
                    .into());
                }
                PurchaseKind::SealedProduct {
                    product_reference_id: Some(_),
                    ..
                } if typed_in => {
                    return Err(FunctionalError::InvalidRequest(
                        "the type, set and name of a linked purchase come from its product reference: change the product reference instead"
                            .to_string(),
                    )
                    .into());
                }
                PurchaseKind::SingleCard { .. } | PurchaseKind::SealedProduct { .. } => {}
            }
        }

        let mut changes = PurchaseChanges {
            amount,
            purchased_on: edit.purchased_on,
            product_type: edit.product_type,
            set_code: edit.set_code,
            name: edit
                .name
                .map(|name| normalize_sealed_product_name(Some(&name))),
            product_reference_id: None,
        };
        if let Some(reference_id) = edit.product_reference_id {
            let reference = self
                .product_references
                .find(reference_id)
                .await?
                .ok_or(FunctionalError::ProductReferenceNotFound)?;
            changes.link_to(reference);
        }

        self.repository.update(&user_id, id, changes).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::repository::{MockProductReferenceRepository, MockPurchaseRepository};
    use crate::application::service::purchase::test_fixtures::{
        booster, day, purchase_id, single_card,
    };
    use crate::domain::product_reference::{ProductImageStatus, ProductReference};
    use crate::domain::purchase::SealedProductType;
    use crate::domain::set_name::SetCode;
    use uuid::Uuid;

    fn service(purchases: MockPurchaseRepository) -> UpdatePurchaseService {
        UpdatePurchaseService::new(
            Arc::new(purchases),
            Arc::new(MockProductReferenceRepository::new()),
        )
    }

    fn service_with_reference(
        purchases: MockPurchaseRepository,
        reference: Option<ProductReference>,
    ) -> UpdatePurchaseService {
        let mut references = MockProductReferenceRepository::new();
        references.expect_find().returning(move |_| {
            let reference = reference.clone();
            Box::pin(async move { Ok(reference) })
        });
        UpdatePurchaseService::new(Arc::new(purchases), Arc::new(references))
    }

    fn reference(id: Uuid) -> ProductReference {
        ProductReference {
            id,
            set_code: SetCode::new("DSK"),
            product_type: SealedProductType::Bundle,
            name: "Duskmourn Bundle".to_string(),
            tcgplayer_product_id: None,
            cardmarket_product_id: None,
            image_status: ProductImageStatus::Pending,
        }
    }

    fn linked_booster() -> Purchase {
        let mut purchase = booster(None);
        if let PurchaseKind::SealedProduct {
            product_reference_id,
            ..
        } = &mut purchase.kind
        {
            *product_reference_id = Some(Uuid::from_u128(7));
        }
        purchase
    }

    fn link_to(id: Uuid) -> PurchaseEditRequest {
        PurchaseEditRequest {
            product_reference_id: Some(id),
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn update_purchase_replaces_type_set_and_name_by_the_reference_ones() {
        let id = Uuid::new_v4();
        let mut purchases = MockPurchaseRepository::new();
        purchases
            .expect_find()
            .returning(|_, _| Box::pin(async { Ok(booster(None)) }));
        purchases
            .expect_update()
            .withf(move |_, _, changes| {
                *changes
                    == PurchaseChanges {
                        product_type: Some(SealedProductType::Bundle),
                        set_code: Some(SetCode::new("DSK")),
                        name: Some(Some("Duskmourn Bundle".to_string())),
                        product_reference_id: Some(id),
                        ..Default::default()
                    }
            })
            .times(1)
            .returning(|_, _, _| Box::pin(async { Ok(booster(None)) }));

        service_with_reference(purchases, Some(reference(id)))
            .update_purchase(UserId::new("user_1"), purchase_id(), link_to(id))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn update_purchase_refuses_an_unknown_or_removed_reference() {
        let mut purchases = MockPurchaseRepository::new();
        purchases
            .expect_find()
            .returning(|_, _| Box::pin(async { Ok(booster(None)) }));
        purchases.expect_update().never();

        let error = service_with_reference(purchases, None)
            .update_purchase(
                UserId::new("user_1"),
                purchase_id(),
                link_to(Uuid::new_v4()),
            )
            .await
            .unwrap_err();

        assert_eq!(error.code(), "product_reference_not_found");
    }

    #[tokio::test]
    async fn update_purchase_refuses_a_reference_on_a_single_card() {
        let id = Uuid::new_v4();
        let mut purchases = MockPurchaseRepository::new();
        purchases
            .expect_find()
            .returning(|_, _| Box::pin(async { Ok(single_card()) }));
        purchases.expect_update().never();

        let error = service_with_reference(purchases, Some(reference(id)))
            .update_purchase(UserId::new("user_1"), purchase_id(), link_to(id))
            .await
            .unwrap_err();

        assert_eq!(error.code(), "invalid_request");
    }

    #[tokio::test]
    async fn update_purchase_refuses_a_reference_given_with_a_typed_in_type_set_or_name() {
        let id = Uuid::new_v4();
        let mut purchases = MockPurchaseRepository::new();
        purchases.expect_update().never();

        let error = service_with_reference(purchases, Some(reference(id)))
            .update_purchase(
                UserId::new("user_1"),
                purchase_id(),
                PurchaseEditRequest {
                    name: Some("x".to_string()),
                    ..link_to(id)
                },
            )
            .await
            .unwrap_err();

        assert_eq!(error.code(), "invalid_request");
    }

    #[tokio::test]
    async fn update_purchase_refuses_a_type_a_set_or_a_name_on_a_linked_purchase() {
        let edits = [
            PurchaseEditRequest {
                product_type: Some(SealedProductType::Display),
                ..Default::default()
            },
            PurchaseEditRequest {
                set_code: Some(SetCode::new("DSK")),
                ..Default::default()
            },
            PurchaseEditRequest {
                name: Some("x".to_string()),
                ..Default::default()
            },
        ];
        for edit in edits {
            let mut mock_repository = MockPurchaseRepository::new();
            mock_repository
                .expect_find()
                .returning(|_, _| Box::pin(async { Ok(linked_booster()) }));
            mock_repository.expect_update().never();

            let error = service(mock_repository)
                .update_purchase(UserId::new("user_1"), purchase_id(), edit)
                .await
                .unwrap_err();

            assert_eq!(error.code(), "invalid_request");
        }
    }

    #[tokio::test]
    async fn update_purchase_changes_the_amount_and_the_date_of_a_linked_purchase() {
        let mut mock_repository = MockPurchaseRepository::new();
        mock_repository
            .expect_update()
            .withf(|_, _, changes| changes.amount == Some(PurchaseAmount::try_new(650).unwrap()))
            .times(1)
            .returning(|_, _, _| Box::pin(async { Ok(linked_booster()) }));

        service(mock_repository)
            .update_purchase(
                UserId::new("user_1"),
                purchase_id(),
                PurchaseEditRequest {
                    amount_cents: Some(650),
                    purchased_on: Some(day()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn update_purchase_replaces_only_what_is_given() {
        let mut mock_repository = MockPurchaseRepository::new();
        mock_repository
            .expect_update()
            .withf(|user, id, changes| {
                user.as_str() == "user_1"
                    && *id == purchase_id()
                    && *changes
                        == PurchaseChanges {
                            amount: Some(PurchaseAmount::try_new(650).unwrap()),
                            purchased_on: Some(day()),
                            ..Default::default()
                        }
            })
            .times(1)
            .returning(|_, _, _| Box::pin(async { Ok(booster(None)) }));

        let service = service(mock_repository);
        service
            .update_purchase(
                UserId::new("user_1"),
                purchase_id(),
                PurchaseEditRequest {
                    amount_cents: Some(650),
                    purchased_on: Some(day()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn update_purchase_clears_the_name_when_it_is_empty_or_blank() {
        for name in ["", "   "] {
            let mut mock_repository = MockPurchaseRepository::new();
            mock_repository
                .expect_find()
                .returning(|_, _| Box::pin(async { Ok(booster(None)) }));
            mock_repository
                .expect_update()
                .withf(|_, _, changes| changes.name == Some(None))
                .times(1)
                .returning(|_, _, _| Box::pin(async { Ok(booster(None)) }));

            let service = service(mock_repository);
            service
                .update_purchase(
                    UserId::new("user_1"),
                    purchase_id(),
                    PurchaseEditRequest {
                        name: Some(name.to_string()),
                        ..Default::default()
                    },
                )
                .await
                .unwrap();
        }
    }

    #[tokio::test]
    async fn update_purchase_sets_a_trimmed_name() {
        let mut mock_repository = MockPurchaseRepository::new();
        mock_repository
            .expect_find()
            .returning(|_, _| Box::pin(async { Ok(booster(None)) }));
        mock_repository
            .expect_update()
            .withf(|_, _, changes| changes.name == Some(Some("Deck Rouge".to_string())))
            .times(1)
            .returning(|_, _, _| Box::pin(async { Ok(booster(Some("Deck Rouge"))) }));

        let service = service(mock_repository);
        service
            .update_purchase(
                UserId::new("user_1"),
                purchase_id(),
                PurchaseEditRequest {
                    name: Some(" Deck Rouge ".to_string()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn update_purchase_keeps_the_name_when_absent() {
        let mut mock_repository = MockPurchaseRepository::new();
        mock_repository
            .expect_update()
            .withf(|_, _, changes| changes.name.is_none())
            .times(1)
            .returning(|_, _, _| Box::pin(async { Ok(booster(None)) }));

        let service = service(mock_repository);
        service
            .update_purchase(
                UserId::new("user_1"),
                purchase_id(),
                PurchaseEditRequest::default(),
            )
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn update_purchase_refuses_a_type_a_set_or_a_name_on_a_single_card() {
        let edits = [
            PurchaseEditRequest {
                product_type: Some(SealedProductType::Display),
                ..Default::default()
            },
            PurchaseEditRequest {
                set_code: Some(SetCode::new("DSK")),
                ..Default::default()
            },
            PurchaseEditRequest {
                name: Some(String::new()),
                ..Default::default()
            },
        ];
        for edit in edits {
            let mut mock_repository = MockPurchaseRepository::new();
            mock_repository
                .expect_find()
                .returning(|_, _| Box::pin(async { Ok(single_card()) }));
            mock_repository.expect_update().never();
            let service = service(mock_repository);

            let error = service
                .update_purchase(UserId::new("user_1"), purchase_id(), edit)
                .await
                .unwrap_err();

            assert_eq!(error.code(), "invalid_request");
        }
    }

    #[tokio::test]
    async fn update_purchase_changes_the_amount_and_the_date_of_a_single_card() {
        let mut mock_repository = MockPurchaseRepository::new();
        mock_repository
            .expect_update()
            .withf(|_, _, changes| {
                changes.amount == Some(PurchaseAmount::try_new(650).unwrap())
                    && changes.purchased_on == Some(day())
            })
            .times(1)
            .returning(|_, _, _| Box::pin(async { Ok(single_card()) }));
        let service = service(mock_repository);

        service
            .update_purchase(
                UserId::new("user_1"),
                purchase_id(),
                PurchaseEditRequest {
                    amount_cents: Some(650),
                    purchased_on: Some(day()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
    }

    fn amount_of(cents: i32) -> PurchaseEditRequest {
        PurchaseEditRequest {
            amount_cents: Some(cents),
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn update_purchase_refuses_a_negative_amount_without_touching_the_repository() {
        let service = service(MockPurchaseRepository::new());

        let result = service
            .update_purchase(UserId::new("user_1"), purchase_id(), amount_of(-1))
            .await;

        match result.unwrap_err() {
            AppError::Functional(FunctionalError::InvalidPurchasePrice) => {}
            other => panic!("Expected InvalidPurchasePrice, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn update_purchase_declares_a_paid_sealed_product_offered() {
        let mut mock_repository = MockPurchaseRepository::new();
        mock_repository
            .expect_find()
            .returning(|_, _| Box::pin(async { Ok(booster(None)) }));
        mock_repository
            .expect_update()
            .withf(|_, _, changes| changes.amount == Some(PurchaseAmount::try_new(0).unwrap()))
            .times(1)
            .returning(|_, _, _| Box::pin(async { Ok(booster(None)) }));

        service(mock_repository)
            .update_purchase(UserId::new("user_1"), purchase_id(), amount_of(0))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn update_purchase_gives_a_price_to_an_offered_product() {
        let mut mock_repository = MockPurchaseRepository::new();
        mock_repository
            .expect_update()
            .withf(|_, _, changes| changes.amount == Some(PurchaseAmount::try_new(499).unwrap()))
            .times(1)
            .returning(|_, _, _| Box::pin(async { Ok(booster(None)) }));

        service(mock_repository)
            .update_purchase(UserId::new("user_1"), purchase_id(), amount_of(499))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn update_purchase_refuses_to_declare_a_single_card_offered() {
        let mut mock_repository = MockPurchaseRepository::new();
        mock_repository
            .expect_find()
            .returning(|_, _| Box::pin(async { Ok(single_card()) }));
        mock_repository.expect_update().never();

        let error = service(mock_repository)
            .update_purchase(UserId::new("user_1"), purchase_id(), amount_of(0))
            .await
            .unwrap_err();

        assert_eq!(error.code(), "invalid_purchase_price");
    }

    #[tokio::test]
    async fn update_purchase_propagates_purchase_not_found() {
        let mut mock_repository = MockPurchaseRepository::new();
        mock_repository
            .expect_update()
            .times(1)
            .returning(|_, _, _| Box::pin(async { Err(FunctionalError::PurchaseNotFound.into()) }));

        let service = service(mock_repository);
        let result = service
            .update_purchase(
                UserId::new("user_1"),
                purchase_id(),
                PurchaseEditRequest::default(),
            )
            .await;

        match result.unwrap_err() {
            AppError::Functional(FunctionalError::PurchaseNotFound) => {}
            other => panic!("Expected PurchaseNotFound, got {other:?}"),
        }
    }
}
