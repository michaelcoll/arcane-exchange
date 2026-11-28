use crate::application::error::AppError;
use crate::application::repository::ProductReferenceRepository;
use crate::domain::product_reference::ProductReference;
use crate::domain::purchase::SealedProductType;
use crate::domain::set_name::SetCode;
use crate::infrastructure::adapter_out::repository::repository_error;
use async_trait::async_trait;
use sqlx::{Pool, Postgres, QueryBuilder};
use uuid::Uuid;

pub struct ProductReferenceRepositoryAdapter {
    pool: Pool<Postgres>,
}

impl ProductReferenceRepositoryAdapter {
    pub fn new(pool: Pool<Postgres>) -> Self {
        Self { pool }
    }
}

fn external_id_to_db(id: Option<u32>) -> Result<Option<i32>, AppError> {
    id.map(|id| i32::try_from(id).map_err(repository_error))
        .transpose()
}

fn external_id_from_db(id: Option<i32>) -> Result<Option<u32>, AppError> {
    id.map(|id| u32::try_from(id).map_err(repository_error))
        .transpose()
}

#[async_trait]
impl ProductReferenceRepository for ProductReferenceRepositoryAdapter {
    #[tracing::instrument(name = "product_reference_repo.synchronize", skip_all, fields(sentry.op = "db"))]
    async fn synchronize(&self, references: &[ProductReference]) -> Result<(), AppError> {
        let mut tx = self.pool.begin().await?;

        // Postgres caps a statement at 65535 bind parameters: write the references by chunks.
        for chunk in references.chunks(5_000) {
            let mut qb: QueryBuilder<Postgres> = QueryBuilder::new(
                "INSERT INTO product_reference
                    (id, set_code, product_type, name, tcgplayer_product_id, cardmarket_product_id)",
            );
            let mut rows = Vec::with_capacity(chunk.len());
            for reference in chunk {
                rows.push((
                    external_id_to_db(reference.tcgplayer_product_id)?,
                    external_id_to_db(reference.cardmarket_product_id)?,
                ));
            }
            qb.push_values(chunk.iter().zip(rows), |mut b, (reference, (tcg, mcm))| {
                b.push_bind(reference.id)
                    .push_bind(reference.set_code.to_string())
                    .push_bind(reference.product_type.as_str())
                    .push_bind(reference.name.clone())
                    .push_bind(tcg)
                    .push_bind(mcm);
            });
            qb.push(
                " ON CONFLICT (id) DO UPDATE SET
                    set_code = EXCLUDED.set_code,
                    product_type = EXCLUDED.product_type,
                    name = EXCLUDED.name,
                    tcgplayer_product_id = EXCLUDED.tcgplayer_product_id,
                    cardmarket_product_id = EXCLUDED.cardmarket_product_id,
                    removed = FALSE",
            );
            qb.build().execute(&mut *tx).await?;
        }

        let kept: Vec<Uuid> = references.iter().map(|reference| reference.id).collect();
        sqlx::query!(
            "DELETE FROM product_reference pr
            WHERE pr.id <> ALL($1)
              AND NOT EXISTS (SELECT 1 FROM purchase p WHERE p.product_reference_id = pr.id)",
            &kept
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query!(
            "UPDATE product_reference SET removed = TRUE WHERE id <> ALL($1)",
            &kept
        )
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(())
    }

    #[tracing::instrument(name = "product_reference_repo.find_by_set", skip_all, fields(sentry.op = "db"))]
    async fn find_by_set(&self, set_code: &SetCode) -> Result<Vec<ProductReference>, AppError> {
        let rows = sqlx::query!(
            "SELECT id, set_code, product_type, name, tcgplayer_product_id, cardmarket_product_id
            FROM product_reference
            WHERE set_code = $1 AND NOT removed
            ORDER BY product_type, name, id",
            set_code.to_string()
        )
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter()
            .map(|row| {
                reference_from_db(
                    row.id,
                    row.set_code,
                    &row.product_type,
                    row.name,
                    row.tcgplayer_product_id,
                    row.cardmarket_product_id,
                )
            })
            .collect()
    }

    #[tracing::instrument(name = "product_reference_repo.find", skip_all, fields(sentry.op = "db"))]
    async fn find(&self, id: Uuid) -> Result<Option<ProductReference>, AppError> {
        sqlx::query!(
            "SELECT id, set_code, product_type, name, tcgplayer_product_id, cardmarket_product_id
            FROM product_reference
            WHERE id = $1 AND NOT removed",
            id
        )
        .fetch_optional(&self.pool)
        .await?
        .map(|row| {
            reference_from_db(
                row.id,
                row.set_code,
                &row.product_type,
                row.name,
                row.tcgplayer_product_id,
                row.cardmarket_product_id,
            )
        })
        .transpose()
    }
}

fn reference_from_db(
    id: Uuid,
    set_code: String,
    product_type: &str,
    name: String,
    tcgplayer_product_id: Option<i32>,
    cardmarket_product_id: Option<i32>,
) -> Result<ProductReference, AppError> {
    Ok(ProductReference {
        id,
        set_code: SetCode::try_new(set_code)?,
        product_type: SealedProductType::from_str_opt(product_type)
            .ok_or_else(|| repository_error(format!("unknown product type {product_type}")))?,
        name,
        tcgplayer_product_id: external_id_from_db(tcgplayer_product_id)?,
        cardmarket_product_id: external_id_from_db(cardmarket_product_id)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::adapter_out::repository::common_repository_tests::{
        insert_set, insert_user,
    };
    use sqlx::PgPool;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn reference(
        n: u128,
        set_code: &str,
        product_type: SealedProductType,
        name: &str,
    ) -> ProductReference {
        ProductReference {
            id: id(n),
            set_code: SetCode::new(set_code),
            product_type,
            name: name.to_string(),
            tcgplayer_product_id: Some(1000 + n as u32),
            cardmarket_product_id: None,
        }
    }

    async fn link_purchase(pool: &PgPool, reference_id: Uuid) {
        insert_user(pool, "u1", "alice").await;
        sqlx::query(
            "INSERT INTO purchase (user_id, kind, amount_cents, purchased_on, product_type, set_code, product_reference_id)
             VALUES ('u1', 'sealed_product', 100, '2026-01-01', 'DISPLAY', 'FDN', $1)",
        )
        .bind(reference_id)
        .execute(pool)
        .await
        .unwrap();
    }

    async fn is_removed(pool: &PgPool, reference_id: Uuid) -> Option<bool> {
        sqlx::query_scalar("SELECT removed FROM product_reference WHERE id = $1")
            .bind(reference_id)
            .fetch_optional(pool)
            .await
            .unwrap()
    }

    #[sqlx::test]
    async fn a_synchronized_reference_is_read_back_with_its_identity_and_external_ids(
        pool: PgPool,
    ) {
        let repository = ProductReferenceRepositoryAdapter::new(pool);
        let stored = ProductReference {
            cardmarket_product_id: Some(777),
            ..reference(
                1,
                "FDN",
                SealedProductType::Display,
                "Foundations Play Booster Display",
            )
        };

        repository
            .synchronize(std::slice::from_ref(&stored))
            .await
            .unwrap();

        assert_eq!(
            repository.find_by_set(&SetCode::new("FDN")).await.unwrap(),
            vec![stored]
        );
    }

    #[sqlx::test]
    async fn find_by_set_keeps_to_the_set_and_orders_by_type_then_name(pool: PgPool) {
        insert_set(&pool, "DSK").await;
        let repository = ProductReferenceRepositoryAdapter::new(pool);
        repository
            .synchronize(&[
                reference(1, "FDN", SealedProductType::Display, "B display"),
                reference(2, "FDN", SealedProductType::Booster, "Z booster"),
                reference(3, "FDN", SealedProductType::Booster, "A booster"),
                reference(4, "DSK", SealedProductType::Booster, "Other set"),
            ])
            .await
            .unwrap();

        let names: Vec<String> = repository
            .find_by_set(&SetCode::new("FDN"))
            .await
            .unwrap()
            .into_iter()
            .map(|reference| reference.name)
            .collect();

        assert_eq!(names, vec!["A booster", "Z booster", "B display"]);
    }

    #[sqlx::test]
    async fn find_returns_a_selectable_reference_and_none_for_an_unknown_or_removed_one(
        pool: PgPool,
    ) {
        let repository = ProductReferenceRepositoryAdapter::new(pool.clone());
        let linked = reference(1, "FDN", SealedProductType::Display, "Linked");
        repository
            .synchronize(std::slice::from_ref(&linked))
            .await
            .unwrap();

        assert_eq!(repository.find(id(1)).await.unwrap(), Some(linked));
        assert_eq!(repository.find(id(2)).await.unwrap(), None);

        link_purchase(&pool, id(1)).await;
        repository.synchronize(&[]).await.unwrap();
        assert_eq!(repository.find(id(1)).await.unwrap(), None);
    }

    #[sqlx::test]
    async fn synchronizing_again_updates_the_reference(pool: PgPool) {
        let repository = ProductReferenceRepositoryAdapter::new(pool);
        repository
            .synchronize(&[reference(1, "FDN", SealedProductType::Booster, "Old name")])
            .await
            .unwrap();

        repository
            .synchronize(&[reference(1, "FDN", SealedProductType::Booster, "New name")])
            .await
            .unwrap();

        let found = repository.find_by_set(&SetCode::new("FDN")).await.unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "New name");
    }

    #[sqlx::test]
    async fn a_reference_gone_from_the_source_is_deleted_when_no_purchase_is_linked(pool: PgPool) {
        let repository = ProductReferenceRepositoryAdapter::new(pool.clone());
        repository
            .synchronize(&[
                reference(1, "FDN", SealedProductType::Booster, "Kept"),
                reference(2, "FDN", SealedProductType::Booster, "Gone"),
            ])
            .await
            .unwrap();

        repository
            .synchronize(&[reference(1, "FDN", SealedProductType::Booster, "Kept")])
            .await
            .unwrap();

        assert_eq!(is_removed(&pool, id(2)).await, None);
        assert_eq!(is_removed(&pool, id(1)).await, Some(false));
    }

    #[sqlx::test]
    async fn a_linked_reference_gone_from_the_source_is_marked_removed_and_leaves_the_selector(
        pool: PgPool,
    ) {
        let repository = ProductReferenceRepositoryAdapter::new(pool.clone());
        repository
            .synchronize(&[reference(1, "FDN", SealedProductType::Display, "Linked")])
            .await
            .unwrap();
        link_purchase(&pool, id(1)).await;

        repository.synchronize(&[]).await.unwrap();

        assert_eq!(is_removed(&pool, id(1)).await, Some(true));
        assert!(
            repository
                .find_by_set(&SetCode::new("FDN"))
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[sqlx::test]
    async fn a_removed_reference_that_comes_back_is_selectable_again(pool: PgPool) {
        let repository = ProductReferenceRepositoryAdapter::new(pool.clone());
        let linked = reference(1, "FDN", SealedProductType::Display, "Linked");
        repository
            .synchronize(std::slice::from_ref(&linked))
            .await
            .unwrap();
        link_purchase(&pool, id(1)).await;
        repository.synchronize(&[]).await.unwrap();

        repository
            .synchronize(std::slice::from_ref(&linked))
            .await
            .unwrap();

        assert_eq!(is_removed(&pool, id(1)).await, Some(false));
        assert_eq!(
            repository.find_by_set(&SetCode::new("FDN")).await.unwrap(),
            vec![linked]
        );
    }
}
