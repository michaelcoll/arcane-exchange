use crate::application::error::AppError;
use crate::application::repository::ProductReferenceRepository;
use crate::application::use_case::ListProductReferencesUseCase;
use crate::domain::product_reference::ProductReference;
use crate::domain::set_name::SetCode;
use async_trait::async_trait;
use std::sync::Arc;

pub struct ListProductReferencesService {
    repository: Arc<dyn ProductReferenceRepository>,
}

impl ListProductReferencesService {
    pub fn new(repository: Arc<dyn ProductReferenceRepository>) -> Self {
        Self { repository }
    }
}

#[async_trait]
impl ListProductReferencesUseCase for ListProductReferencesService {
    async fn list_product_references(
        &self,
        set_code: SetCode,
    ) -> Result<Vec<ProductReference>, AppError> {
        self.repository.find_by_set(&set_code).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::repository::MockProductReferenceRepository;
    use crate::domain::product_reference::ProductImageStatus;
    use crate::domain::purchase::SealedProductType;
    use uuid::Uuid;

    #[tokio::test]
    async fn list_returns_the_references_of_the_set() {
        let reference = ProductReference {
            id: Uuid::from_u128(1),
            set_code: SetCode::new("FDN"),
            product_type: SealedProductType::Booster,
            name: "Foundations Play Booster".to_string(),
            tcgplayer_product_id: None,
            cardmarket_product_id: None,
            image_status: ProductImageStatus::Pending,
        };
        let expected = reference.clone();
        let mut repository = MockProductReferenceRepository::new();
        repository
            .expect_find_by_set()
            .withf(|set_code| *set_code == SetCode::new("FDN"))
            .times(1)
            .returning(move |_| {
                let reference = reference.clone();
                Box::pin(async move { Ok(vec![reference]) })
            });

        let found = ListProductReferencesService::new(Arc::new(repository))
            .list_product_references(SetCode::new("FDN"))
            .await
            .unwrap();

        assert_eq!(found, vec![expected]);
    }
}
