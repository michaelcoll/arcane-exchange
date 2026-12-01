use crate::application::caller::TcgPlayerCaller;
use crate::application::enrichment_queue::{Enricher, EnrichmentQueue};
use crate::application::error::AppError;
use crate::application::repository::{ProductImageRepository, ProductReferenceRepository};
use crate::application::use_case::EnqueueProductImageUpdateUseCase;
use async_trait::async_trait;
use std::sync::Arc;
use uuid::Uuid;

/// Downloads the image of a Product reference from TCGplayer and stores it (ADR-0023).
///
/// A "not found" is recorded and the reference is never queued again. A technical error fails the
/// resolution: the reference stays pending, and the next refresh queues it again.
pub struct ProductImageEnricher {
    repository: Arc<dyn ProductReferenceRepository>,
    image_repository: Arc<dyn ProductImageRepository>,
    tcgplayer_caller: Arc<dyn TcgPlayerCaller>,
}

impl ProductImageEnricher {
    pub fn new(
        repository: Arc<dyn ProductReferenceRepository>,
        image_repository: Arc<dyn ProductImageRepository>,
        tcgplayer_caller: Arc<dyn TcgPlayerCaller>,
    ) -> Self {
        Self {
            repository,
            image_repository,
            tcgplayer_caller,
        }
    }
}

#[async_trait]
impl Enricher for ProductImageEnricher {
    type Key = Uuid;
    /// The TCGplayer id of the product.
    type Lookup = u32;
    const NAME: &'static str = "Product image";

    async fn pending(&self) -> Result<Vec<(Uuid, u32)>, AppError> {
        self.repository.find_pending_image().await
    }

    async fn resolve(&self, id: &Uuid, tcgplayer_product_id: u32) -> Result<(), AppError> {
        let Some(image) = self
            .tcgplayer_caller
            .get_product_image(tcgplayer_product_id)
            .await?
        else {
            tracing::warn!("No image found for product reference {id}");
            self.repository.mark_image_not_found(*id).await?;
            return Ok(());
        };
        self.image_repository.save_image(*id, &image).await?;
        self.repository.mark_image_stored(*id).await?;
        tracing::info!("{id} image ✓");
        Ok(())
    }
}

#[async_trait]
impl EnqueueProductImageUpdateUseCase for EnrichmentQueue<ProductImageEnricher> {
    async fn enqueue_pending_updates(&self) -> Result<usize, AppError> {
        self.enqueue_pending().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::caller::MockTcgPlayerCaller;
    use crate::application::error::InfraError;
    use crate::application::repository::{
        MockCardPricesViewRepository, MockProductImageRepository, MockProductReferenceRepository,
    };

    fn id() -> Uuid {
        Uuid::from_u128(1)
    }

    fn caller_returning(image: Result<Option<Vec<u8>>, ()>) -> MockTcgPlayerCaller {
        let mut caller = MockTcgPlayerCaller::new();
        caller
            .expect_get_product_image()
            .withf(|product_id| *product_id == 27257)
            .times(1)
            .returning(move |_| {
                let image = image
                    .clone()
                    .map_err(|()| InfraError::CallError("timeout".into()).into());
                Box::pin(async move { image })
            });
        caller
    }

    fn enricher(
        repository: MockProductReferenceRepository,
        image_repository: MockProductImageRepository,
        caller: MockTcgPlayerCaller,
    ) -> ProductImageEnricher {
        ProductImageEnricher::new(
            Arc::new(repository),
            Arc::new(image_repository),
            Arc::new(caller),
        )
    }

    #[tokio::test]
    async fn a_found_image_is_stored_and_recorded() {
        let mut image_repository = MockProductImageRepository::new();
        image_repository
            .expect_save_image()
            .withf(|saved_id, bytes| *saved_id == id() && bytes == b"webp")
            .times(1)
            .returning(|_, _| Box::pin(async { Ok(()) }));
        let mut repository = MockProductReferenceRepository::new();
        repository
            .expect_mark_image_stored()
            .withf(|stored_id| *stored_id == id())
            .times(1)
            .returning(|_| Box::pin(async { Ok(()) }));
        let enricher = enricher(
            repository,
            image_repository,
            caller_returning(Ok(Some(b"webp".to_vec()))),
        );

        enricher.resolve(&id(), 27257).await.unwrap();
    }

    #[tokio::test]
    async fn a_not_found_is_recorded_and_stores_no_image() {
        let mut repository = MockProductReferenceRepository::new();
        repository
            .expect_mark_image_not_found()
            .withf(|missing_id| *missing_id == id())
            .times(1)
            .returning(|_| Box::pin(async { Ok(()) }));
        let enricher = enricher(
            repository,
            MockProductImageRepository::new(),
            caller_returning(Ok(None)),
        );

        enricher.resolve(&id(), 27257).await.unwrap();
    }

    #[tokio::test]
    async fn a_technical_error_fails_and_stores_nothing() {
        let enricher = enricher(
            MockProductReferenceRepository::new(),
            MockProductImageRepository::new(),
            caller_returning(Err(())),
        );

        let result = enricher.resolve(&id(), 27257).await;

        assert!(matches!(
            result,
            Err(AppError::Infra(InfraError::CallError(_)))
        ));
    }

    #[tokio::test]
    async fn pending_lists_the_references_with_a_pending_image() {
        let mut repository = MockProductReferenceRepository::new();
        repository
            .expect_find_pending_image()
            .times(1)
            .returning(|| Box::pin(async { Ok(vec![(id(), 27257)]) }));
        let enricher = enricher(
            repository,
            MockProductImageRepository::new(),
            MockTcgPlayerCaller::new(),
        );

        assert_eq!(enricher.pending().await.unwrap(), vec![(id(), 27257)]);
    }

    #[tokio::test]
    async fn pending_updates_queue_the_references_with_a_pending_image() {
        let mut repository = MockProductReferenceRepository::new();
        repository
            .expect_find_pending_image()
            .returning(|| Box::pin(async { Ok(vec![(id(), 27257)]) }));
        let enricher = enricher(
            repository,
            MockProductImageRepository::new(),
            MockTcgPlayerCaller::new(),
        );
        let (queue, _worker) =
            EnrichmentQueue::new(enricher, Arc::new(MockCardPricesViewRepository::new()));

        assert_eq!(queue.enqueue_pending_updates().await.unwrap(), 1);
    }
}
