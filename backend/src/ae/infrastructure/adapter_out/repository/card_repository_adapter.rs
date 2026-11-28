use crate::application::error::{AppError, InfraError};
use crate::application::imported_card::ImportedCard;
use crate::application::repository::{CardImageLookup, CardRepository};
use crate::domain::card::{CardId, CollectionEntry};
use crate::domain::card_image::{CardImageSource, EnglishImage};
use crate::domain::catalog::CatalogCard;
use crate::domain::language_code::LanguageCode;
use crate::domain::user::User;
use crate::infrastructure::adapter_out::repository::entities::{
    CardIdEntity, CardImageLookupEntity, cardmarket_id_to_db,
};
use async_trait::async_trait;
use sqlx::{Pool, Postgres, QueryBuilder};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

pub struct CardRepositoryAdapter {
    pool: Pool<Postgres>,
}

impl CardRepositoryAdapter {
    pub fn new(pool: Pool<Postgres>) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl CardRepository for CardRepositoryAdapter {
    #[tracing::instrument(name = "card_repo.get_all_without_cardmarket_id", skip_all, fields(sentry.op = "db"))]
    async fn get_all_without_cardmarket_id(&self) -> Result<Vec<(CardId, uuid::Uuid)>, AppError> {
        Ok(sqlx::query_as!(
            CardIdEntity,
            "SELECT
                card.set_code,
                set_name.name as set_name,
                card.collector_number,
                card.language_code,
                card.scryfall_id
            FROM card
            JOIN set_name ON card.set_code = set_name.set_code
            WHERE card.cardmarket_id IS NULL"
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|e| {
            let scryfall_id = e.scryfall_id;
            CardId::try_from(e).map(|id| (id, scryfall_id))
        })
        .collect::<Result<Vec<_>, _>>()?)
    }

    #[tracing::instrument(name = "card_repo.get_all_without_image_source", skip_all, fields(sentry.op = "db"))]
    async fn get_all_without_image_source(
        &self,
    ) -> Result<Vec<(CardId, CardImageLookup)>, AppError> {
        Ok(sqlx::query_as!(
            CardImageLookupEntity,
            "SELECT set_code, collector_number, language_code, name, scryfall_id
            FROM card
            WHERE image_source IS NULL"
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(TryInto::try_into)
        .collect::<Result<Vec<_>, _>>()?)
    }

    #[tracing::instrument(name = "card_repo.get_all_in_fallback_or_pending", skip_all, fields(sentry.op = "db"))]
    async fn get_all_in_fallback_or_pending(
        &self,
    ) -> Result<Vec<(CardId, CardImageLookup)>, AppError> {
        Ok(sqlx::query_as!(
            CardImageLookupEntity,
            "SELECT set_code, collector_number, language_code, name, scryfall_id
            FROM card
            WHERE image_source IS DISTINCT FROM $1",
            CardImageSource::GathererLocalized.as_str()
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(TryInto::try_into)
        .collect::<Result<Vec<_>, _>>()?)
    }

    #[tracing::instrument(name = "card_repo.find_by_scryfall_id", skip_all, fields(sentry.op = "db"))]
    async fn find_by_scryfall_id(
        &self,
        scryfall_id: uuid::Uuid,
    ) -> Result<Option<Option<u32>>, AppError> {
        // Several rows can share a scryfall_id — the same printing in several languages. The
        // cardmarket_id is identical across languages, but the pick must still be deterministic:
        // prefer the French row when it exists.
        let record = sqlx::query!(
            r#"SELECT cardmarket_id
               FROM card
               WHERE scryfall_id = $1
               ORDER BY (language_code = 'FR') DESC, language_code
               LIMIT 1"#,
            scryfall_id
        )
        .fetch_optional(&self.pool)
        .await?;

        Ok(record.map(|r| r.cardmarket_id.map(|id| id as u32)))
    }

    #[tracing::instrument(name = "card_repo.save_all", skip_all, fields(sentry.op = "db"))]
    async fn save_all(&self, user: &User, cards: &[ImportedCard]) -> Result<(), AppError> {
        if cards.is_empty() {
            return Ok(());
        }

        let mut tx = self.pool.begin().await?;

        // A card can appear once per binder AND in both finishes (see `ImportedCard` dedup key
        // in `manabox_csv`, which keeps foil), so the same `CardId` (finish aside) may show up
        // several times here. `INSERT ... ON CONFLICT DO UPDATE` cannot affect the same row
        // twice in one statement, so the `card` table only gets the first occurrence of each
        // catalog id — the following are identical game data anyway (only the finish differs,
        // which the catalog does not track).
        let mut seen_card_ids = HashSet::with_capacity(cards.len());
        let distinct_cards: Vec<&ImportedCard> = cards
            .iter()
            .filter(|imported| seen_card_ids.insert(imported.card.id.card_id.clone()))
            .collect();

        let mut qb: QueryBuilder<Postgres> = QueryBuilder::new(
            "INSERT INTO card (set_code, collector_number, language_code, name, rarity, scryfall_id)",
        );
        qb.push_values(&distinct_cards, |mut b, imported| {
            let card = &imported.card;
            b.push_bind(card.id.card_id.impression.set_code.to_string())
                .push_bind(card.id.card_id.impression.collector_number.clone())
                .push_bind(card.id.card_id.language_code.to_string())
                .push_bind(card.name.clone())
                .push_bind(card.rarity_code.to_string())
                .push_bind(card.scryfall_id);
        });
        qb.push(
            "ON CONFLICT (set_code, collector_number, language_code)
             DO UPDATE SET name = EXCLUDED.name, rarity = EXCLUDED.rarity, scryfall_id = EXCLUDED.scryfall_id",
        );
        qb.build().execute(&mut *tx).await?;

        // The binders of the export are created, or reused by name: a reused binder keeps its
        // trade opening.
        let binder_names: Vec<String> = cards
            .iter()
            .filter_map(|imported| imported.binder_name.clone())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let binder_ids: HashMap<String, Uuid> = sqlx::query!(
            r#"INSERT INTO binder (user_id, name)
               SELECT $1, UNNEST($2::VARCHAR[])
               ON CONFLICT (user_id, name) DO UPDATE SET name = EXCLUDED.name
               RETURNING id, name"#,
            user.id.as_str(),
            &binder_names
        )
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .map(|row| (row.name, row.id))
        .collect();

        let mut qb: QueryBuilder<Postgres> = QueryBuilder::new(
            "INSERT INTO collection_entry
                (set_code, collector_number, language_code, foil, user_id, quantity, purchase_price, added_at, binder_id)",
        );
        qb.push_values(cards, |mut b, imported| {
            let card = &imported.card;
            let CollectionEntry::Mine {
                quantity,
                purchase_price,
                added_at,
                ..
            } = &card.collection_entry
            else {
                panic!("save_all() is only called for cards owned by the importing user");
            };
            b.push_bind(card.id.card_id.impression.set_code.to_string())
                .push_bind(card.id.card_id.impression.collector_number.clone())
                .push_bind(card.id.card_id.language_code.to_string())
                .push_bind(card.id.foil)
                .push_bind(user.id.as_str())
                .push_bind(*quantity as i32)
                .push_bind(purchase_price.map(|p| p as i32))
                .push_bind(*added_at)
                .push_bind(
                    imported
                        .binder_name
                        .as_ref()
                        .and_then(|name| binder_ids.get(name).copied()),
                );
        });
        qb.push(
            "ON CONFLICT (set_code, collector_number, language_code, foil, user_id, binder_id)
             DO UPDATE SET quantity = EXCLUDED.quantity, purchase_price = EXCLUDED.purchase_price, added_at = EXCLUDED.added_at",
        );
        qb.build().execute(&mut *tx).await?;

        tx.commit().await?;
        Ok(())
    }

    #[tracing::instrument(name = "card_repo.create_if_absent", skip_all, fields(sentry.op = "db"))]
    async fn create_if_absent(
        &self,
        id: &CardId,
        catalog_card: &CatalogCard,
    ) -> Result<bool, AppError> {
        let cardmarket_id = catalog_card
            .cardmarket_id
            .map(cardmarket_id_to_db)
            .transpose()?;
        let result = sqlx::query!(
            r#"INSERT INTO card (set_code, collector_number, language_code, name, rarity, scryfall_id, cardmarket_id)
               VALUES ($1, $2, $3, $4, $5, $6, $7)
               ON CONFLICT (set_code, collector_number, language_code) DO NOTHING"#,
            id.impression.set_code.to_string(),
            id.impression.collector_number,
            id.language_code.to_string(),
            catalog_card.name,
            catalog_card.rarity.to_string(),
            catalog_card.scryfall_id,
            cardmarket_id,
        )
        .execute(&self.pool)
        .await?;

        Ok(result.rows_affected() == 1)
    }

    #[tracing::instrument(name = "card_repo.update_cardmarket_id", skip_all, fields(sentry.op = "db"))]
    async fn update_cardmarket_id(
        &self,
        id: CardId,
        cardmarket_id: Option<u32>,
    ) -> Result<(), AppError> {
        sqlx::query!(
            r#"UPDATE card
                SET cardmarket_id = $1
                WHERE set_code = $2 AND collector_number = $3 AND language_code = $4;"#,
            cardmarket_id.map(|id| id as i32),
            id.impression.set_code.to_string(),
            id.impression.collector_number,
            id.language_code.to_string()
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    #[tracing::instrument(name = "card_repo.update_image_source", skip_all, fields(sentry.op = "db"))]
    async fn update_image_source(
        &self,
        id: CardId,
        source: CardImageSource,
        has_back: bool,
    ) -> Result<(), AppError> {
        sqlx::query!(
            r#"UPDATE card
                SET image_source = $1, image_has_back = $2
                WHERE set_code = $3 AND collector_number = $4 AND language_code = $5;"#,
            source.as_str(),
            has_back,
            id.impression.set_code.to_string(),
            id.impression.collector_number,
            id.language_code.to_string()
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    #[tracing::instrument(name = "card_repo.find_english_image", skip_all, fields(sentry.op = "db"))]
    async fn find_english_image(&self, id: &CardId) -> Result<Option<EnglishImage>, AppError> {
        // Every card using the English image records its origin; they are kept aligned, but the
        // worst one is taken so that a stale row fails safe: an image wrongly seen as Scryfall is
        // only tried again on Gatherer, one wrongly seen as Gatherer would never be.
        let row = sqlx::query!(
            r#"SELECT image_source AS "image_source!", image_has_back
               FROM card
               WHERE set_code = $1 AND collector_number = $2
                 AND image_source IS NOT NULL
                 AND (language_code = $3 OR image_source <> $4)
               ORDER BY image_source = $5 DESC, language_code
               LIMIT 1"#,
            id.impression.set_code.to_string(),
            id.impression.collector_number,
            LanguageCode::EN.to_string(),
            CardImageSource::GathererLocalized.as_str(),
            CardImageSource::Scryfall.as_str(),
        )
        .fetch_optional(&self.pool)
        .await?;

        row.map(|row| {
            let source = CardImageSource::from_stored(&row.image_source).ok_or_else(|| {
                InfraError::RepositoryError(format!("unknown image source {}", row.image_source))
            })?;
            Ok(EnglishImage {
                origin: source.origin(),
                has_back: row.image_has_back,
            })
        })
        .transpose()
    }

    #[tracing::instrument(name = "card_repo.record_english_image", skip_all, fields(sentry.op = "db"))]
    async fn record_english_image(&self, id: CardId, image: EnglishImage) -> Result<(), AppError> {
        // The card itself, plus every card already using the English image: the English card
        // whatever its source, and the other cards whose source is a fallback.
        sqlx::query!(
            r#"UPDATE card
                SET image_source   = CASE WHEN language_code = $1 THEN $2 ELSE $3 END,
                    image_has_back = $4
                WHERE set_code = $5 AND collector_number = $6
                  AND (language_code = $7
                       OR (image_source IS NOT NULL
                           AND (language_code = $1 OR image_source <> $8)));"#,
            LanguageCode::EN.to_string(),
            CardImageSource::of_english_image(&LanguageCode::EN, image.origin).as_str(),
            CardImageSource::of_fallback(image.origin).as_str(),
            image.has_back,
            id.impression.set_code.to_string(),
            id.impression.collector_number,
            id.language_code.to_string(),
            CardImageSource::GathererLocalized.as_str(),
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    #[tracing::instrument(name = "card_repo.delete_all", skip_all, fields(sentry.op = "db"))]
    async fn delete_all(&self, user: User) -> Result<(), AppError> {
        sqlx::query!(
            "DELETE FROM collection_entry WHERE user_id = $1",
            user.id.as_str()
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::card::Card;
    use crate::domain::card_image::ImageOrigin;
    use crate::domain::rarity_code::RarityCode;
    use crate::infrastructure::adapter_out::repository::common_repository_tests::{
        fetch_collection_entries, insert_card, insert_card_with_scryfall_id,
        insert_card_without_cardmarket_id, insert_collection_entry, insert_set, insert_user,
    };
    use chrono::Utc;
    use sqlx::PgPool;
    use uuid::Uuid;

    #[sqlx::test]
    async fn save_all_updates_existing_card(pool: PgPool) {
        insert_user(&pool, "test-user-id", "testuser").await;
        let repository = CardRepositoryAdapter::new(pool.clone());

        let card = Card::new(
            "FDN",
            "Foundations",
            "87",
            LanguageCode::FR,
            false,
            "Goblin Boarders",
            RarityCode::C,
            3,
            500,
        );
        repository
            .save_all(
                &User::for_testing(),
                &[ImportedCard {
                    card,
                    binder_name: None,
                }],
            )
            .await
            .unwrap();

        let updated_card = Card::new(
            "FDN",
            "Foundations",
            "87",
            LanguageCode::FR,
            false,
            "Goblin Boarders",
            RarityCode::C,
            5,
            1500,
        );
        repository
            .save_all(
                &User::for_testing(),
                &[ImportedCard {
                    card: updated_card,
                    binder_name: None,
                }],
            )
            .await
            .unwrap();

        let rows = fetch_collection_entries(&pool, "test-user-id").await;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].quantity, 5);
        assert_eq!(rows[0].purchase_price, Some(1500));
    }

    #[sqlx::test]
    async fn save_all_creates_distinct_rows_for_different_binder_names(pool: PgPool) {
        insert_user(&pool, "test-user-id", "testuser").await;
        let repository = CardRepositoryAdapter::new(pool.clone());

        let card = Card::new(
            "FDN",
            "Foundations",
            "87",
            LanguageCode::FR,
            false,
            "Goblin Boarders",
            RarityCode::C,
            2,
            100,
        );
        repository
            .save_all(
                &User::for_testing(),
                &[ImportedCard {
                    card: card.clone(),
                    binder_name: Some("Binder A".to_string()),
                }],
            )
            .await
            .unwrap();
        repository
            .save_all(
                &User::for_testing(),
                &[ImportedCard {
                    card,
                    binder_name: Some("Binder B".to_string()),
                }],
            )
            .await
            .unwrap();

        let rows = fetch_collection_entries(&pool, "test-user-id").await;
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].binder_name, Some("Binder A".to_string()));
        assert_eq!(rows[0].quantity, 2);
        assert_eq!(rows[1].binder_name, Some("Binder B".to_string()));
        assert_eq!(rows[1].quantity, 2);
    }

    #[sqlx::test]
    async fn save_all_creates_distinct_rows_for_named_and_null_binder(pool: PgPool) {
        insert_user(&pool, "test-user-id", "testuser").await;
        let repository = CardRepositoryAdapter::new(pool.clone());

        let card = Card::new(
            "FDN",
            "Foundations",
            "87",
            LanguageCode::FR,
            false,
            "Goblin Boarders",
            RarityCode::C,
            1,
            100,
        );
        repository
            .save_all(
                &User::for_testing(),
                &[ImportedCard {
                    card: card.clone(),
                    binder_name: Some("Binder A".to_string()),
                }],
            )
            .await
            .unwrap();
        repository
            .save_all(
                &User::for_testing(),
                &[ImportedCard {
                    card,
                    binder_name: None,
                }],
            )
            .await
            .unwrap();

        let rows = fetch_collection_entries(&pool, "test-user-id").await;
        assert_eq!(rows.len(), 2);
    }

    #[sqlx::test]
    async fn save_all_upserts_same_row_when_binder_name_is_null(pool: PgPool) {
        insert_user(&pool, "test-user-id", "testuser").await;
        let repository = CardRepositoryAdapter::new(pool.clone());

        let card = Card::new(
            "FDN",
            "Foundations",
            "87",
            LanguageCode::FR,
            false,
            "Goblin Boarders",
            RarityCode::C,
            1,
            100,
        );
        repository
            .save_all(
                &User::for_testing(),
                &[ImportedCard {
                    card: card.clone(),
                    binder_name: None,
                }],
            )
            .await
            .unwrap();
        repository
            .save_all(
                &User::for_testing(),
                &[ImportedCard {
                    card,
                    binder_name: None,
                }],
            )
            .await
            .unwrap();

        let rows = fetch_collection_entries(&pool, "test-user-id").await;
        assert_eq!(rows.len(), 1, "second save should upsert, not duplicate");
        assert_eq!(rows[0].quantity, 1);
    }

    #[sqlx::test]
    async fn delete_all_removes_all_cards(pool: PgPool) {
        insert_card_without_cardmarket_id(&pool, "FDN", "87", "FR", "Goblin Boarders").await;
        insert_card_without_cardmarket_id(&pool, "FDN", "12", "EN", "Goblin Boarders").await;
        insert_user(&pool, "test-user-id", "testuser").await;
        insert_collection_entry(
            &pool,
            "FDN",
            "87",
            "FR",
            false,
            "test-user-id",
            3,
            500,
            Utc::now(),
        )
        .await;
        insert_collection_entry(
            &pool,
            "FDN",
            "12",
            "EN",
            true,
            "test-user-id",
            2,
            1000,
            Utc::now(),
        )
        .await;

        let repository = CardRepositoryAdapter::new(pool.clone());
        repository.delete_all(User::for_testing()).await.unwrap();

        let rows = fetch_collection_entries(&pool, "test-user-id").await;
        assert!(
            rows.is_empty(),
            "all cards should be deleted from the database"
        );
    }

    #[sqlx::test]
    async fn get_all_without_cardmarket_id_returns_only_cards_without_cardmarket_id(pool: PgPool) {
        insert_card_without_cardmarket_id(&pool, "FDN", "87", "FR", "Goblin Boarders").await;
        insert_card(&pool, "FDN", "12", "EN", "Goblin Boarders", 123).await;
        insert_user(&pool, "test-user-id", "testuser").await;
        insert_collection_entry(
            &pool,
            "FDN",
            "87",
            "FR",
            false,
            "test-user-id",
            3,
            500,
            Utc::now(),
        )
        .await;
        insert_collection_entry(
            &pool,
            "FDN",
            "12",
            "EN",
            true,
            "test-user-id",
            2,
            1000,
            Utc::now(),
        )
        .await;

        let cards = CardRepositoryAdapter::new(pool)
            .get_all_without_cardmarket_id()
            .await
            .unwrap();

        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].0, CardId::new("FDN", "87", LanguageCode::FR));
    }

    #[sqlx::test]
    async fn get_all_without_image_source_returns_only_pending_cards(pool: PgPool) {
        let scryfall_id = Uuid::new_v4();
        insert_card_with_scryfall_id(
            &pool,
            "FDN",
            "87",
            "FR",
            "Goblin Boarders",
            scryfall_id,
            None,
        )
        .await;
        insert_card(&pool, "FDN", "12", "EN", "Goblin Boarders", 123).await;

        let repository = CardRepositoryAdapter::new(pool);
        repository
            .update_image_source(
                CardId::new("FDN", "12", LanguageCode::EN),
                CardImageSource::Scryfall,
                false,
            )
            .await
            .unwrap();

        let cards = repository.get_all_without_image_source().await.unwrap();

        assert_eq!(
            cards,
            vec![(
                CardId::new("FDN", "87", LanguageCode::FR),
                CardImageLookup {
                    name: "Goblin Boarders".to_string(),
                    scryfall_id,
                }
            )]
        );
    }

    #[sqlx::test]
    async fn get_all_in_fallback_or_pending_skips_only_localized_gatherer_images(pool: PgPool) {
        let repository = CardRepositoryAdapter::new(pool.clone());
        for (number, source) in [
            ("1", Some(CardImageSource::GathererLocalized)),
            ("2", Some(CardImageSource::GathererEn)),
            ("3", Some(CardImageSource::Scryfall)),
            ("4", None),
        ] {
            insert_card(&pool, "FDN", number, "FR", "Goblin Boarders", 123).await;
            if let Some(source) = source {
                repository
                    .update_image_source(CardId::new("FDN", number, LanguageCode::FR), source, true)
                    .await
                    .unwrap();
            }
        }

        let mut numbers: Vec<String> = repository
            .get_all_in_fallback_or_pending()
            .await
            .unwrap()
            .into_iter()
            .map(|(card_id, _)| card_id.impression.collector_number)
            .collect();
        numbers.sort();

        assert_eq!(numbers, vec!["2", "3", "4"]);
    }

    #[sqlx::test]
    async fn update_image_source_records_the_source_and_the_back(pool: PgPool) {
        insert_card(&pool, "FDN", "87", "FR", "Goblin Boarders", 123).await;
        let repository = CardRepositoryAdapter::new(pool.clone());

        repository
            .update_image_source(
                CardId::new("FDN", "87", LanguageCode::FR),
                CardImageSource::GathererEn,
                true,
            )
            .await
            .unwrap();

        let row = sqlx::query!("SELECT image_source, image_has_back FROM card")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(row.image_source.as_deref(), Some("gatherer_en"));
        assert!(row.image_has_back);
    }

    async fn image_sources(pool: &PgPool) -> Vec<(String, Option<String>, bool)> {
        sqlx::query!(
            "SELECT language_code, image_source, image_has_back FROM card ORDER BY language_code"
        )
        .fetch_all(pool)
        .await
        .unwrap()
        .into_iter()
        .map(|row| (row.language_code, row.image_source, row.image_has_back))
        .collect()
    }

    fn gatherer_image(has_back: bool) -> EnglishImage {
        EnglishImage {
            origin: ImageOrigin::Gatherer,
            has_back,
        }
    }

    #[sqlx::test]
    async fn find_english_image_is_none_when_no_card_uses_it(pool: PgPool) {
        insert_card(&pool, "FDN", "51", "EN", "Delver of Secrets", 1).await;
        insert_card(&pool, "FDN", "51", "FR", "Delver of Secrets", 1).await;
        let repository = CardRepositoryAdapter::new(pool);
        // The French card uses its own image, not the English one.
        repository
            .update_image_source(
                CardId::new("FDN", "51", LanguageCode::FR),
                CardImageSource::GathererLocalized,
                true,
            )
            .await
            .unwrap();

        let image = repository
            .find_english_image(&CardId::new("FDN", "51", LanguageCode::DE))
            .await
            .unwrap();

        assert_eq!(image, None);
    }

    #[sqlx::test]
    async fn find_english_image_reads_it_from_the_english_card(pool: PgPool) {
        insert_card(&pool, "FDN", "51", "EN", "Delver of Secrets", 1).await;
        let repository = CardRepositoryAdapter::new(pool);
        repository
            .update_image_source(
                CardId::new("FDN", "51", LanguageCode::EN),
                CardImageSource::GathererLocalized,
                true,
            )
            .await
            .unwrap();

        let image = repository
            .find_english_image(&CardId::new("FDN", "51", LanguageCode::FR))
            .await
            .unwrap();

        assert_eq!(image, Some(gatherer_image(true)));
    }

    #[sqlx::test]
    async fn find_english_image_takes_the_worst_origin_when_cards_disagree(pool: PgPool) {
        insert_card(&pool, "FDN", "51", "EN", "Delver of Secrets", 1).await;
        insert_card(&pool, "FDN", "51", "DE", "Delver of Secrets", 1).await;
        let repository = CardRepositoryAdapter::new(pool);
        // Out of sync on purpose: EN says Gatherer, DE says Scryfall.
        repository
            .update_image_source(
                CardId::new("FDN", "51", LanguageCode::EN),
                CardImageSource::GathererLocalized,
                false,
            )
            .await
            .unwrap();
        repository
            .update_image_source(
                CardId::new("FDN", "51", LanguageCode::DE),
                CardImageSource::Scryfall,
                false,
            )
            .await
            .unwrap();

        let image = repository
            .find_english_image(&CardId::new("FDN", "51", LanguageCode::FR))
            .await
            .unwrap();

        assert_eq!(image.map(|image| image.origin), Some(ImageOrigin::Scryfall));
    }

    #[sqlx::test]
    async fn find_english_image_reads_it_from_a_card_in_fallback(pool: PgPool) {
        insert_card(&pool, "FDN", "51", "DE", "Delver of Secrets", 1).await;
        let repository = CardRepositoryAdapter::new(pool);
        repository
            .record_english_image(
                CardId::new("FDN", "51", LanguageCode::DE),
                EnglishImage {
                    origin: ImageOrigin::Scryfall,
                    has_back: false,
                },
            )
            .await
            .unwrap();

        let image = repository
            .find_english_image(&CardId::new("FDN", "51", LanguageCode::FR))
            .await
            .unwrap();

        assert_eq!(
            image,
            Some(EnglishImage {
                origin: ImageOrigin::Scryfall,
                has_back: false,
            })
        );
    }

    #[sqlx::test]
    async fn record_english_image_aligns_every_card_using_it(pool: PgPool) {
        for language in ["DE", "EN", "FR", "IT", "JA"] {
            insert_card(&pool, "FDN", "51", language, "Delver of Secrets", 1).await;
        }
        insert_card(&pool, "FDN", "52", "SP", "Other card", 1).await;
        let repository = CardRepositoryAdapter::new(pool.clone());
        let scryfall = EnglishImage {
            origin: ImageOrigin::Scryfall,
            has_back: false,
        };
        // EN and DE use the English image from Scryfall; IT has its own; JA is pending.
        repository
            .record_english_image(CardId::new("FDN", "51", LanguageCode::EN), scryfall)
            .await
            .unwrap();
        repository
            .record_english_image(CardId::new("FDN", "51", LanguageCode::DE), scryfall)
            .await
            .unwrap();
        repository
            .update_image_source(
                CardId::new("FDN", "51", LanguageCode::IT),
                CardImageSource::GathererLocalized,
                false,
            )
            .await
            .unwrap();

        // FR finds a better English image on Gatherer.
        repository
            .record_english_image(
                CardId::new("FDN", "51", LanguageCode::FR),
                gatherer_image(true),
            )
            .await
            .unwrap();

        assert_eq!(
            image_sources(&pool).await,
            vec![
                ("DE".to_string(), Some("gatherer_en".to_string()), true),
                (
                    "EN".to_string(),
                    Some("gatherer_localized".to_string()),
                    true
                ),
                ("FR".to_string(), Some("gatherer_en".to_string()), true),
                (
                    "IT".to_string(),
                    Some("gatherer_localized".to_string()),
                    false
                ),
                ("JA".to_string(), None, false),
                ("SP".to_string(), None, false),
            ]
        );
    }

    #[sqlx::test]
    async fn find_by_scryfall_id_returns_cardmarket_id_when_present(pool: PgPool) {
        let scryfall_id = Uuid::new_v4();
        insert_card_with_scryfall_id(
            &pool,
            "FDN",
            "87",
            "FR",
            "Goblin Boarders",
            scryfall_id,
            Some(123),
        )
        .await;

        let result = CardRepositoryAdapter::new(pool)
            .find_by_scryfall_id(scryfall_id)
            .await
            .unwrap();

        assert_eq!(result, Some(Some(123)));
    }

    #[sqlx::test]
    async fn find_by_scryfall_id_returns_none_cardmarket_id_when_not_linked(pool: PgPool) {
        let scryfall_id = Uuid::new_v4();
        insert_card_with_scryfall_id(
            &pool,
            "FDN",
            "87",
            "FR",
            "Goblin Boarders",
            scryfall_id,
            None,
        )
        .await;

        let result = CardRepositoryAdapter::new(pool)
            .find_by_scryfall_id(scryfall_id)
            .await
            .unwrap();

        assert_eq!(result, Some(None));
    }

    #[sqlx::test]
    async fn find_by_scryfall_id_is_deterministic_across_languages(pool: PgPool) {
        // Several rows (one per language) can share a scryfall_id — a printing's normal and
        // foil copies, in every language, all point to the same Scryfall card. The pick must
        // not depend on insertion or scan order.
        let scryfall_id = Uuid::new_v4();
        insert_card_with_scryfall_id(
            &pool,
            "FDN",
            "87",
            "EN",
            "Goblin Boarders",
            scryfall_id,
            Some(999),
        )
        .await;
        insert_card_with_scryfall_id(
            &pool,
            "FDN",
            "87",
            "FR",
            "Goblin Boarders",
            scryfall_id,
            Some(123),
        )
        .await;
        insert_card_with_scryfall_id(
            &pool,
            "FDN",
            "87",
            "DE",
            "Goblin Boarders",
            scryfall_id,
            Some(999),
        )
        .await;

        let result = CardRepositoryAdapter::new(pool)
            .find_by_scryfall_id(scryfall_id)
            .await
            .unwrap();

        assert_eq!(
            result,
            Some(Some(123)),
            "the French row must be preferred when it exists"
        );
    }

    #[sqlx::test]
    async fn find_by_scryfall_id_returns_none_when_card_unknown(pool: PgPool) {
        let result = CardRepositoryAdapter::new(pool)
            .find_by_scryfall_id(Uuid::new_v4())
            .await
            .unwrap();

        assert_eq!(result, None);
    }

    fn imported_card(
        collector_number: &str,
        quantity: u8,
        purchase_price: u32,
        binder_name: Option<&str>,
    ) -> ImportedCard {
        imported_card_with_foil(
            collector_number,
            false,
            quantity,
            purchase_price,
            binder_name,
        )
    }

    fn imported_card_with_foil(
        collector_number: &str,
        foil: bool,
        quantity: u8,
        purchase_price: u32,
        binder_name: Option<&str>,
    ) -> ImportedCard {
        ImportedCard {
            card: Card::new(
                "FDN",
                "Foundations",
                collector_number,
                LanguageCode::FR,
                foil,
                "Goblin Boarders",
                RarityCode::C,
                quantity,
                purchase_price,
            ),
            binder_name: binder_name.map(str::to_string),
        }
    }

    #[sqlx::test]
    async fn save_all_does_not_conflict_when_the_same_card_appears_in_both_finishes(pool: PgPool) {
        // Regression test for the `ON CONFLICT DO UPDATE` violation that `save_all`'s catalog
        // dedup key must avoid: a normal and a foil row of the same card in the same import
        // must not be inserted twice for the same `card` primary key in one statement.
        insert_user(&pool, "test-user-id", "testuser").await;
        let repository = CardRepositoryAdapter::new(pool.clone());

        let cards = vec![
            imported_card_with_foil("87", false, 3, 800, Some("bulk")),
            imported_card_with_foil("87", true, 1, 1500, Some("bulk")),
        ];

        repository
            .save_all(&User::for_testing(), &cards)
            .await
            .unwrap();

        let card_rows = sqlx::query!("SELECT collector_number FROM card WHERE set_code = 'FDN'")
            .fetch_all(&pool)
            .await
            .unwrap();
        assert_eq!(
            card_rows.len(),
            1,
            "one card row for the shared catalog identity"
        );

        let entries = fetch_collection_entries(&pool, "test-user-id").await;
        assert_eq!(
            entries.len(),
            2,
            "one collection_entry row per finish, not summed into one"
        );
    }

    #[sqlx::test]
    async fn save_all_does_not_error_when_the_same_card_appears_in_two_binders(pool: PgPool) {
        insert_user(&pool, "test-user-id", "testuser").await;
        let repository = CardRepositoryAdapter::new(pool.clone());

        let cards = vec![
            imported_card("87", 3, 800, Some("bulk")),
            imported_card("87", 1, 800, Some("deck")),
        ];

        repository
            .save_all(&User::for_testing(), &cards)
            .await
            .unwrap();

        let card_rows = sqlx::query!("SELECT collector_number FROM card WHERE set_code = 'FDN'")
            .fetch_all(&pool)
            .await
            .unwrap();
        assert_eq!(card_rows.len(), 1, "one card row for the shared CardId");

        let entries = fetch_collection_entries(&pool, "test-user-id").await;
        assert_eq!(entries.len(), 2, "one collection_entry row per binder");
    }

    #[sqlx::test]
    async fn save_all_upserts_quantity_and_price_like_save(pool: PgPool) {
        insert_user(&pool, "test-user-id", "testuser").await;
        let repository = CardRepositoryAdapter::new(pool.clone());

        repository
            .save_all(&User::for_testing(), &[imported_card("87", 3, 500, None)])
            .await
            .unwrap();
        repository
            .save_all(&User::for_testing(), &[imported_card("87", 5, 1500, None)])
            .await
            .unwrap();

        let entries = fetch_collection_entries(&pool, "test-user-id").await;
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].quantity, 5);
        assert_eq!(entries[0].purchase_price, Some(1500));
    }

    #[sqlx::test]
    async fn save_all_stores_an_absent_purchase_price_as_null(pool: PgPool) {
        insert_user(&pool, "test-user-id", "testuser").await;
        let repository = CardRepositoryAdapter::new(pool.clone());
        let mut without_price = imported_card("87", 3, 0, None);
        if let CollectionEntry::Mine { purchase_price, .. } =
            &mut without_price.card.collection_entry
        {
            *purchase_price = None;
        }

        repository
            .save_all(
                &User::for_testing(),
                &[without_price, imported_card("88", 2, 0, None)],
            )
            .await
            .unwrap();

        let entries = fetch_collection_entries(&pool, "test-user-id").await;
        assert_eq!(entries.len(), 2);
        let price_of = |quantity: i32| {
            entries
                .iter()
                .find(|e| e.quantity == quantity)
                .unwrap()
                .purchase_price
        };
        assert_eq!(price_of(3), None);
        assert_eq!(price_of(2), Some(0), "an explicit 0 is kept as is");
    }

    #[sqlx::test]
    async fn save_all_does_nothing_for_an_empty_slice(pool: PgPool) {
        let repository = CardRepositoryAdapter::new(pool);
        repository
            .save_all(&User::for_testing(), &[])
            .await
            .unwrap();
    }

    fn catalog_card(cardmarket_id: Option<u32>) -> crate::domain::catalog::CatalogCard {
        crate::domain::catalog::CatalogCard {
            impression: crate::domain::card::ImpressionId::new("MKM", "12"),
            rarity: RarityCode::M,
            name: "English Name".to_string(),
            french_name: Some("Nom français".to_string()),
            scryfall_id: Uuid::from_u128(5),
            cardmarket_id,
            image_url: None,
        }
    }

    async fn fetch_card(
        pool: &PgPool,
        language: &str,
    ) -> Vec<(String, String, Uuid, Option<i32>, Option<String>)> {
        sqlx::query_as(
            "SELECT name, rarity, scryfall_id, cardmarket_id, image_source
             FROM card WHERE set_code = 'MKM' AND collector_number = '12' AND language_code = $1",
        )
        .bind(language)
        .fetch_all(pool)
        .await
        .unwrap()
    }

    #[sqlx::test]
    async fn create_if_absent_creates_the_card_from_the_catalog_card(pool: PgPool) {
        insert_set(&pool, "MKM").await;
        let repository = CardRepositoryAdapter::new(pool.clone());

        let created = repository
            .create_if_absent(
                &CardId::new("MKM", "12", LanguageCode::JA),
                &catalog_card(Some(77)),
            )
            .await
            .unwrap();

        assert!(created);
        assert_eq!(
            fetch_card(&pool, &LanguageCode::JA.to_string()).await,
            vec![(
                "English Name".to_string(),
                "M".to_string(),
                Uuid::from_u128(5),
                Some(77),
                None
            )],
            "English name, and the image still pending"
        );
    }

    #[sqlx::test]
    async fn create_if_absent_leaves_an_existing_card_untouched(pool: PgPool) {
        insert_set(&pool, "MKM").await;
        let repository = CardRepositoryAdapter::new(pool.clone());
        let id = CardId::new("MKM", "12", LanguageCode::FR);
        insert_card(&pool, "MKM", "12", &LanguageCode::FR.to_string(), "Old", 3).await;

        let created = repository
            .create_if_absent(&id, &catalog_card(Some(77)))
            .await
            .unwrap();

        assert!(!created);
        let rows = fetch_card(&pool, &LanguageCode::FR.to_string()).await;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].0, "Old");
        assert_eq!(rows[0].3, Some(3));
    }

    #[sqlx::test]
    async fn create_if_absent_without_cardmarket_id_leaves_it_empty(pool: PgPool) {
        insert_set(&pool, "MKM").await;
        let repository = CardRepositoryAdapter::new(pool.clone());

        repository
            .create_if_absent(
                &CardId::new("MKM", "12", LanguageCode::EN),
                &catalog_card(None),
            )
            .await
            .unwrap();

        let rows = fetch_card(&pool, &LanguageCode::EN.to_string()).await;
        assert_eq!(rows[0].3, None);
    }

    #[sqlx::test]
    async fn reimport_keeps_the_opening_of_a_kept_binder_and_drops_an_absent_one(pool: PgPool) {
        use crate::application::repository::TradingBinderRepository;
        use crate::infrastructure::adapter_out::repository::trading_binders_repository_adapter::TradingBindersRepositoryAdapter;

        insert_user(&pool, "test-user-id", "testuser").await;
        let user = User::for_testing();
        let repository = CardRepositoryAdapter::new(pool.clone());
        let trading_binders = TradingBindersRepositoryAdapter::new(pool.clone());
        repository
            .save_all(
                &user,
                &[
                    imported_card("1", 1, 100, Some("Kept")),
                    imported_card("2", 1, 100, Some("Gone")),
                ],
            )
            .await
            .unwrap();
        trading_binders.add(&user.id, "Kept").await.unwrap();
        trading_binders.add(&user.id, "Gone").await.unwrap();

        repository.delete_all(user.clone()).await.unwrap();
        repository
            .save_all(&user, &[imported_card("3", 2, 100, Some("Kept"))])
            .await
            .unwrap();
        trading_binders.purge_missing(&user.id).await.unwrap();

        assert_eq!(
            trading_binders.list(&user.id).await.unwrap(),
            vec!["Kept".to_string()]
        );
        assert!(
            !trading_binders
                .binder_exists(&user.id, "Gone")
                .await
                .unwrap()
        );
        let rows = fetch_collection_entries(&pool, "test-user-id").await;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].binder_name.as_deref(), Some("Kept"));
    }
}
