use crate::application::caller::{MtgJsonCaller, MtgJsonSealedProduct};
use crate::application::error::{AppError, InfraError};
use crate::application::repository::{ProductReferenceRepository, SetNameRepository};
use crate::application::use_case::{
    EnqueueProductImageUpdateUseCase, RefreshProductReferencesUseCase,
};
use crate::domain::product_reference::{ProductImageStatus, ProductReference};
use crate::domain::purchase::SealedProductType;
use crate::domain::set_name::SetCode;
use async_trait::async_trait;
use std::collections::HashSet;
use std::sync::Arc;

pub struct RefreshProductReferencesService {
    mtgjson_caller: Arc<dyn MtgJsonCaller>,
    set_name_repository: Arc<dyn SetNameRepository>,
    repository: Arc<dyn ProductReferenceRepository>,
    enqueue_product_images: Arc<dyn EnqueueProductImageUpdateUseCase>,
}

impl RefreshProductReferencesService {
    pub fn new(
        mtgjson_caller: Arc<dyn MtgJsonCaller>,
        set_name_repository: Arc<dyn SetNameRepository>,
        repository: Arc<dyn ProductReferenceRepository>,
        enqueue_product_images: Arc<dyn EnqueueProductImageUpdateUseCase>,
    ) -> Self {
        Self {
            mtgjson_caller,
            set_name_repository,
            repository,
            enqueue_product_images,
        }
    }
}

/// The type of a MTGJSON product, or `None` for what the platform does not handle (cases, boxes,
/// Secret Lair, MTGO codes, draft sets...).
fn product_type(category: &str, subtype: Option<&str>) -> Option<SealedProductType> {
    match (category, subtype) {
        ("booster_pack", _) => Some(SealedProductType::Booster),
        ("booster_box", _) => Some(SealedProductType::Display),
        ("bundle", _) => Some(SealedProductType::Bundle),
        ("limited_aid_tool", Some("prerelease_kit")) => Some(SealedProductType::PrereleasePack),
        ("deck", _) => Some(SealedProductType::PreconstructedDeck),
        _ => None,
    }
}

fn to_reference(
    product: MtgJsonSealedProduct,
    known_sets: &HashSet<SetCode>,
) -> Option<ProductReference> {
    let product_type = product_type(&product.category, product.subtype.as_deref())?;
    let set_code = SetCode::try_new(product.set_code)
        .ok()
        .filter(|set_code| known_sets.contains(set_code))?;
    Some(ProductReference {
        id: product.uuid,
        set_code,
        product_type,
        name: product.name,
        tcgplayer_product_id: product.tcgplayer_product_id,
        cardmarket_product_id: product.cardmarket_product_id,
        image_status: ProductImageStatus::Pending,
    })
}

#[async_trait]
impl RefreshProductReferencesUseCase for RefreshProductReferencesService {
    #[tracing::instrument(skip(self))]
    async fn refresh_product_references(&self) -> Result<(), AppError> {
        let products = self.mtgjson_caller.get_sealed_products().await?;
        if products.is_empty() {
            // An empty list would have `synchronize` delete every reference: keep them.
            return Err(InfraError::CallError("MTGJSON returned no sealed product".into()).into());
        }
        let known_sets: HashSet<SetCode> = self
            .set_name_repository
            .find_all(None)
            .await?
            .into_iter()
            .map(|set| set.code)
            .collect();

        let references: Vec<ProductReference> = products
            .into_iter()
            .filter_map(|product| to_reference(product, &known_sets))
            .collect();
        self.repository.synchronize(&references).await?;

        tracing::info!(count = references.len(), "Product references refreshed");

        let queued = self
            .enqueue_product_images
            .enqueue_pending_updates()
            .await?;
        tracing::info!(queued, "Product reference images queued");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::caller::MockMtgJsonCaller;
    use crate::application::repository::{MockProductReferenceRepository, MockSetNameRepository};
    use crate::application::use_case::MockEnqueueProductImageUpdateUseCase;
    use crate::domain::set_name::SetName;
    use uuid::Uuid;

    fn product(
        n: u128,
        set_code: &str,
        category: &str,
        subtype: Option<&str>,
    ) -> MtgJsonSealedProduct {
        MtgJsonSealedProduct {
            uuid: Uuid::from_u128(n),
            set_code: set_code.to_string(),
            category: category.to_string(),
            subtype: subtype.map(str::to_string),
            name: format!("Product {n}"),
            tcgplayer_product_id: Some(10),
            cardmarket_product_id: Some(20),
        }
    }

    fn caller_returning(products: Vec<MtgJsonSealedProduct>) -> MockMtgJsonCaller {
        let mut caller = MockMtgJsonCaller::new();
        caller.expect_get_sealed_products().returning(move || {
            let products = products.clone();
            Box::pin(async move { Ok(products) })
        });
        caller
    }

    fn images_queued(times: usize) -> MockEnqueueProductImageUpdateUseCase {
        let mut enqueue = MockEnqueueProductImageUpdateUseCase::new();
        enqueue
            .expect_enqueue_pending_updates()
            .times(times)
            .returning(|| Box::pin(async { Ok(0) }));
        enqueue
    }

    fn known_sets(codes: &[&str]) -> MockSetNameRepository {
        let sets: Vec<SetName> = codes
            .iter()
            .map(|code| SetName::new(*code, "A set"))
            .collect();
        let mut repository = MockSetNameRepository::new();
        repository.expect_find_all().returning(move |_| {
            let sets = sets.clone();
            Box::pin(async move { Ok(sets) })
        });
        repository
    }

    /// Runs a refresh and returns what the repository was asked to synchronize.
    async fn refreshed(
        products: Vec<MtgJsonSealedProduct>,
        sets: &[&str],
    ) -> Vec<ProductReference> {
        let written = Arc::new(std::sync::Mutex::new(None));
        let mut repository = MockProductReferenceRepository::new();
        let sink = written.clone();
        repository
            .expect_synchronize()
            .times(1)
            .returning(move |references| {
                *sink.lock().unwrap() = Some(references.to_vec());
                Box::pin(async { Ok(()) })
            });

        RefreshProductReferencesService::new(
            Arc::new(caller_returning(products)),
            Arc::new(known_sets(sets)),
            Arc::new(repository),
            Arc::new(images_queued(1)),
        )
        .refresh_product_references()
        .await
        .unwrap();

        written.lock().unwrap().take().unwrap()
    }

    #[tokio::test]
    async fn the_mtgjson_categories_become_the_five_product_types() {
        let references = refreshed(
            vec![
                product(1, "FDN", "booster_pack", Some("play")),
                product(2, "FDN", "booster_box", Some("collector")),
                product(3, "FDN", "bundle", Some("fat_pack")),
                product(4, "FDN", "limited_aid_tool", Some("prerelease_kit")),
                product(5, "FDN", "deck", Some("commander")),
            ],
            &["FDN"],
        )
        .await;

        let types: Vec<SealedProductType> = references
            .iter()
            .map(|reference| reference.product_type)
            .collect();
        assert_eq!(
            types,
            vec![
                SealedProductType::Booster,
                SealedProductType::Display,
                SealedProductType::Bundle,
                SealedProductType::PrereleasePack,
                SealedProductType::PreconstructedDeck,
            ]
        );
    }

    #[tokio::test]
    async fn a_reference_keeps_its_identity_set_name_and_external_ids() {
        let references = refreshed(
            vec![product(1, "fdn", "booster_box", Some("play"))],
            &["FDN"],
        )
        .await;

        assert_eq!(
            references,
            vec![ProductReference {
                id: Uuid::from_u128(1),
                set_code: SetCode::new("FDN"),
                product_type: SealedProductType::Display,
                name: "Product 1".to_string(),
                tcgplayer_product_id: Some(10),
                cardmarket_product_id: Some(20),
                image_status: ProductImageStatus::Pending,
            }]
        );
    }

    #[tokio::test]
    async fn the_other_categories_are_excluded() {
        let references = refreshed(
            vec![
                product(1, "FDN", "booster_case", Some("play")),
                product(2, "FDN", "bundle_case", Some("default")),
                product(3, "FDN", "deck_box", Some("commander")),
                product(4, "FDN", "box_set", Some("secret_lair")),
                product(5, "FDN", "subset", Some("commander")),
                product(6, "FDN", "multiple_decks", Some("duel")),
                product(7, "FDN", "limited_aid_tool", Some("draft_set")),
                product(8, "FDN", "limited_aid_tool", None),
                product(9, "FDN", "kit", Some("deck_builders_toolkit")),
            ],
            &["FDN"],
        )
        .await;

        assert!(references.is_empty());
    }

    #[tokio::test]
    async fn a_product_of_a_set_the_platform_does_not_know_is_excluded() {
        let references = refreshed(
            vec![
                product(1, "FDN", "booster_pack", Some("play")),
                product(2, "ZZZ", "booster_pack", Some("play")),
                product(3, "AB", "booster_pack", Some("play")),
            ],
            &["FDN"],
        )
        .await;

        assert_eq!(references.len(), 1);
        assert_eq!(references[0].id, Uuid::from_u128(1));
    }

    #[tokio::test]
    async fn an_empty_product_list_is_an_error_and_leaves_the_stored_references_untouched() {
        let mut repository = MockProductReferenceRepository::new();
        repository.expect_synchronize().times(0);

        let result = RefreshProductReferencesService::new(
            Arc::new(caller_returning(Vec::new())),
            Arc::new(known_sets(&["FDN"])),
            Arc::new(repository),
            Arc::new(images_queued(0)),
        )
        .refresh_product_references()
        .await;

        assert!(matches!(
            result,
            Err(AppError::Infra(InfraError::CallError(_)))
        ));
    }

    #[tokio::test]
    async fn a_failure_of_mtgjson_leaves_the_stored_references_untouched() {
        let mut caller = MockMtgJsonCaller::new();
        caller.expect_get_sealed_products().returning(|| {
            Box::pin(async { Err(AppError::Infra(InfraError::CallError("503".to_string()))) })
        });
        let mut repository = MockProductReferenceRepository::new();
        repository.expect_synchronize().times(0);

        let result = RefreshProductReferencesService::new(
            Arc::new(caller),
            Arc::new(known_sets(&["FDN"])),
            Arc::new(repository),
            Arc::new(images_queued(0)),
        )
        .refresh_product_references()
        .await;

        assert!(result.is_err());
    }
}
