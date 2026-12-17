use crate::application::error::{AppError, InfraError};
use crate::application::repository::CardPricesViewRepository;
use crate::domain::card::{Card, CardId, CollectionEntry};
use crate::domain::card_offer::{CardOfferSortField, CardOffersQuery};
use crate::domain::collection::{BinderFilter, CollectionQuery};
use crate::domain::pagination::{Paginated, Pagination};
use crate::domain::rarity_code::RarityCode;
use crate::domain::user::UserId;
use crate::infrastructure::adapter_out::repository::entities::{
    CardOfferEntity, CardWithPriceEntity,
};
use crate::infrastructure::adapter_out::repository::{add, repository_error};
use async_trait::async_trait;
use sqlx::postgres::PgArguments;
use sqlx::{AssertSqlSafe, Pool, Postgres, query_as_with, query_scalar_with};

/// The filters of a collection listing (text, rarity, sets, price range), as SQL over
/// `mv_card_prices cp`.
struct Filters<'a> {
    search_query: Option<&'a str>,
    rarity: &'a [RarityCode],
    sets: &'a [String],
    binder: &'a BinderFilter,
    price_min: Option<u32>,
    price_max: Option<u32>,
}

impl<'a> Filters<'a> {
    fn of(query: &'a CollectionQuery) -> Self {
        Self {
            search_query: query.search_query.as_deref(),
            rarity: &query.rarity,
            sets: &query.sets,
            binder: &query.binder,
            price_min: query.price_min,
            price_max: query.price_max,
        }
    }

    /// Appends the filters' values to `args` and returns the matching `AND ...` clause and
    /// `ORDER BY` prefix. Each placeholder is numbered after the value it was just bound to, so
    /// the clause and the binds can never drift apart, whatever was bound before.
    fn bind(&self, args: &mut PgArguments) -> Result<(String, String), AppError> {
        let mut conditions = Vec::new();
        let mut order_prefix = String::new();

        if let Some(q) = self.search_query {
            let idx = add(args, q)?;
            conditions.push(format!(
                "(cp.name ILIKE '%' || ${idx} || '%' OR ${idx} <% cp.name)"
            ));
            order_prefix = format!("word_similarity(${idx}, cp.name) DESC,");
        }
        if !self.rarity.is_empty() {
            let rarity: Vec<String> = self.rarity.iter().map(ToString::to_string).collect();
            let idx = add(args, rarity)?;
            conditions.push(format!("cp.rarity = ANY(${idx})"));
        }
        if !self.sets.is_empty() {
            let idx = add(args, self.sets)?;
            conditions.push(format!("cp.set_code = ANY(${idx})"));
        }
        if !self.binder.is_empty() {
            let mut alternatives = Vec::new();
            if !self.binder.binders.is_empty() {
                let ids: Vec<uuid::Uuid> = self.binder.binders.iter().map(|b| b.0).collect();
                let idx = add(args, ids)?;
                alternatives.push(format!("cp.binder_id = ANY(${idx})"));
            }
            if self.binder.without_binder {
                alternatives.push("cp.binder_id IS NULL".to_string());
            }
            conditions.push(format!("({})", alternatives.join(" OR ")));
        }
        if let Some(v) = self.price_min {
            let idx = add(args, i64::from(v))?;
            conditions.push(format!("cp.trend >= ${idx}"));
        }
        if let Some(v) = self.price_max {
            let idx = add(args, i64::from(v))?;
            conditions.push(format!("cp.trend <= ${idx}"));
        }

        let filter_clause = if conditions.is_empty() {
            String::new()
        } else {
            format!("AND {}", conditions.join(" AND "))
        };

        Ok((filter_clause, order_prefix))
    }
}

pub struct CardPricesViewRepositoryAdapter {
    pool: Pool<Postgres>,
}

impl CardPricesViewRepositoryAdapter {
    pub fn new(pool: Pool<Postgres>) -> Self {
        Self { pool }
    }

    /// Refreshes `views` in order. Each one is attempted even if an earlier one fails, and each
    /// failure is logged; the first failure is returned.
    async fn refresh_views(&self, views: &[&str]) -> Result<(), AppError> {
        let mut first_error = None;
        for view in views {
            let sql = format!("REFRESH MATERIALIZED VIEW CONCURRENTLY {view}");
            if let Err(e) = sqlx::query(AssertSqlSafe(sql)).execute(&self.pool).await {
                tracing::error!("failed to refresh {view}: {e}");
                first_error.get_or_insert(AppError::from(e));
            }
        }
        first_error.map_or(Ok(()), Err)
    }

    /// The private "my collection" view: filtered to `user_id`, with the real
    /// `purchase_price` and `added_at`, and never restricted by visibility, binders or rarity
    /// filters.
    async fn fetch_paginated(
        &self,
        user_id: &UserId,
        query: CollectionQuery,
    ) -> Result<Paginated<Card>, AppError> {
        let filters = Filters::of(&query);

        // `$1` is the user: `WHERE cp.user_id = $1` below relies on it.
        let mut args = PgArguments::default();
        let mut count_args = PgArguments::default();
        add(&mut args, user_id.as_str())?;
        add(&mut count_args, user_id.as_str())?;
        let limit_idx = add(&mut args, i64::from(query.pagination.limit()))?;
        let offset_idx = add(&mut args, i64::from(query.pagination.offset()))?;
        let (filter_clause, order_prefix) = filters.bind(&mut args)?;
        let (count_filter_clause, _) = filters.bind(&mut count_args)?;

        let sort_expr = query.sort_by.to_string();

        // `mv_card_prices` holds a row per binder: `cp` sums them back into one row per card,
        // after the filters, so that quantities and prices only cover the rows kept.
        let sql = format!(
            r#"WITH cp AS (
                 SELECT cp.set_code, cp.collector_number, cp.language_code, cp.foil, cp.user_id,
                        cp.name, cp.rarity, cp.scryfall_id, cp.low, cp.trend, cp.avg,
                        LEAST(SUM(cp.quantity), 255)::integer AS quantity,
                        (SUM(cp.purchase_total)::bigint / NULLIF(SUM(cp.priced_quantity), 0)::bigint)::integer
                            AS purchase_price,
                        MIN(cp.added_at) AS added_at
                 FROM mv_card_prices cp
                 WHERE cp.user_id = $1
                 {filter_clause}
                 GROUP BY cp.set_code, cp.collector_number, cp.language_code, cp.foil, cp.user_id,
                          cp.name, cp.rarity, cp.scryfall_id, cp.low, cp.trend, cp.avg
               )
               SELECT
                 cp.set_code,
                 sn.name AS set_name,
                 cp.collector_number,
                 cp.language_code,
                 cp.foil,
                 cp.name,
                 cp.rarity,
                 cp.scryfall_id,
                 c.image_source,
                 c.image_has_back,
                 cp.quantity,
                 cp.purchase_price,
                 COALESCE(cp.added_at, NOW()) AS added_at,
                 EXISTS (
                     SELECT 1 FROM trade_card tc
                     JOIN trade t ON t.id = tc.trade_id
                     WHERE tc.set_code = cp.set_code AND tc.collector_number = cp.collector_number
                       AND tc.language_code = cp.language_code AND tc.foil = cp.foil
                       AND tc.owner_user_id = cp.user_id
                       AND t.status IN ('ONE_ACCEPTED', 'FULLY_ACCEPTED')
                 ) AS reserved,
                 cp.avg,
                 cp.low,
                 cp.trend
               FROM cp
               JOIN set_name sn ON sn.set_code = cp.set_code
               -- Read from `card` rather than the view, which is only refreshed with the prices:
               -- an image shows up as soon as it is downloaded.
               JOIN card c ON (c.set_code, c.collector_number, c.language_code) =
                              (cp.set_code, cp.collector_number, cp.language_code)
               ORDER BY {order_prefix} {sort_expr} {} NULLS LAST, cp.name
               LIMIT ${limit_idx} OFFSET ${offset_idx}"#,
            query.sort_dir,
        );

        let entities =
            query_as_with::<_, CardWithPriceEntity, _>(AssertSqlSafe(sql.as_str()), args)
                .fetch_all(&self.pool)
                .await
                .map_err(repository_error)?;

        let count_sql = format!(
            "SELECT COUNT(*) FROM (
                 SELECT 1 FROM mv_card_prices cp
                 WHERE cp.user_id = $1 {count_filter_clause}
                 GROUP BY cp.set_code, cp.collector_number, cp.language_code, cp.foil
             ) AS listed"
        );

        let total: i64 = query_scalar_with(AssertSqlSafe(count_sql.as_str()), count_args)
            .fetch_one(&self.pool)
            .await
            .map_err(repository_error)?;

        Ok(Paginated {
            items: entities
                .into_iter()
                .map(Card::try_from)
                .collect::<Result<_, _>>()?,
            total: total as u64,
            pagination: query.pagination,
        })
    }
}

#[async_trait]
impl CardPricesViewRepository for CardPricesViewRepositoryAdapter {
    /// Refreshes `mv_last_cardmarket_prices` before `mv_card_prices`, which reads it: the
    /// reverse order would populate `mv_card_prices` from a cycle-old price with no visible
    /// error. Both refreshes are attempted even if the first fails — a chained `?` would let a
    /// `mv_last_cardmarket_prices` failure freeze `mv_card_prices`, and with it the collection
    /// and stats, which can still refresh on their own. It does not touch
    /// `mv_latest_cardmarket_price`, which `mv_last_cardmarket_prices` reads: it is only
    /// recomputed after a price import.
    #[tracing::instrument(name = "card_prices_view_repo.refresh", skip_all, fields(sentry.op = "db"))]
    async fn refresh(&self) -> Result<(), AppError> {
        self.refresh_views(&["mv_last_cardmarket_prices", "mv_card_prices"])
            .await
    }

    /// Each view reads the previous one: `mv_latest_cardmarket_price`, then
    /// `mv_last_cardmarket_prices`, then `mv_card_prices`.
    #[tracing::instrument(name = "card_prices_view_repo.refresh_after_price_import", skip_all, fields(sentry.op = "db"))]
    async fn refresh_after_price_import(&self) -> Result<(), AppError> {
        self.refresh_views(&[
            "mv_latest_cardmarket_price",
            "mv_last_cardmarket_prices",
            "mv_card_prices",
        ])
        .await
    }

    #[tracing::instrument(name = "card_prices_view_repo.get_paginated", skip_all, fields(sentry.op = "db"))]
    async fn get_paginated(
        &self,
        user_id: &UserId,
        query: CollectionQuery,
    ) -> Result<Paginated<Card>, AppError> {
        self.fetch_paginated(user_id, query).await
    }

    #[tracing::instrument(name = "card_prices_view_repo.exists", skip_all, fields(sentry.op = "db"))]
    async fn exists(&self, card_id: &CardId) -> Result<bool, AppError> {
        let exists = sqlx::query_scalar!(
            r#"SELECT EXISTS(SELECT 1 FROM card
                 WHERE set_code = $1 AND collector_number = $2 AND language_code = $3)"#,
            card_id.impression.set_code.to_string(),
            card_id.impression.collector_number,
            card_id.language_code.to_string(),
        )
        .fetch_one(&self.pool)
        .await
        .map_err(|e| AppError::Infra(InfraError::RepositoryError(e.to_string())))?;

        Ok(exists.unwrap_or(false))
    }

    #[tracing::instrument(name = "card_prices_view_repo.get_offers", skip_all, fields(sentry.op = "db"))]
    async fn get_offers(
        &self,
        user_id: &UserId,
        query: &CardOffersQuery,
        sort_by: CardOfferSortField,
        pagination: Pagination,
    ) -> Result<Paginated<CollectionEntry>, AppError> {
        let language_code = query.language_code.as_ref().map(ToString::to_string);
        let offset = i64::from(pagination.offset());
        let limit = i64::from(pagination.limit());

        let entities = match sort_by {
            CardOfferSortField::SellingPrice => sqlx::query_as!(
                CardOfferEntity,
                r#"SELECT u.username AS owner_username, cp.language_code AS "language_code!", cp.foil AS "foil!", t.proposed_quantity AS "quantity!", cp.trend AS selling_price,
                     EXISTS (
                         SELECT 1 FROM trade_card tc
                         JOIN trade tr ON tr.id = tc.trade_id
                         WHERE tc.set_code = cp.set_code AND tc.collector_number = cp.collector_number
                           AND tc.language_code = cp.language_code AND tc.foil = cp.foil
                           AND tc.owner_user_id = cp.user_id
                           AND tr.status IN ('ONE_ACCEPTED', 'FULLY_ACCEPTED')
                     ) AS "reserved!"
                     FROM (SELECT DISTINCT set_code, collector_number, language_code, foil, user_id, trend
                           FROM mv_card_prices) cp
                     JOIN users u ON u.id = cp.user_id
                     JOIN v_tradable_entry t ON (t.user_id, t.set_code, t.collector_number, t.language_code, t.foil) =
                                                 (cp.user_id, cp.set_code, cp.collector_number, cp.language_code, cp.foil)
                     WHERE cp.set_code = $1 AND cp.collector_number = $2
                       AND ($3::text IS NULL OR cp.language_code = $3)
                       AND ($4::bool IS NULL OR cp.foil = $4) AND cp.user_id != $5
                     ORDER BY cp.trend ASC NULLS LAST, u.username, cp.language_code, cp.foil
                     LIMIT $6 OFFSET $7"#,
                query.impression.set_code.to_string(),
                query.impression.collector_number,
                language_code,
                query.foil,
                user_id.as_str(),
                limit,
                offset
            )
            .fetch_all(&self.pool)
            .await
            .map_err(|e| AppError::Infra(InfraError::RepositoryError(e.to_string())))?,
        };

        let total = sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM (SELECT DISTINCT set_code, collector_number, language_code, foil, user_id
                                  FROM mv_card_prices) cp
                 JOIN v_tradable_entry t ON (t.user_id, t.set_code, t.collector_number, t.language_code, t.foil) =
                                             (cp.user_id, cp.set_code, cp.collector_number, cp.language_code, cp.foil)
                 WHERE cp.set_code = $1 AND cp.collector_number = $2
                   AND ($3::text IS NULL OR cp.language_code = $3)
                   AND ($4::bool IS NULL OR cp.foil = $4) AND cp.user_id != $5"#,
            query.impression.set_code.to_string(),
            query.impression.collector_number,
            language_code,
            query.foil,
            user_id.as_str()
        )
        .fetch_one(&self.pool)
        .await
        .map_err(|e| AppError::Infra(InfraError::RepositoryError(e.to_string())))?
        .unwrap_or(0);

        Ok(Paginated {
            items: entities
                .into_iter()
                .map(CollectionEntry::try_from)
                .collect::<Result<_, _>>()?,
            total: total as u64,
            pagination,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::service::card::get_offers::CARD_OFFERS_MAX_OFFSET;
    use crate::application::service::collection::get::COLLECTION_MAX_OFFSET;
    use crate::domain::binder::BinderId;
    use crate::domain::card::{CopyId, ImpressionId};
    use crate::domain::card_image::{CardImage, CardImageSource};
    use crate::domain::collection::{BinderFilter, CollectionSortField, SortDirection};
    use crate::domain::rarity_code::RarityCode;
    use crate::infrastructure::adapter_out::repository::common_repository_tests::{
        insert_binder, insert_card, insert_card_with_rarity, insert_card_without_catalog,
        insert_catalog_card, insert_collection_entry, insert_collection_entry_with_binder,
        insert_collection_entry_without_price, insert_price, insert_rarity_filter, insert_set,
        insert_trading_binder, insert_user, insert_user_with_visibility,
        refresh_latest_cardmarket_price, refresh_view,
    };
    use crate::infrastructure::adapter_out::repository::entities::{
        CardMarketPriceEntity, PriceGuideEntity,
    };
    use chrono::{DateTime, NaiveDate, Utc};
    use sqlx::{PgPool, Pool, Postgres};

    impl CardMarketPriceEntity {
        pub fn simple(id_produit: i32, avg: i32) -> Self {
            Self::simple_at(id_produit, chrono::Local::now().date_naive(), avg)
        }

        pub fn simple_at(id_produit: i32, date: NaiveDate, avg: i32) -> Self {
            Self {
                id_produit,
                date,
                normal: PriceGuideEntity {
                    low: Some(avg / 2),
                    avg: Some(avg),
                    trend: Some(avg),
                },
                foil: PriceGuideEntity::empty(),
            }
        }

        pub fn with_foil(id_produit: i32, avg: i32, avg_foil: i32) -> Self {
            Self::with_foil_at(id_produit, chrono::Local::now().date_naive(), avg, avg_foil)
        }

        pub fn with_foil_at(id_produit: i32, date: NaiveDate, avg: i32, avg_foil: i32) -> Self {
            Self {
                id_produit,
                date,
                normal: PriceGuideEntity {
                    low: Some(avg / 2),
                    avg: Some(avg),
                    trend: Some(avg),
                },
                foil: PriceGuideEntity {
                    low: Some(avg_foil / 2),
                    avg: Some(avg_foil),
                    trend: Some(avg_foil),
                },
            }
        }
    }

    #[sqlx::test]
    async fn test_refresh_materialized_view(pool: Pool<Postgres>) {
        let adapter = CardPricesViewRepositoryAdapter::new(pool);

        let result = adapter.refresh().await;

        assert!(result.is_ok());
    }

    async fn latest_trend(pool: &PgPool, id_produit: i32) -> Option<i32> {
        sqlx::query_scalar::<_, Option<i32>>(
            "SELECT trend FROM mv_latest_cardmarket_price WHERE id_produit = $1",
        )
        .bind(id_produit)
        .fetch_optional(pool)
        .await
        .unwrap()
        .flatten()
    }

    #[sqlx::test]
    async fn refresh_after_price_import_makes_a_new_price_visible_in_the_three_views(pool: PgPool) {
        // Each view reads the previous one, so a wrong order leaves the next views on the old
        // price: start from an old price already visible everywhere. `mv_card_prices` only
        // exposes owned cards, hence the `collection_entry`.
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user(&pool, "user1", "User1").await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "user1", 1, 100, Utc::now()).await;
        insert_price(
            &pool,
            CardMarketPriceEntity::simple_at(1, NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(), 100),
        )
        .await;
        refresh_view(&pool).await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 250)).await;
        let adapter = CardPricesViewRepositoryAdapter::new(pool.clone());

        adapter.refresh_after_price_import().await.unwrap();

        assert_eq!(latest_trend(&pool, 1).await, Some(250));
        let last = fetch_last_cardmarket_price(&pool, "TST", "1", false)
            .await
            .unwrap();
        assert_eq!(last.avg, Some(250));
        let collection = adapter
            .get_paginated(&UserId::new("user1"), CollectionQuery::default())
            .await
            .unwrap();
        assert_eq!(
            collection.items[0]
                .price_guide
                .as_ref()
                .and_then(|p| p.avg.value),
            Some(250)
        );
    }

    #[sqlx::test]
    async fn refresh_takes_into_account_a_card_added_since_the_last_price_import(pool: PgPool) {
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        refresh_view(&pool).await;
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user(&pool, "user1", "User1").await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "user1", 1, 100, Utc::now()).await;
        let adapter = CardPricesViewRepositoryAdapter::new(pool.clone());

        adapter.refresh().await.unwrap();

        let row = fetch_last_cardmarket_price(&pool, "TST", "1", false)
            .await
            .unwrap();
        assert_eq!(row.avg, Some(100));
        let collection = adapter
            .get_paginated(&UserId::new("user1"), CollectionQuery::default())
            .await
            .unwrap();
        assert_eq!(
            collection.items[0]
                .price_guide
                .as_ref()
                .and_then(|p| p.avg.value),
            Some(100)
        );
    }

    #[sqlx::test]
    async fn refresh_leaves_the_latest_price_of_each_product_alone(pool: PgPool) {
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        let adapter = CardPricesViewRepositoryAdapter::new(pool.clone());

        adapter.refresh().await.unwrap();

        assert_eq!(latest_trend(&pool, 1).await, None);
    }

    #[derive(sqlx::FromRow, Debug)]
    struct LastCardmarketPriceRow {
        low: Option<i32>,
        trend: Option<i32>,
        avg: Option<i32>,
    }

    async fn fetch_last_cardmarket_price(
        pool: &PgPool,
        set_code: &str,
        collector_number: &str,
        foil: bool,
    ) -> Option<LastCardmarketPriceRow> {
        sqlx::query_as::<_, LastCardmarketPriceRow>(
            r#"SELECT low, trend, avg FROM mv_last_cardmarket_prices
                 WHERE set_code = $1 AND collector_number = $2 AND foil = $3"#,
        )
        .bind(set_code)
        .bind(collector_number)
        .bind(foil)
        .fetch_optional(pool)
        .await
        .unwrap()
    }

    async fn count_last_cardmarket_prices(
        pool: &PgPool,
        set_code: &str,
        collector_number: &str,
        foil: bool,
    ) -> i64 {
        sqlx::query_scalar::<_, i64>(
            r#"SELECT COUNT(*) FROM mv_last_cardmarket_prices
                 WHERE set_code = $1 AND collector_number = $2 AND foil = $3"#,
        )
        .bind(set_code)
        .bind(collector_number)
        .bind(foil)
        .fetch_one(pool)
        .await
        .unwrap()
    }

    #[sqlx::test]
    async fn last_cardmarket_prices_uses_the_most_recent_dated_record(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_price(
            &pool,
            CardMarketPriceEntity::simple_at(1, NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(), 100),
        )
        .await;
        insert_price(
            &pool,
            CardMarketPriceEntity::simple_at(1, NaiveDate::from_ymd_opt(2024, 6, 1).unwrap(), 300),
        )
        .await;
        refresh_view(&pool).await;

        let row = fetch_last_cardmarket_price(&pool, "TST", "1", false)
            .await
            .unwrap();

        assert_eq!(row.avg, Some(300), "the most recent price must win");
    }

    #[sqlx::test]
    async fn last_cardmarket_prices_exposes_foil_columns_for_a_foil_card(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_price(&pool, CardMarketPriceEntity::with_foil(1, 100, 400)).await;
        refresh_view(&pool).await;

        let row = fetch_last_cardmarket_price(&pool, "TST", "1", true)
            .await
            .unwrap();

        assert_eq!(row.avg, Some(400), "a foil card must expose foil prices");
    }

    #[sqlx::test]
    async fn last_cardmarket_prices_uses_non_foil_columns_for_a_non_foil_card(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_price(&pool, CardMarketPriceEntity::with_foil(1, 100, 400)).await;
        refresh_view(&pool).await;

        let row = fetch_last_cardmarket_price(&pool, "TST", "1", false)
            .await
            .unwrap();

        assert_eq!(
            row.avg,
            Some(100),
            "a non-foil card must not pick up foil prices"
        );
    }

    #[sqlx::test]
    async fn last_cardmarket_prices_is_absent_when_the_catalogue_lacks_the_impression(
        pool: PgPool,
    ) {
        insert_set(&pool, "TST").await;
        insert_card_without_catalog(&pool, "TST", "1", "EN", "Test Card").await;
        refresh_view(&pool).await;

        // The catalog does not carry a finish: both rows must exist, and both must have
        // absent prices, never zero.
        for foil in [false, true] {
            let row = fetch_last_cardmarket_price(&pool, "TST", "1", foil)
                .await
                .unwrap();

            assert_eq!(row.low, None);
            assert_eq!(row.trend, None);
            assert_eq!(row.avg, None, "price must be absent, never zero");
        }
    }

    #[sqlx::test]
    async fn last_cardmarket_prices_contains_both_finishes_for_every_catalog_card(pool: PgPool) {
        // The catalog has no notion of finish, so the view can't derive which finishes
        // exist for a card — it must expose both, for every card, regardless of what anyone owns.
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_price(&pool, CardMarketPriceEntity::with_foil(1, 100, 400)).await;
        refresh_view(&pool).await;

        assert_eq!(
            count_last_cardmarket_prices(&pool, "TST", "1", false).await,
            1
        );
        assert_eq!(
            count_last_cardmarket_prices(&pool, "TST", "1", true).await,
            1
        );
    }

    #[sqlx::test]
    async fn last_cardmarket_prices_deduplicates_cards_differing_only_by_language(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_card(&pool, "TST", "1", "FR", "Carte de test", 1).await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        refresh_view(&pool).await;

        let count = count_last_cardmarket_prices(&pool, "TST", "1", false).await;

        assert_eq!(
            count, 1,
            "two cards differing only by language must produce a single row"
        );
    }

    #[sqlx::test]
    async fn last_cardmarket_prices_takes_the_catalog_product_when_several_languages_share_it(
        pool: PgPool,
    ) {
        insert_set(&pool, "TST").await;
        insert_catalog_card(&pool, "TST", "1", "Test Card", None, Some(3), "C").await;
        insert_card_without_catalog(&pool, "TST", "1", "EN", "Test Card").await;
        insert_card_without_catalog(&pool, "TST", "1", "FR", "Carte de test").await;
        insert_price(&pool, CardMarketPriceEntity::with_foil(3, 300, 330)).await;
        refresh_latest_cardmarket_price(&pool).await;

        CardPricesViewRepositoryAdapter::new(pool.clone())
            .refresh()
            .await
            .expect("cards of several languages must not break the refresh");

        for (foil, expected) in [(false, 300), (true, 330)] {
            assert_eq!(
                count_last_cardmarket_prices(&pool, "TST", "1", foil).await,
                1
            );
            let row = fetch_last_cardmarket_price(&pool, "TST", "1", foil)
                .await
                .unwrap();
            assert_eq!(
                row.avg,
                Some(expected),
                "the price is the catalog's product"
            );
        }
    }

    #[sqlx::test]
    async fn refresh_reflects_a_card_inserted_after_the_first_population(pool: PgPool) {
        // The migration populates the view once at zero rows; a card inserted afterwards must
        // become visible after an explicit refresh, without re-running migrations.
        refresh_view(&pool).await;

        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool.clone());
        adapter.refresh().await.unwrap();

        let count = count_last_cardmarket_prices(&pool, "TST", "1", false).await;
        assert_eq!(count, 1);
    }

    #[sqlx::test]
    async fn refresh_reflects_a_cardmarket_id_set_in_the_catalog_after_the_first_population(
        pool: PgPool,
    ) {
        insert_set(&pool, "TST").await;
        insert_catalog_card(&pool, "TST", "1", "Test Card", None, None, "C").await;
        insert_card_without_catalog(&pool, "TST", "1", "EN", "Test Card").await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        refresh_view(&pool).await;

        let row_before = fetch_last_cardmarket_price(&pool, "TST", "1", false)
            .await
            .unwrap();
        assert_eq!(row_before.avg, None);

        sqlx::query(
            "UPDATE catalog_card SET cardmarket_id = $1 WHERE set_code = 'TST' AND collector_number = '1'",
        )
        .bind(1)
        .execute(&pool)
        .await
        .unwrap();

        let adapter = CardPricesViewRepositoryAdapter::new(pool.clone());
        adapter.refresh().await.unwrap();

        let row_after = fetch_last_cardmarket_price(&pool, "TST", "1", false)
            .await
            .unwrap();
        assert_eq!(row_after.avg, Some(100));
    }

    #[sqlx::test]
    async fn exists_returns_true_for_a_card_nobody_owns(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .exists(&copy_id("TST", "1", "EN", false).card_id)
            .await
            .unwrap();

        assert!(
            result,
            "a card present in the catalog must exist regardless of ownership"
        );
    }

    #[sqlx::test]
    async fn exists_returns_false_when_only_language_code_differs(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .exists(&copy_id("TST", "1", "FR", false).card_id)
            .await
            .unwrap();

        assert!(
            !result,
            "exists() must stay discriminant on language_code even though \
             mv_last_cardmarket_prices does not carry it"
        );
    }

    #[sqlx::test]
    async fn get_paginated_returns_empty_when_no_cards_in_collection(pool: PgPool) {
        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_paginated(&UserId::new("user1"), CollectionQuery::default())
            .await
            .unwrap();

        assert!(result.items.is_empty());
        assert_eq!(result.total, 0);
    }

    #[sqlx::test]
    async fn get_paginated_returns_cards_for_the_given_user(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user(&pool, "user1", "User1").await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "user1", 2, 500, Utc::now()).await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 200)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_paginated(&UserId::new("user1"), CollectionQuery::default())
            .await
            .unwrap();

        assert_eq!(result.items.len(), 1);
        assert_eq!(result.total, 1);
    }

    #[sqlx::test]
    async fn get_paginated_lists_a_copy_whose_added_at_is_unknown(pool: PgPool) {
        // Older entries have no `added_at`: they must come out, not make the listing fail.
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user(&pool, "user1", "User1").await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "user1", 1, 500, Utc::now()).await;
        sqlx::query("UPDATE collection_entry SET added_at = NULL")
            .execute(&pool)
            .await
            .unwrap();
        insert_price(&pool, CardMarketPriceEntity::simple(1, 200)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_paginated(&UserId::new("user1"), CollectionQuery::default())
            .await
            .unwrap();

        assert_eq!(result.items.len(), 1);
    }

    #[sqlx::test]
    async fn get_paginated_exposes_distinct_prices_for_foil_and_non_foil_copies(pool: PgPool) {
        // The catalog carries a single definition for both finishes; the finish (and therefore
        // the price) must come from `collection_entry`, not from the finish-less card.
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user(&pool, "user1", "User1").await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "user1", 1, 100, Utc::now()).await;
        insert_collection_entry(&pool, "TST", "1", "EN", true, "user1", 1, 100, Utc::now()).await;
        insert_price(&pool, CardMarketPriceEntity::with_foil(1, 200, 500)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_paginated(&UserId::new("user1"), CollectionQuery::default())
            .await
            .unwrap();

        assert_eq!(result.items.len(), 2);
        let non_foil = result
            .items
            .iter()
            .find(|c| !c.id.foil)
            .expect("a non-foil entry must be present");
        let foil = result
            .items
            .iter()
            .find(|c| c.id.foil)
            .expect("a foil entry must be present");

        assert_eq!(
            non_foil.price_guide.as_ref().and_then(|p| p.avg.value),
            Some(200)
        );
        assert_eq!(
            foil.price_guide.as_ref().and_then(|p| p.avg.value),
            Some(500),
            "the foil entry must expose the foil price, not the non-foil one"
        );
    }

    #[sqlx::test]
    async fn get_paginated_aggregates_card_split_across_binders(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user(&pool, "user1", "User1").await;
        // Postgres TIMESTAMPTZ only keeps microsecond precision, but `Utc::now()` carries
        // nanoseconds — truncate before comparing, or the round-trip through the DB drops
        // digits `added_at` (read back) would never match.
        let older = Utc::now() - chrono::Duration::days(2);
        let older = DateTime::from_timestamp_micros(older.timestamp_micros()).unwrap();
        let newer = Utc::now();
        insert_collection_entry_with_binder(
            &pool,
            "TST",
            "1",
            "EN",
            false,
            "user1",
            2,
            100,
            older,
            Some("Binder A"),
        )
        .await;
        insert_collection_entry_with_binder(
            &pool,
            "TST",
            "1",
            "EN",
            false,
            "user1",
            3,
            200,
            newer,
            Some("Binder B"),
        )
        .await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 200)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_paginated(&UserId::new("user1"), CollectionQuery::default())
            .await
            .unwrap();

        assert_eq!(
            result.items.len(),
            1,
            "card split across 2 binders must appear once"
        );
        assert_eq!(result.total, 1);
        match result.items[0].collection_entry {
            CollectionEntry::Mine {
                quantity,
                purchase_price,
                added_at,
                ..
            } => {
                assert_eq!(quantity, 5, "quantity must be summed across binders");
                // weighted average, truncated like the import parser: (2*100+3*200)/5 = 800/5 = 160
                assert_eq!(purchase_price, Some(160));
                assert_eq!(added_at, older, "added_at must be the earliest of the two");
            }
            _ => panic!("expected CollectionEntry::Mine"),
        }
    }

    /// Sol Ring: 2 copies (100 each) in Staples, 1 (300) in Trades, 4 (400) in no binder.
    async fn insert_card_in_two_binders_and_none(pool: &PgPool) {
        insert_set(pool, "TST").await;
        insert_card(pool, "TST", "1", "EN", "Sol Ring", 1).await;
        insert_user(pool, "user1", "User1").await;
        let at = Utc::now();
        for (quantity, price, binder) in [
            (2, 100, Some("Staples")),
            (1, 300, Some("Trades")),
            (4, 400, None),
        ] {
            insert_collection_entry_with_binder(
                pool, "TST", "1", "EN", false, "user1", quantity, price, at, binder,
            )
            .await;
        }
        insert_price(pool, CardMarketPriceEntity::simple(1, 200)).await;
        refresh_view(pool).await;
    }

    /// The quantity and purchase price of a card of the player's collection.
    fn quantity_and_price(card: &Card) -> (u8, Option<u32>) {
        let CollectionEntry::Mine {
            quantity,
            purchase_price,
            ..
        } = card.collection_entry
        else {
            panic!("expected CollectionEntry::Mine");
        };
        (quantity, purchase_price)
    }

    #[sqlx::test]
    async fn the_view_holds_a_row_per_binder_and_one_for_the_copies_without_binder(pool: PgPool) {
        insert_card_in_two_binders_and_none(&pool).await;

        let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mv_card_prices")
            .fetch_one(&pool)
            .await
            .unwrap();

        assert_eq!(rows, 3);
    }

    #[sqlx::test]
    async fn refresh_works_with_copies_without_binder(pool: PgPool) {
        insert_card_in_two_binders_and_none(&pool).await;
        insert_collection_entry_with_binder(
            &pool,
            "TST",
            "1",
            "EN",
            true,
            "user1",
            1,
            100,
            Utc::now(),
            None,
        )
        .await;

        let result = CardPricesViewRepositoryAdapter::new(pool).refresh().await;

        assert!(result.is_ok(), "{result:?}");
    }

    #[sqlx::test]
    async fn get_paginated_lists_a_card_split_across_binders_and_none_once(pool: PgPool) {
        insert_card_in_two_binders_and_none(&pool).await;

        let result = CardPricesViewRepositoryAdapter::new(pool)
            .get_paginated(&UserId::new("user1"), CollectionQuery::default())
            .await
            .unwrap();

        assert_eq!(result.items.len(), 1);
        assert_eq!(result.total, 1);
        // (2*100 + 1*300 + 4*400) / 7 = 2100 / 7 = 300
        assert_eq!(quantity_and_price(&result.items[0]), (7, Some(300)));
    }

    struct BinderFixture {
        staples: BinderId,
        trades: BinderId,
    }

    /// The copies of [`insert_card_in_two_binders_and_none`], plus Mana Crypt, pricier: 5 copies in
    /// Trades only.
    async fn insert_binder_filter_fixture(pool: &PgPool) -> BinderFixture {
        insert_card_in_two_binders_and_none(pool).await;
        insert_card(pool, "TST", "2", "EN", "Mana Crypt", 2).await;
        insert_collection_entry_with_binder(
            pool,
            "TST",
            "2",
            "EN",
            false,
            "user1",
            5,
            100,
            Utc::now(),
            Some("Trades"),
        )
        .await;
        insert_price(pool, CardMarketPriceEntity::simple(2, 5000)).await;
        refresh_view(pool).await;
        BinderFixture {
            staples: BinderId(insert_binder(pool, "user1", "Staples").await),
            trades: BinderId(insert_binder(pool, "user1", "Trades").await),
        }
    }

    /// A filter keeping the copies of one binder.
    fn only(binder: BinderId) -> BinderFilter {
        BinderFilter {
            binders: vec![binder],
            without_binder: false,
        }
    }

    /// The `(name, quantity)` of the listed cards, and the total, for a binder filter.
    async fn list_with_binders(pool: PgPool, binder: BinderFilter) -> (Vec<(String, u8)>, u64) {
        let result = CardPricesViewRepositoryAdapter::new(pool)
            .get_paginated(
                &UserId::new("user1"),
                CollectionQuery {
                    binder,
                    ..CollectionQuery::default()
                },
            )
            .await
            .unwrap();
        let items = result
            .items
            .iter()
            .map(|card| (card.name.clone(), quantity_and_price(card).0))
            .collect();
        (items, result.total)
    }

    #[sqlx::test]
    async fn get_paginated_filters_by_one_binder_and_restricts_the_quantity_to_it(pool: PgPool) {
        let binders = insert_binder_filter_fixture(&pool).await;

        let (items, total) = list_with_binders(pool, only(binders.trades)).await;

        // Mana Crypt is pricier, so it comes first under the default trend sort.
        assert_eq!(
            items,
            vec![("Mana Crypt".to_string(), 5), ("Sol Ring".to_string(), 1)]
        );
        assert_eq!(total, 2);
    }

    #[sqlx::test]
    async fn get_paginated_restricts_the_purchase_price_to_the_filtered_binder(pool: PgPool) {
        let binders = insert_binder_filter_fixture(&pool).await;

        let result = CardPricesViewRepositoryAdapter::new(pool)
            .get_paginated(
                &UserId::new("user1"),
                CollectionQuery {
                    binder: only(binders.staples),
                    ..CollectionQuery::default()
                },
            )
            .await
            .unwrap();

        assert_eq!(result.items.len(), 1);
        assert_eq!(quantity_and_price(&result.items[0]), (2, Some(100)));
    }

    #[sqlx::test]
    async fn get_paginated_filters_by_several_binders(pool: PgPool) {
        let binders = insert_binder_filter_fixture(&pool).await;

        let (items, total) = list_with_binders(
            pool,
            BinderFilter {
                binders: vec![binders.staples, binders.trades],
                without_binder: false,
            },
        )
        .await;

        assert_eq!(
            items,
            vec![("Mana Crypt".to_string(), 5), ("Sol Ring".to_string(), 3)]
        );
        assert_eq!(total, 2);
    }

    #[sqlx::test]
    async fn get_paginated_filters_on_the_copies_without_binder(pool: PgPool) {
        insert_binder_filter_fixture(&pool).await;

        let (items, total) = list_with_binders(
            pool,
            BinderFilter {
                binders: vec![],
                without_binder: true,
            },
        )
        .await;

        assert_eq!(items, vec![("Sol Ring".to_string(), 4)]);
        assert_eq!(total, 1);
    }

    #[sqlx::test]
    async fn get_paginated_combines_the_copies_without_binder_with_a_binder(pool: PgPool) {
        let binders = insert_binder_filter_fixture(&pool).await;

        let (items, total) = list_with_binders(
            pool,
            BinderFilter {
                binders: vec![binders.staples],
                without_binder: true,
            },
        )
        .await;

        assert_eq!(items, vec![("Sol Ring".to_string(), 6)]);
        assert_eq!(total, 1);
    }

    #[sqlx::test]
    async fn get_paginated_sorts_by_value_and_counts_under_a_binder_filter(pool: PgPool) {
        let binders = insert_binder_filter_fixture(&pool).await;

        let result = CardPricesViewRepositoryAdapter::new(pool)
            .get_paginated(
                &UserId::new("user1"),
                CollectionQuery {
                    binder: only(binders.trades),
                    sort_dir: SortDirection::Asc,
                    pagination: Pagination::try_new(0, 1, 10).unwrap(),
                    ..CollectionQuery::default()
                },
            )
            .await
            .unwrap();

        assert_eq!(result.items.len(), 1);
        assert_eq!(result.items[0].name, "Sol Ring");
        assert_eq!(result.total, 2);
    }

    #[sqlx::test]
    async fn get_paginated_keeps_nothing_for_an_unknown_binder(pool: PgPool) {
        insert_binder_filter_fixture(&pool).await;

        let (items, total) = list_with_binders(pool, only(BinderId(uuid::Uuid::new_v4()))).await;

        assert!(items.is_empty());
        assert_eq!(total, 0);
    }

    #[sqlx::test]
    async fn get_paginated_keeps_nothing_for_the_binder_of_another_player(pool: PgPool) {
        insert_binder_filter_fixture(&pool).await;
        insert_user(&pool, "user2", "User2").await;
        let other = BinderId(insert_binder(&pool, "user2", "Staples").await);

        let (items, total) = list_with_binders(pool, only(other)).await;

        assert!(items.is_empty());
        assert_eq!(total, 0);
    }

    #[sqlx::test]
    async fn get_paginated_without_a_binder_filter_sums_every_copy(pool: PgPool) {
        insert_binder_filter_fixture(&pool).await;

        let (items, total) = list_with_binders(pool, BinderFilter::default()).await;

        assert_eq!(
            items,
            vec![("Mana Crypt".to_string(), 5), ("Sol Ring".to_string(), 7)]
        );
        assert_eq!(total, 2);
    }

    #[sqlx::test]
    async fn get_paginated_averages_the_purchase_price_over_the_priced_copies_only(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user(&pool, "user1", "User1").await;
        insert_collection_entry_with_binder(
            &pool,
            "TST",
            "1",
            "EN",
            false,
            "user1",
            2,
            1000,
            Utc::now(),
            Some("booster"),
        )
        .await;
        insert_collection_entry_without_price(
            &pool,
            "TST",
            "1",
            "EN",
            false,
            "user1",
            3,
            Utc::now(),
        )
        .await;
        refresh_view(&pool).await;

        let result = CardPricesViewRepositoryAdapter::new(pool)
            .get_paginated(&UserId::new("user1"), CollectionQuery::default())
            .await
            .unwrap();

        assert_eq!(
            quantity_and_price(&result.items[0]),
            (5, Some(1000)),
            "the 3 unpriced copies do not count as 0"
        );
    }

    #[sqlx::test]
    async fn get_paginated_purchase_price_is_absent_when_no_copy_has_one(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user(&pool, "user1", "User1").await;
        insert_collection_entry_without_price(
            &pool,
            "TST",
            "1",
            "EN",
            false,
            "user1",
            4,
            Utc::now(),
        )
        .await;
        refresh_view(&pool).await;

        let result = CardPricesViewRepositoryAdapter::new(pool)
            .get_paginated(&UserId::new("user1"), CollectionQuery::default())
            .await
            .unwrap();

        assert_eq!(result.items.len(), 1);
        assert_eq!(quantity_and_price(&result.items[0]), (4, None));
    }

    #[sqlx::test]
    async fn get_paginated_marks_card_as_reserved_when_trade_is_one_accepted(pool: PgPool) {
        use crate::infrastructure::adapter_out::repository::common_repository_tests::{
            insert_trade, insert_trade_card, insert_user,
        };

        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user(&pool, "user1", "alice").await;
        insert_user(&pool, "user2", "bob").await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "user1", 2, 500, Utc::now()).await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 200)).await;
        refresh_view(&pool).await;

        let trade_id = uuid::Uuid::new_v4();
        insert_trade(&pool, trade_id, "user2", "user1", "ONE_ACCEPTED").await;
        insert_trade_card(&pool, trade_id, "TST", "1", "EN", false, "user1", 1).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_paginated(&UserId::new("user1"), CollectionQuery::default())
            .await
            .unwrap();

        assert_eq!(result.items.len(), 1);
        match result.items[0].collection_entry {
            CollectionEntry::Mine { reserved, .. } => assert!(reserved),
            _ => panic!("expected CollectionEntry::Mine"),
        }
    }

    #[sqlx::test]
    async fn get_paginated_marks_card_as_reserved_when_trade_is_fully_accepted(pool: PgPool) {
        use crate::infrastructure::adapter_out::repository::common_repository_tests::{
            insert_trade, insert_trade_card, insert_user,
        };

        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user(&pool, "user1", "alice").await;
        insert_user(&pool, "user2", "bob").await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "user1", 2, 500, Utc::now()).await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 200)).await;
        refresh_view(&pool).await;

        let trade_id = uuid::Uuid::new_v4();
        insert_trade(&pool, trade_id, "user2", "user1", "FULLY_ACCEPTED").await;
        insert_trade_card(&pool, trade_id, "TST", "1", "EN", false, "user1", 1).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_paginated(&UserId::new("user1"), CollectionQuery::default())
            .await
            .unwrap();

        match result.items[0].collection_entry {
            CollectionEntry::Mine { reserved, .. } => assert!(reserved),
            _ => panic!("expected CollectionEntry::Mine"),
        }
    }

    #[sqlx::test]
    async fn get_paginated_does_not_mark_card_as_reserved_when_trade_is_pending(pool: PgPool) {
        use crate::infrastructure::adapter_out::repository::common_repository_tests::{
            insert_trade, insert_trade_card, insert_user,
        };

        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user(&pool, "user1", "alice").await;
        insert_user(&pool, "user2", "bob").await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "user1", 2, 500, Utc::now()).await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 200)).await;
        refresh_view(&pool).await;

        let trade_id = uuid::Uuid::new_v4();
        insert_trade(&pool, trade_id, "user2", "user1", "PENDING").await;
        insert_trade_card(&pool, trade_id, "TST", "1", "EN", false, "user1", 1).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_paginated(&UserId::new("user1"), CollectionQuery::default())
            .await
            .unwrap();

        match result.items[0].collection_entry {
            CollectionEntry::Mine { reserved, .. } => assert!(!reserved),
            _ => panic!("expected CollectionEntry::Mine"),
        }
    }

    #[sqlx::test]
    async fn get_paginated_does_not_mark_card_as_reserved_when_no_active_trade(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user(&pool, "user1", "User1").await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "user1", 2, 500, Utc::now()).await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 200)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_paginated(&UserId::new("user1"), CollectionQuery::default())
            .await
            .unwrap();

        match result.items[0].collection_entry {
            CollectionEntry::Mine { reserved, .. } => assert!(!reserved),
            _ => panic!("expected CollectionEntry::Mine"),
        }
    }

    #[sqlx::test]
    async fn get_paginated_respects_page_size(pool: PgPool) {
        insert_user(&pool, "user1", "User1").await;
        for i in 1..=5i32 {
            let set = format!("TS{}", i);
            insert_set(&pool, &set).await;
            insert_card(&pool, &set, "1", "EN", "Test Card", i).await;
            insert_collection_entry(&pool, &set, "1", "EN", false, "user1", 1, 100, Utc::now())
                .await;
            insert_price(&pool, CardMarketPriceEntity::simple(i, i * 100)).await;
        }
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let query = CollectionQuery {
            pagination: Pagination::try_new(0, 2, COLLECTION_MAX_OFFSET).unwrap(),
            ..CollectionQuery::default()
        };
        let result = adapter
            .get_paginated(&UserId::new("user1"), query)
            .await
            .unwrap();

        assert_eq!(result.items.len(), 2);
        assert_eq!(result.total, 5);
        assert_eq!(result.pagination.page_size(), 2);
    }

    #[sqlx::test]
    async fn get_paginated_returns_correct_page(pool: PgPool) {
        insert_user(&pool, "user1", "User1").await;
        for i in 1..=4i32 {
            let set = format!("TS{}", i);
            insert_set(&pool, &set).await;
            insert_card(&pool, &set, "1", "EN", "Test Card", i).await;
            insert_collection_entry(&pool, &set, "1", "EN", false, "user1", 1, 100, Utc::now())
                .await;
            insert_price(&pool, CardMarketPriceEntity::simple(i, i * 100)).await;
        }
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let query_page0 = CollectionQuery {
            pagination: Pagination::try_new(0, 2, COLLECTION_MAX_OFFSET).unwrap(),
            ..CollectionQuery::default()
        };
        let query_page1 = CollectionQuery {
            pagination: Pagination::try_new(1, 2, COLLECTION_MAX_OFFSET).unwrap(),
            ..CollectionQuery::default()
        };

        let page0 = adapter
            .get_paginated(&UserId::new("user1"), query_page0)
            .await
            .unwrap();
        let page1 = adapter
            .get_paginated(&UserId::new("user1"), query_page1)
            .await
            .unwrap();

        assert_eq!(page0.items.len(), 2);
        assert_eq!(page1.items.len(), 2);
        assert_eq!(page0.pagination.page(), 0);
        assert_eq!(page1.pagination.page(), 1);

        let ids_page0: Vec<_> = page0
            .items
            .iter()
            .map(|c| c.id.card_id.impression.set_code.to_string())
            .collect();
        let ids_page1: Vec<_> = page1
            .items
            .iter()
            .map(|c| c.id.card_id.impression.set_code.to_string())
            .collect();
        assert!(ids_page0.iter().all(|id| !ids_page1.contains(id)));
    }

    #[sqlx::test]
    async fn get_paginated_sorts_by_avg_descending_by_default(pool: PgPool) {
        insert_set(&pool, "TS1").await;
        insert_card(&pool, "TS1", "1", "EN", "Test Card", 1).await;
        insert_set(&pool, "TS2").await;
        insert_card(&pool, "TS2", "1", "EN", "Test Card", 2).await;
        insert_user(&pool, "user1", "User1").await;
        insert_collection_entry(&pool, "TS1", "1", "EN", false, "user1", 1, 100, Utc::now()).await;
        insert_collection_entry(&pool, "TS2", "1", "EN", false, "user1", 1, 100, Utc::now()).await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 300)).await;
        insert_price(&pool, CardMarketPriceEntity::simple(2, 100)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_paginated(&UserId::new("user1"), CollectionQuery::default())
            .await
            .unwrap();

        assert_eq!(result.items.len(), 2);
        let first_avg = result.items[0]
            .price_guide
            .as_ref()
            .and_then(|p| p.avg.value);
        let second_avg = result.items[1]
            .price_guide
            .as_ref()
            .and_then(|p| p.avg.value);
        assert!(first_avg >= second_avg);
    }

    #[sqlx::test]
    async fn get_paginated_sorts_by_set_code_ascending(pool: PgPool) {
        insert_set(&pool, "ZZZ").await;
        insert_card(&pool, "ZZZ", "1", "EN", "Test Card", 1).await;
        insert_set(&pool, "AAA").await;
        insert_card(&pool, "AAA", "1", "EN", "Test Card", 2).await;
        insert_user(&pool, "user1", "User1").await;
        insert_collection_entry(&pool, "ZZZ", "1", "EN", false, "user1", 1, 100, Utc::now()).await;
        insert_collection_entry(&pool, "AAA", "1", "EN", false, "user1", 1, 100, Utc::now()).await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        insert_price(&pool, CardMarketPriceEntity::simple(2, 100)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let query = CollectionQuery {
            sort_by: CollectionSortField::SetCode,
            sort_dir: SortDirection::Asc,
            ..CollectionQuery::default()
        };
        let result = adapter
            .get_paginated(&UserId::new("user1"), query)
            .await
            .unwrap();

        assert_eq!(
            result.items[0].id.card_id.impression.set_code.to_string(),
            "AAA"
        );
        assert_eq!(
            result.items[1].id.card_id.impression.set_code.to_string(),
            "ZZZ"
        );
    }

    #[sqlx::test]
    async fn get_paginated_sorts_by_language_code_ascending(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "FR", "Test Card", 1).await;
        insert_card(&pool, "TST", "2", "EN", "Test Card", 2).await;
        insert_user(&pool, "user1", "User1").await;
        insert_collection_entry(&pool, "TST", "1", "FR", false, "user1", 1, 100, Utc::now()).await;
        insert_collection_entry(&pool, "TST", "2", "EN", false, "user1", 1, 100, Utc::now()).await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        insert_price(&pool, CardMarketPriceEntity::simple(2, 100)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let query = CollectionQuery {
            sort_by: CollectionSortField::LanguageCode,
            sort_dir: SortDirection::Asc,
            ..CollectionQuery::default()
        };
        let result = adapter
            .get_paginated(&UserId::new("user1"), query)
            .await
            .unwrap();

        assert_eq!(result.items.len(), 2);
        let first_lang = result.items[0].id.card_id.language_code.to_string();
        let second_lang = result.items[1].id.card_id.language_code.to_string();
        assert!(first_lang <= second_lang);
    }

    #[sqlx::test]
    async fn get_paginated_sorts_by_added_at_ascending(pool: PgPool) {
        insert_set(&pool, "TS1").await;
        insert_card(&pool, "TS1", "1", "EN", "Card A", 1).await;
        insert_set(&pool, "TS2").await;
        insert_card(&pool, "TS2", "1", "EN", "Card B", 2).await;
        insert_user(&pool, "user1", "User1").await;
        let older = Utc::now() - chrono::Duration::days(2);
        let older = DateTime::from_timestamp_micros(older.timestamp_micros()).unwrap();
        let newer = Utc::now();
        insert_collection_entry(&pool, "TS1", "1", "EN", false, "user1", 1, 100, newer).await;
        insert_collection_entry(&pool, "TS2", "1", "EN", false, "user1", 1, 100, older).await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        insert_price(&pool, CardMarketPriceEntity::simple(2, 100)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let query = CollectionQuery {
            sort_by: CollectionSortField::AddedAt,
            sort_dir: SortDirection::Asc,
            ..CollectionQuery::default()
        };
        let result = adapter
            .get_paginated(&UserId::new("user1"), query)
            .await
            .unwrap();

        assert_eq!(result.items.len(), 2);
        assert_eq!(
            result.items[0].name, "Card B",
            "the older entry sorts first"
        );
        assert_eq!(result.items[1].name, "Card A");
    }

    #[sqlx::test]
    async fn get_paginated_sorts_by_added_at_descending(pool: PgPool) {
        insert_set(&pool, "TS1").await;
        insert_card(&pool, "TS1", "1", "EN", "Card A", 1).await;
        insert_set(&pool, "TS2").await;
        insert_card(&pool, "TS2", "1", "EN", "Card B", 2).await;
        insert_user(&pool, "user1", "User1").await;
        // Card B is the newer entry here (unlike the ascending test above), so the
        // alphabetical name tie-break would put Card A first if the `added_at` sort were a
        // no-op — this test only passes if the sort genuinely orders by date.
        let older = Utc::now() - chrono::Duration::days(2);
        let older = DateTime::from_timestamp_micros(older.timestamp_micros()).unwrap();
        let newer = Utc::now();
        insert_collection_entry(&pool, "TS1", "1", "EN", false, "user1", 1, 100, older).await;
        insert_collection_entry(&pool, "TS2", "1", "EN", false, "user1", 1, 100, newer).await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        insert_price(&pool, CardMarketPriceEntity::simple(2, 100)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let query = CollectionQuery {
            sort_by: CollectionSortField::AddedAt,
            sort_dir: SortDirection::Desc,
            ..CollectionQuery::default()
        };
        let result = adapter
            .get_paginated(&UserId::new("user1"), query)
            .await
            .unwrap();

        assert_eq!(result.items.len(), 2);
        assert_eq!(
            result.items[0].name, "Card B",
            "the newer entry sorts first"
        );
        assert_eq!(result.items[1].name, "Card A");
    }

    #[sqlx::test]
    async fn get_paginated_returns_empty_page_when_offset_exceeds_total(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user(&pool, "user1", "User1").await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "user1", 1, 100, Utc::now()).await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let query = CollectionQuery {
            pagination: Pagination::try_new(5, 10, COLLECTION_MAX_OFFSET).unwrap(),
            ..CollectionQuery::default()
        };
        let result = adapter
            .get_paginated(&UserId::new("user1"), query)
            .await
            .unwrap();

        assert!(result.items.is_empty());
        assert_eq!(result.total, 1);
        assert_eq!(result.pagination.page(), 5);
    }

    #[sqlx::test]
    async fn get_paginated_isolates_cards_between_multiple_users(pool: PgPool) {
        insert_set(&pool, "TS1").await;
        insert_card(&pool, "TS1", "1", "EN", "Test Card", 1).await;
        insert_set(&pool, "TS2").await;
        insert_card(&pool, "TS2", "1", "EN", "Test Card", 2).await;
        insert_user(&pool, "userA", "Alice").await;
        insert_user(&pool, "userB", "Bob").await;
        insert_collection_entry(&pool, "TS1", "1", "EN", false, "userA", 1, 100, Utc::now()).await;
        insert_collection_entry(&pool, "TS2", "1", "EN", false, "userB", 1, 100, Utc::now()).await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        insert_price(&pool, CardMarketPriceEntity::simple(2, 200)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);

        let result_a = adapter
            .get_paginated(&UserId::new("userA"), CollectionQuery::default())
            .await
            .unwrap();
        let result_b = adapter
            .get_paginated(&UserId::new("userB"), CollectionQuery::default())
            .await
            .unwrap();

        assert_eq!(result_a.total, 1);
        assert_eq!(result_b.total, 1);
        assert_eq!(
            result_a.items[0].id.card_id.impression.set_code.to_string(),
            "TS1"
        );
        assert_eq!(
            result_b.items[0].id.card_id.impression.set_code.to_string(),
            "TS2"
        );
    }

    /// Records an image for every card after the view was refreshed, as the image enricher does.
    async fn record_image_after_refresh(pool: &PgPool) {
        sqlx::query("UPDATE card SET image_source = 'gatherer_en', image_has_back = TRUE")
            .execute(pool)
            .await
            .unwrap();
    }

    const DOWNLOADED_IMAGE: Option<CardImage> = Some(CardImage {
        source: CardImageSource::GathererEn,
        has_back: true,
    });

    #[sqlx::test]
    async fn get_paginated_reads_an_image_downloaded_since_the_last_refresh(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "FR", "Test Card", 1).await;
        insert_user(&pool, "user1", "User1").await;
        insert_collection_entry(&pool, "TST", "1", "FR", false, "user1", 1, 100, Utc::now()).await;
        refresh_view(&pool).await;
        record_image_after_refresh(&pool).await;

        let result = CardPricesViewRepositoryAdapter::new(pool)
            .get_paginated(&UserId::new("user1"), CollectionQuery::default())
            .await
            .unwrap();

        assert_eq!(result.items[0].image, DOWNLOADED_IMAGE);
    }

    #[sqlx::test]
    async fn get_paginated_uses_latest_price_when_multiple_dates_exist(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user(&pool, "user1", "User1").await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "user1", 1, 100, Utc::now()).await;

        insert_price(
            &pool,
            CardMarketPriceEntity::simple_at(1, NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(), 100),
        )
        .await;
        insert_price(
            &pool,
            CardMarketPriceEntity::simple_at(1, NaiveDate::from_ymd_opt(2025, 6, 1).unwrap(), 999),
        )
        .await;

        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_paginated(&UserId::new("user1"), CollectionQuery::default())
            .await
            .unwrap();

        assert_eq!(result.items.len(), 1);
        let avg = result.items[0]
            .price_guide
            .as_ref()
            .and_then(|p| p.avg.value);
        assert_eq!(avg, Some(999));
    }

    #[sqlx::test]
    async fn get_paginated_returns_foil_prices_for_foil_cards(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user(&pool, "user1", "User1").await;
        insert_collection_entry(&pool, "TST", "1", "EN", true, "user1", 1, 100, Utc::now()).await;
        insert_price(&pool, CardMarketPriceEntity::with_foil(1, 50, 777)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_paginated(&UserId::new("user1"), CollectionQuery::default())
            .await
            .unwrap();

        assert_eq!(result.items.len(), 1);
        assert!(result.items[0].id.foil);
        let avg = result.items[0]
            .price_guide
            .as_ref()
            .and_then(|p| p.avg.value);
        assert_eq!(avg, Some(777));
    }

    #[sqlx::test]
    async fn get_paginated_returns_correct_quantity_and_purchase_price(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user(&pool, "user1", "User1").await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "user1", 7, 1234, Utc::now()).await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 500)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_paginated(&UserId::new("user1"), CollectionQuery::default())
            .await
            .unwrap();

        assert_eq!(result.items.len(), 1);
        assert_eq!(quantity_and_price(&result.items[0]), (7, Some(1234)));
    }

    #[sqlx::test]
    async fn get_paginated_price_guide_is_none_when_no_cardmarket_data(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user(&pool, "user1", "User1").await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "user1", 1, 100, Utc::now()).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_paginated(&UserId::new("user1"), CollectionQuery::default())
            .await
            .unwrap();

        assert_eq!(result.items.len(), 1);
        assert_eq!(result.total, 1);
        assert!(result.items[0].price_guide.is_none());
    }

    #[sqlx::test]
    async fn get_paginated_non_foil_card_does_not_use_foil_prices(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user(&pool, "user1", "User1").await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "user1", 1, 100, Utc::now()).await;
        insert_price(&pool, CardMarketPriceEntity::with_foil(1, 123, 999)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_paginated(&UserId::new("user1"), CollectionQuery::default())
            .await
            .unwrap();

        assert_eq!(result.items.len(), 1);
        assert!(!result.items[0].id.foil);
        let avg = result.items[0]
            .price_guide
            .as_ref()
            .and_then(|p| p.avg.value);
        assert_eq!(avg, Some(123));
    }

    #[sqlx::test]
    async fn get_paginated_card_not_in_collection_is_not_returned(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_paginated(&UserId::new("user1"), CollectionQuery::default())
            .await
            .unwrap();

        assert!(result.items.is_empty());
        assert_eq!(result.total, 0);
    }

    #[sqlx::test]
    async fn get_paginated_filters_by_search_query_fuzzy(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Goblin Guide", 1).await;
        insert_card(&pool, "TST", "2", "EN", "Sol Ring", 2).await;
        insert_user(&pool, "user1", "User1").await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "user1", 1, 100, Utc::now()).await;
        insert_collection_entry(&pool, "TST", "2", "EN", false, "user1", 1, 100, Utc::now()).await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        insert_price(&pool, CardMarketPriceEntity::simple(2, 100)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let query = CollectionQuery {
            search_query: Some("gob".to_string()),
            ..CollectionQuery::default()
        };
        let result = adapter
            .get_paginated(&UserId::new("user1"), query)
            .await
            .unwrap();

        assert_eq!(result.items.len(), 1);
        assert_eq!(result.total, 1);
        assert_eq!(result.items[0].name, "Goblin Guide");
    }

    #[sqlx::test]
    async fn get_paginated_filters_by_rarity(pool: PgPool) {
        use crate::infrastructure::adapter_out::repository::common_repository_tests::insert_card_with_rarity;

        insert_set(&pool, "TST").await;
        insert_card_with_rarity(&pool, "TST", "1", "EN", "Common Card", 1, "C").await;
        insert_card_with_rarity(&pool, "TST", "2", "EN", "Mythic Card", 2, "M").await;
        insert_user(&pool, "user1", "User1").await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "user1", 1, 100, Utc::now()).await;
        insert_collection_entry(&pool, "TST", "2", "EN", false, "user1", 1, 100, Utc::now()).await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        insert_price(&pool, CardMarketPriceEntity::simple(2, 100)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let query = CollectionQuery {
            rarity: vec![RarityCode::M],
            ..CollectionQuery::default()
        };
        let result = adapter
            .get_paginated(&UserId::new("user1"), query)
            .await
            .unwrap();

        assert_eq!(result.items.len(), 1);
        assert_eq!(result.total, 1);
        assert_eq!(result.items[0].name, "Mythic Card");
    }

    #[sqlx::test]
    async fn get_paginated_filters_by_sets(pool: PgPool) {
        insert_set(&pool, "TS1").await;
        insert_set(&pool, "TS2").await;
        insert_card(&pool, "TS1", "1", "EN", "Card A", 1).await;
        insert_card(&pool, "TS2", "1", "EN", "Card B", 2).await;
        insert_user(&pool, "user1", "User1").await;
        insert_collection_entry(&pool, "TS1", "1", "EN", false, "user1", 1, 100, Utc::now()).await;
        insert_collection_entry(&pool, "TS2", "1", "EN", false, "user1", 1, 100, Utc::now()).await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        insert_price(&pool, CardMarketPriceEntity::simple(2, 100)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let query = CollectionQuery {
            sets: vec!["TS2".to_string()],
            ..CollectionQuery::default()
        };
        let result = adapter
            .get_paginated(&UserId::new("user1"), query)
            .await
            .unwrap();

        assert_eq!(result.items.len(), 1);
        assert_eq!(result.total, 1);
        assert_eq!(result.items[0].name, "Card B");
    }

    #[sqlx::test]
    async fn get_paginated_filters_by_price_range(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Cheap Card", 1).await;
        insert_card(&pool, "TST", "2", "EN", "Expensive Card", 2).await;
        insert_user(&pool, "user1", "User1").await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "user1", 1, 100, Utc::now()).await;
        insert_collection_entry(&pool, "TST", "2", "EN", false, "user1", 1, 100, Utc::now()).await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        insert_price(&pool, CardMarketPriceEntity::simple(2, 5000)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let query = CollectionQuery {
            price_min: Some(1000),
            price_max: Some(10000),
            ..CollectionQuery::default()
        };
        let result = adapter
            .get_paginated(&UserId::new("user1"), query)
            .await
            .unwrap();

        assert_eq!(result.items.len(), 1);
        assert_eq!(result.total, 1);
        assert_eq!(result.items[0].name, "Expensive Card");
    }

    fn copy_id(set_code: &str, collector_number: &str, language_code: &str, foil: bool) -> CopyId {
        use crate::domain::language_code::LanguageCode;
        CopyId::new(
            set_code,
            collector_number,
            LanguageCode::new(language_code),
            foil,
        )
    }

    fn offers_of(
        set_code: &str,
        collector_number: &str,
        language_code: Option<&str>,
        foil: Option<bool>,
    ) -> CardOffersQuery {
        use crate::domain::language_code::LanguageCode;
        CardOffersQuery {
            impression: ImpressionId::new(set_code, collector_number),
            language_code: language_code.map(LanguageCode::new),
            foil,
        }
    }

    #[sqlx::test]
    async fn exists_returns_true_when_card_is_in_the_catalog(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user(&pool, "user1", "User1").await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "user1", 1, 100, Utc::now()).await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .exists(&copy_id("TST", "1", "EN", false).card_id)
            .await
            .unwrap();

        assert!(result);
    }

    #[sqlx::test]
    async fn exists_returns_false_when_card_is_not_in_the_catalog(pool: PgPool) {
        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .exists(&copy_id("TST", "1", "EN", false).card_id)
            .await
            .unwrap();

        assert!(!result);
    }

    #[sqlx::test]
    async fn get_offers_returns_other_owners_with_quantity_and_selling_price(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user_with_visibility(&pool, "userA", "Alice", "public").await;
        insert_user_with_visibility(&pool, "userB", "Bob", "public").await;
        insert_user_with_visibility(&pool, "userC", "Carol", "public").await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "userA", 1, 100, Utc::now()).await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "userB", 2, 100, Utc::now()).await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "userC", 3, 100, Utc::now()).await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_offers(
                &UserId::new("userA"),
                &offers_of("TST", "1", Some("EN"), Some(false)),
                CardOfferSortField::SellingPrice,
                Pagination::try_new(0, 20, CARD_OFFERS_MAX_OFFSET).unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(result.total, 2);
        assert_eq!(result.items.len(), 2);
        for item in &result.items {
            match item {
                CollectionEntry::Owned {
                    owner_username,
                    quantity,
                    selling_price,
                    ..
                } => {
                    assert_ne!(owner_username, "Alice");
                    assert_eq!(*quantity, if owner_username == "Bob" { 2 } else { 3 });
                    // All offers of the same card share the same trend price today (no
                    // per-seller pricing yet), so `selling_price` is identical for every row.
                    assert_eq!(*selling_price, Some(100));
                }
                CollectionEntry::Mine { .. } => {
                    panic!("expected CollectionEntry::Owned")
                }
            }
        }
    }

    #[sqlx::test]
    async fn get_offers_marks_a_seller_reserved_when_their_copy_is_committed_elsewhere(
        pool: PgPool,
    ) {
        use crate::infrastructure::adapter_out::repository::common_repository_tests::{
            insert_trade, insert_trade_card,
        };

        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user(&pool, "userA", "Alice").await;
        insert_user_with_visibility(&pool, "userB", "Bob", "public").await;
        insert_user_with_visibility(&pool, "userC", "Carol", "public").await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "userB", 1, 100, Utc::now()).await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "userC", 1, 100, Utc::now()).await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        refresh_view(&pool).await;

        let trade_id = uuid::Uuid::new_v4();
        insert_trade(&pool, trade_id, "userB", "userA", "FULLY_ACCEPTED").await;
        insert_trade_card(&pool, trade_id, "TST", "1", "EN", false, "userB", 1).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_offers(
                &UserId::new("userA"),
                &offers_of("TST", "1", Some("EN"), Some(false)),
                CardOfferSortField::SellingPrice,
                Pagination::try_new(0, 20, CARD_OFFERS_MAX_OFFSET).unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(result.items.len(), 2);
        for item in &result.items {
            match item {
                CollectionEntry::Owned {
                    owner_username,
                    reserved,
                    ..
                } => {
                    assert_eq!(*reserved, owner_username == "Bob");
                }
                CollectionEntry::Mine { .. } => {
                    panic!("expected CollectionEntry::Owned")
                }
            }
        }
    }

    #[sqlx::test]
    async fn get_offers_breaks_ties_by_owner_username_ascending(pool: PgPool) {
        // All offers of a given card share the same selling_price today (derived from the
        // same trend), so the secondary sort key (owner_username) is what's actually
        // observable in the returned order.
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user(&pool, "userA", "Alice").await;
        insert_user_with_visibility(&pool, "userB", "Zoe", "public").await;
        insert_user_with_visibility(&pool, "userC", "Bob", "public").await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "userB", 1, 100, Utc::now()).await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "userC", 1, 100, Utc::now()).await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_offers(
                &UserId::new("userA"),
                &offers_of("TST", "1", Some("EN"), Some(false)),
                CardOfferSortField::SellingPrice,
                Pagination::try_new(0, 20, CARD_OFFERS_MAX_OFFSET).unwrap(),
            )
            .await
            .unwrap();

        let usernames: Vec<&str> = result
            .items
            .iter()
            .map(|item| match item {
                CollectionEntry::Owned { owner_username, .. } => owner_username.as_str(),
                CollectionEntry::Mine { .. } => {
                    panic!("expected CollectionEntry::Owned")
                }
            })
            .collect();
        assert_eq!(usernames, vec!["Bob", "Zoe"]);
    }

    #[sqlx::test]
    async fn get_offers_excludes_current_user(pool: PgPool) {
        // Alice is `public` (so the exclusion isn't a coincidental side effect of her being
        // filtered out as `private` by `v_tradable_entry`).
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user_with_visibility(&pool, "userA", "Alice", "public").await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "userA", 1, 100, Utc::now()).await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_offers(
                &UserId::new("userA"),
                &offers_of("TST", "1", Some("EN"), Some(false)),
                CardOfferSortField::SellingPrice,
                Pagination::try_new(0, 20, CARD_OFFERS_MAX_OFFSET).unwrap(),
            )
            .await
            .unwrap();

        assert!(result.items.is_empty());
        assert_eq!(result.total, 0);
    }

    #[sqlx::test]
    async fn get_offers_paginates_results(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        for (i, name) in ["userB", "userC", "userD"].iter().enumerate() {
            insert_user_with_visibility(&pool, name, &format!("User{}", i), "public").await;
            insert_collection_entry(&pool, "TST", "1", "EN", false, name, 1, 100, Utc::now()).await;
        }
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_offers(
                &UserId::new("userA"),
                &offers_of("TST", "1", Some("EN"), Some(false)),
                CardOfferSortField::SellingPrice,
                Pagination::try_new(0, 2, CARD_OFFERS_MAX_OFFSET).unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(result.items.len(), 2);
        assert_eq!(result.total, 3);
        assert_eq!(result.pagination.page(), 0);
        assert_eq!(result.pagination.page_size(), 2);
    }

    #[sqlx::test]
    async fn get_offers_public_seller_offers_total_quantity_including_unbinned_entries(
        pool: PgPool,
    ) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user(&pool, "userA", "Alice").await;
        insert_user_with_visibility(&pool, "userB", "Bob", "public").await;
        insert_collection_entry_with_binder(
            &pool,
            "TST",
            "1",
            "EN",
            false,
            "userB",
            2,
            100,
            Utc::now(),
            Some("Unselected Binder"),
        )
        .await;
        insert_collection_entry_with_binder(
            &pool,
            "TST",
            "1",
            "EN",
            false,
            "userB",
            1,
            100,
            Utc::now(),
            None,
        )
        .await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_offers(
                &UserId::new("userA"),
                &offers_of("TST", "1", Some("EN"), Some(false)),
                CardOfferSortField::SellingPrice,
                Pagination::try_new(0, 20, CARD_OFFERS_MAX_OFFSET).unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(result.items.len(), 1);
        match &result.items[0] {
            CollectionEntry::Owned { quantity, .. } => assert_eq!(*quantity, 3),
            _ => panic!("expected CollectionEntry::Owned"),
        }
    }

    #[sqlx::test]
    async fn get_offers_trade_seller_offers_quantity_minus_kept_copies(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card_with_rarity(&pool, "TST", "1", "EN", "Test Card", 1, "R").await;
        insert_user(&pool, "userA", "Alice").await;
        insert_user_with_visibility(&pool, "userB", "Bob", "trade").await;
        insert_trading_binder(&pool, "userB", "Trade Binder").await;
        insert_rarity_filter(&pool, "userB", "R", true, 1).await;
        insert_collection_entry_with_binder(
            &pool,
            "TST",
            "1",
            "EN",
            false,
            "userB",
            3,
            100,
            Utc::now(),
            Some("Trade Binder"),
        )
        .await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_offers(
                &UserId::new("userA"),
                &offers_of("TST", "1", Some("EN"), Some(false)),
                CardOfferSortField::SellingPrice,
                Pagination::try_new(0, 20, CARD_OFFERS_MAX_OFFSET).unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(result.items.len(), 1);
        match &result.items[0] {
            CollectionEntry::Owned { quantity, .. } => assert_eq!(*quantity, 2),
            _ => panic!("expected CollectionEntry::Owned"),
        }
    }

    #[sqlx::test]
    async fn get_offers_absent_when_rarity_closed(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card_with_rarity(&pool, "TST", "1", "EN", "Test Card", 1, "R").await;
        insert_user(&pool, "userA", "Alice").await;
        insert_user_with_visibility(&pool, "userB", "Bob", "trade").await;
        insert_trading_binder(&pool, "userB", "Trade Binder").await;
        insert_collection_entry_with_binder(
            &pool,
            "TST",
            "1",
            "EN",
            false,
            "userB",
            3,
            100,
            Utc::now(),
            Some("Trade Binder"),
        )
        .await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_offers(
                &UserId::new("userA"),
                &offers_of("TST", "1", Some("EN"), Some(false)),
                CardOfferSortField::SellingPrice,
                Pagination::try_new(0, 20, CARD_OFFERS_MAX_OFFSET).unwrap(),
            )
            .await
            .unwrap();

        assert!(result.items.is_empty());
        assert_eq!(result.total, 0);
    }

    #[sqlx::test]
    async fn get_offers_absent_when_entries_in_unselected_binder(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card_with_rarity(&pool, "TST", "1", "EN", "Test Card", 1, "R").await;
        insert_user(&pool, "userA", "Alice").await;
        insert_user_with_visibility(&pool, "userB", "Bob", "trade").await;
        insert_rarity_filter(&pool, "userB", "R", true, 0).await;
        insert_collection_entry_with_binder(
            &pool,
            "TST",
            "1",
            "EN",
            false,
            "userB",
            3,
            100,
            Utc::now(),
            Some("Not Selected"),
        )
        .await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_offers(
                &UserId::new("userA"),
                &offers_of("TST", "1", Some("EN"), Some(false)),
                CardOfferSortField::SellingPrice,
                Pagination::try_new(0, 20, CARD_OFFERS_MAX_OFFSET).unwrap(),
            )
            .await
            .unwrap();

        assert!(result.items.is_empty());
        assert_eq!(result.total, 0);
    }

    #[sqlx::test]
    async fn get_offers_absent_when_entries_have_no_binder(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card_with_rarity(&pool, "TST", "1", "EN", "Test Card", 1, "R").await;
        insert_user(&pool, "userA", "Alice").await;
        insert_user_with_visibility(&pool, "userB", "Bob", "trade").await;
        insert_rarity_filter(&pool, "userB", "R", true, 0).await;
        insert_collection_entry_with_binder(
            &pool,
            "TST",
            "1",
            "EN",
            false,
            "userB",
            3,
            100,
            Utc::now(),
            None,
        )
        .await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_offers(
                &UserId::new("userA"),
                &offers_of("TST", "1", Some("EN"), Some(false)),
                CardOfferSortField::SellingPrice,
                Pagination::try_new(0, 20, CARD_OFFERS_MAX_OFFSET).unwrap(),
            )
            .await
            .unwrap();

        assert!(result.items.is_empty());
        assert_eq!(result.total, 0);
    }

    #[sqlx::test]
    async fn get_offers_absent_when_seller_is_private(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user(&pool, "userA", "Alice").await;
        insert_user_with_visibility(&pool, "userB", "Bob", "private").await;
        insert_trading_binder(&pool, "userB", "Trade Binder").await;
        insert_collection_entry_with_binder(
            &pool,
            "TST",
            "1",
            "EN",
            false,
            "userB",
            3,
            100,
            Utc::now(),
            Some("Trade Binder"),
        )
        .await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_offers(
                &UserId::new("userA"),
                &offers_of("TST", "1", Some("EN"), Some(false)),
                CardOfferSortField::SellingPrice,
                Pagination::try_new(0, 20, CARD_OFFERS_MAX_OFFSET).unwrap(),
            )
            .await
            .unwrap();

        assert!(result.items.is_empty());
        assert_eq!(result.total, 0);
    }

    #[sqlx::test]
    async fn get_offers_absent_when_kept_copies_covers_quantity(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card_with_rarity(&pool, "TST", "1", "EN", "Test Card", 1, "R").await;
        insert_user(&pool, "userA", "Alice").await;
        insert_user_with_visibility(&pool, "userB", "Bob", "trade").await;
        insert_trading_binder(&pool, "userB", "Trade Binder").await;
        insert_rarity_filter(&pool, "userB", "R", true, 2).await;
        insert_collection_entry_with_binder(
            &pool,
            "TST",
            "1",
            "EN",
            false,
            "userB",
            2,
            100,
            Utc::now(),
            Some("Trade Binder"),
        )
        .await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        refresh_view(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_offers(
                &UserId::new("userA"),
                &offers_of("TST", "1", Some("EN"), Some(false)),
                CardOfferSortField::SellingPrice,
                Pagination::try_new(0, 20, CARD_OFFERS_MAX_OFFSET).unwrap(),
            )
            .await
            .unwrap();

        assert!(result.items.is_empty());
        assert_eq!(result.total, 0);
    }

    #[sqlx::test]
    async fn get_offers_still_lists_reserved_public_seller(pool: PgPool) {
        use crate::infrastructure::adapter_out::repository::common_repository_tests::{
            insert_trade, insert_trade_card,
        };

        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user(&pool, "userA", "Alice").await;
        insert_user_with_visibility(&pool, "userB", "Bob", "public").await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "userB", 1, 100, Utc::now()).await;
        insert_price(&pool, CardMarketPriceEntity::simple(1, 100)).await;
        refresh_view(&pool).await;

        let trade_id = uuid::Uuid::new_v4();
        insert_trade(&pool, trade_id, "userB", "userA", "ONE_ACCEPTED").await;
        insert_trade_card(&pool, trade_id, "TST", "1", "EN", false, "userB", 1).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_offers(
                &UserId::new("userA"),
                &offers_of("TST", "1", Some("EN"), Some(false)),
                CardOfferSortField::SellingPrice,
                Pagination::try_new(0, 20, CARD_OFFERS_MAX_OFFSET).unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(result.items.len(), 1);
        match &result.items[0] {
            CollectionEntry::Owned { reserved, .. } => assert!(*reserved),
            _ => panic!("expected CollectionEntry::Owned"),
        }
    }

    /// An owned card (`OWN/1`, trend 100) next to a card nobody owns (`ORP/1`, trend 99 999),
    /// both on the market, the view refreshed.
    async fn insert_owned_and_orphan_cards(pool: &PgPool) {
        insert_set(pool, "OWN").await;
        insert_card(pool, "OWN", "1", "EN", "Owned Card", 1).await;
        insert_set(pool, "ORP").await;
        insert_card(pool, "ORP", "1", "EN", "Orphan Card", 2).await;
        insert_user_with_visibility(pool, "userA", "Alice", "public").await;
        insert_collection_entry(pool, "OWN", "1", "EN", false, "userA", 1, 100, Utc::now()).await;
        insert_price(pool, CardMarketPriceEntity::simple(1, 100)).await;
        insert_price(pool, CardMarketPriceEntity::simple(2, 99_999)).await;
        refresh_view(pool).await;
    }

    /// Bob offers the impression in EN normal, EN foil and FR foil (inserted first, so that the
    /// language tie-break is not the insertion order); Carol in EN foil; Alice (the caller) in
    /// EN normal. Normal trend is 300, foil trend is 100: the finish prices differ, and the
    /// cheapest offers are not the first by player.
    async fn insert_offers_in_several_languages_and_finishes(pool: &PgPool) {
        insert_set(pool, "TST").await;
        insert_card(pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_card(pool, "TST", "1", "FR", "Carte test", 1).await;
        insert_user(pool, "userA", "Alice").await;
        insert_user_with_visibility(pool, "userB", "Bob", "public").await;
        insert_user_with_visibility(pool, "userC", "Carol", "public").await;
        insert_collection_entry(pool, "TST", "1", "EN", false, "userA", 1, 100, Utc::now()).await;
        insert_collection_entry(pool, "TST", "1", "EN", true, "userC", 4, 100, Utc::now()).await;
        insert_collection_entry(pool, "TST", "1", "FR", true, "userB", 1, 100, Utc::now()).await;
        insert_collection_entry(pool, "TST", "1", "EN", true, "userB", 3, 100, Utc::now()).await;
        insert_collection_entry(pool, "TST", "1", "EN", false, "userB", 2, 100, Utc::now()).await;
        insert_price(pool, CardMarketPriceEntity::with_foil(1, 300, 100)).await;
        refresh_view(pool).await;
    }

    /// An offer as returned, in the order returned.
    #[derive(Debug)]
    struct ListedOffer {
        owner: String,
        language: String,
        foil: bool,
        quantity: u8,
        selling_price: Option<u32>,
        reserved: bool,
    }

    impl ListedOffer {
        fn summary(&self) -> (&str, &str, bool, u8) {
            (&self.owner, &self.language, self.foil, self.quantity)
        }
    }

    fn summaries(offers: &[ListedOffer]) -> Vec<(&str, &str, bool, u8)> {
        offers.iter().map(ListedOffer::summary).collect()
    }

    async fn offers_listed(pool: PgPool, query: CardOffersQuery) -> (Vec<ListedOffer>, u64) {
        let result = CardPricesViewRepositoryAdapter::new(pool)
            .get_offers(
                &UserId::new("userA"),
                &query,
                CardOfferSortField::SellingPrice,
                Pagination::try_new(0, 20, CARD_OFFERS_MAX_OFFSET).unwrap(),
            )
            .await
            .unwrap();
        let offers = result
            .items
            .into_iter()
            .map(|entry| match entry {
                CollectionEntry::Owned {
                    owner_username,
                    language_code,
                    foil,
                    quantity,
                    selling_price,
                    reserved,
                } => ListedOffer {
                    owner: owner_username,
                    language: language_code.to_string(),
                    foil,
                    quantity,
                    selling_price,
                    reserved,
                },
                CollectionEntry::Mine { .. } => panic!("expected CollectionEntry::Owned"),
            })
            .collect();
        (offers, result.total)
    }

    fn offer(
        owner: &'static str,
        language: &'static str,
        foil: bool,
        quantity: u8,
    ) -> (&'static str, &'static str, bool, u8) {
        (owner, language, foil, quantity)
    }

    #[sqlx::test]
    async fn get_offers_without_filter_lists_every_language_and_finish_cheapest_first(
        pool: PgPool,
    ) {
        insert_offers_in_several_languages_and_finishes(&pool).await;

        let (offers, total) = offers_listed(pool, offers_of("TST", "1", None, None)).await;

        assert_eq!(total, 4);
        assert_eq!(
            summaries(&offers),
            vec![
                // Foil (100) before normal (300), whatever the player.
                // Same price: player, then language.
                offer("Bob", "EN", true, 3),
                offer("Bob", "FR", true, 1),
                offer("Carol", "EN", true, 4),
                offer("Bob", "EN", false, 2),
            ]
        );
    }

    #[sqlx::test]
    async fn get_offers_prices_each_finish_of_the_same_player_and_language(pool: PgPool) {
        insert_offers_in_several_languages_and_finishes(&pool).await;

        let (offers, _) = offers_listed(pool, offers_of("TST", "1", Some("EN"), None)).await;

        let bob_en: Vec<(bool, Option<u32>)> = offers
            .iter()
            .filter(|o| o.owner == "Bob")
            .map(|o| (o.foil, o.selling_price))
            .collect();
        assert_eq!(bob_en, vec![(true, Some(100)), (false, Some(300))]);
    }

    #[sqlx::test]
    async fn get_offers_breaks_price_ties_by_player_then_language_then_finish(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_card(&pool, "TST", "1", "FR", "Carte test", 1).await;
        insert_user(&pool, "userA", "Alice").await;
        insert_user_with_visibility(&pool, "userB", "Bob", "public").await;
        insert_user_with_visibility(&pool, "userC", "Carol", "public").await;
        // Both finishes at the same price, entries inserted against the expected order.
        insert_collection_entry(&pool, "TST", "1", "EN", false, "userC", 5, 100, Utc::now()).await;
        insert_collection_entry(&pool, "TST", "1", "FR", false, "userB", 4, 100, Utc::now()).await;
        insert_collection_entry(&pool, "TST", "1", "EN", true, "userB", 3, 100, Utc::now()).await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "userB", 2, 100, Utc::now()).await;
        insert_price(&pool, CardMarketPriceEntity::with_foil(1, 200, 200)).await;
        refresh_view(&pool).await;

        let (offers, _) = offers_listed(pool, offers_of("TST", "1", None, None)).await;

        assert_eq!(
            summaries(&offers),
            vec![
                offer("Bob", "EN", false, 2),
                offer("Bob", "EN", true, 3),
                offer("Bob", "FR", false, 4),
                offer("Carol", "EN", false, 5),
            ]
        );
    }

    #[sqlx::test]
    async fn get_offers_lists_offers_without_a_price_last(pool: PgPool) {
        insert_set(&pool, "TST").await;
        insert_card(&pool, "TST", "1", "EN", "Test Card", 1).await;
        insert_user(&pool, "userA", "Alice").await;
        insert_user_with_visibility(&pool, "userB", "Bob", "public").await;
        insert_user_with_visibility(&pool, "userC", "Carol", "public").await;
        insert_collection_entry(&pool, "TST", "1", "EN", true, "userB", 1, 100, Utc::now()).await;
        insert_collection_entry(&pool, "TST", "1", "EN", false, "userC", 2, 100, Utc::now()).await;
        // No foil price: Bob's offer has none.
        insert_price(&pool, CardMarketPriceEntity::simple(1, 300)).await;
        refresh_view(&pool).await;

        let (offers, _) = offers_listed(pool, offers_of("TST", "1", None, None)).await;

        assert_eq!(
            offers
                .iter()
                .map(|o| (o.owner.as_str(), o.selling_price))
                .collect::<Vec<_>>(),
            vec![("Carol", Some(300)), ("Bob", None)]
        );
    }

    #[sqlx::test]
    async fn get_offers_filters_on_the_finish_alone(pool: PgPool) {
        insert_offers_in_several_languages_and_finishes(&pool).await;

        let (offers, total) = offers_listed(pool, offers_of("TST", "1", None, Some(true))).await;

        assert_eq!(total, 3);
        assert_eq!(
            summaries(&offers),
            vec![
                offer("Bob", "EN", true, 3),
                offer("Bob", "FR", true, 1),
                offer("Carol", "EN", true, 4),
            ]
        );
    }

    #[sqlx::test]
    async fn get_offers_filters_on_the_language_alone(pool: PgPool) {
        insert_offers_in_several_languages_and_finishes(&pool).await;

        let (offers, total) = offers_listed(pool, offers_of("TST", "1", Some("EN"), None)).await;

        assert_eq!(total, 3);
        assert_eq!(
            summaries(&offers),
            vec![
                offer("Bob", "EN", true, 3),
                offer("Carol", "EN", true, 4),
                offer("Bob", "EN", false, 2),
            ]
        );
    }

    #[sqlx::test]
    async fn get_offers_filters_on_both_language_and_finish(pool: PgPool) {
        insert_offers_in_several_languages_and_finishes(&pool).await;

        let (offers, total) =
            offers_listed(pool, offers_of("TST", "1", Some("FR"), Some(true))).await;

        assert_eq!(total, 1);
        assert_eq!(summaries(&offers), vec![offer("Bob", "FR", true, 1)]);
    }

    #[sqlx::test]
    async fn get_offers_marks_only_the_committed_finish_of_a_player_reserved(pool: PgPool) {
        use crate::infrastructure::adapter_out::repository::common_repository_tests::{
            insert_trade, insert_trade_card,
        };

        insert_offers_in_several_languages_and_finishes(&pool).await;
        let trade_id = uuid::Uuid::new_v4();
        insert_trade(&pool, trade_id, "userB", "userA", "FULLY_ACCEPTED").await;
        // Bob's EN foil only: his EN normal copy shares player and language.
        insert_trade_card(&pool, trade_id, "TST", "1", "EN", true, "userB", 1).await;

        let (offers, _) = offers_listed(pool, offers_of("TST", "1", None, None)).await;

        assert_eq!(
            offers
                .iter()
                .map(|o| (o.owner.as_str(), o.language.as_str(), o.foil, o.reserved))
                .collect::<Vec<_>>(),
            vec![
                ("Bob", "EN", true, true),
                ("Bob", "FR", true, false),
                ("Carol", "EN", true, false),
                ("Bob", "EN", false, false),
            ]
        );
    }

    #[sqlx::test]
    async fn a_card_nobody_owns_has_no_offers(pool: PgPool) {
        insert_owned_and_orphan_cards(&pool).await;

        let adapter = CardPricesViewRepositoryAdapter::new(pool);
        let result = adapter
            .get_offers(
                &UserId::new("userB"),
                &offers_of("ORP", "1", Some("EN"), Some(false)),
                CardOfferSortField::SellingPrice,
                Pagination::try_new(0, 20, CARD_OFFERS_MAX_OFFSET).unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(result.total, 0);
        assert!(result.items.is_empty());
    }

    #[sqlx::test]
    async fn an_unknown_card_has_no_offers(pool: PgPool) {
        let (offers, total) = offers_listed(pool, offers_of("NOP", "9", None, None)).await;

        assert_eq!(total, 0);
        assert!(offers.is_empty());
    }
}
