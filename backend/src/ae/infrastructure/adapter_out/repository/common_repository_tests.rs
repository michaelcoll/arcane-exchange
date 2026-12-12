use crate::infrastructure::adapter_out::repository::entities::{
    CardMarketPriceEntity, CardMarketPriceRaw, CollectionPriceHistoryEntity,
};
use sqlx::PgPool;
use uuid::Uuid;

pub async fn insert_set(pool: &PgPool, set_code: &str) {
    sqlx::query(
        r#"INSERT INTO set_name (set_code, name)
             VALUES ($1, $2)"#,
    )
    .bind(set_code)
    .bind(format!("Set {}", set_code))
    .execute(pool)
    .await
    .unwrap();
}

/// An impression of the Catalogue of rarity `rarity`, with its Scryfall image
/// `https://img.example/{set_code}/{collector_number}.jpg`.
pub async fn insert_catalog_card(
    pool: &PgPool,
    set_code: &str,
    collector_number: &str,
    name: &str,
    french_name: Option<&str>,
    cardmarket_id: Option<i32>,
    rarity: &str,
) {
    sqlx::query(
        r#"INSERT INTO catalog_card (set_code, collector_number, rarity, name, french_name, scryfall_id, cardmarket_id, image_url)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)"#)
        .bind(set_code)
        .bind(collector_number)
        .bind(rarity)
        .bind(name)
        .bind(french_name)
        .bind(Uuid::new_v4())
        .bind(cardmarket_id)
        .bind(format!("https://img.example/{set_code}/{collector_number}.jpg"))
    .execute(pool)
    .await
    .unwrap();
}

/// Gives the impression the Cardmarket id `cardmarket_id` in the Catalogue, unless the Catalogue
/// already has the impression, whatever its id: the price views read the id from there, not
/// from `card`.
async fn ensure_catalog_cardmarket_id(
    pool: &PgPool,
    set_code: &str,
    collector_number: &str,
    name: &str,
    cardmarket_id: i32,
    rarity: &str,
) {
    sqlx::query(
        r#"INSERT INTO catalog_card (set_code, collector_number, rarity, name, scryfall_id, cardmarket_id)
            VALUES ($1, $2, $3, $4, $5, $6)
            ON CONFLICT (set_code, collector_number) DO NOTHING"#,
    )
    .bind(set_code)
    .bind(collector_number)
    .bind(rarity)
    .bind(name)
    .bind(Uuid::new_v4())
    .bind(cardmarket_id)
    .execute(pool)
    .await
    .unwrap();
}

pub async fn insert_card(
    pool: &PgPool,
    set_code: &str,
    collector_number: &str,
    language_code: &str,
    name: &str,
    cardmarket_id: i32,
) {
    ensure_catalog_cardmarket_id(pool, set_code, collector_number, name, cardmarket_id, "C").await;
    sqlx::query(
        r#"INSERT INTO card (set_code, collector_number, language_code, name, rarity, scryfall_id)
            VALUES ($1, $2, $3, $4, $5, $6)"#,
    )
    .bind(set_code)
    .bind(collector_number)
    .bind(language_code)
    .bind(name)
    .bind("C")
    .bind(Uuid::new_v4())
    .execute(pool)
    .await
    .unwrap();
}

pub async fn insert_card_with_rarity(
    pool: &PgPool,
    set_code: &str,
    collector_number: &str,
    language_code: &str,
    name: &str,
    cardmarket_id: i32,
    rarity: &str,
) {
    ensure_catalog_cardmarket_id(
        pool,
        set_code,
        collector_number,
        name,
        cardmarket_id,
        rarity,
    )
    .await;
    sqlx::query(
        r#"INSERT INTO card (set_code, collector_number, language_code, name, rarity, scryfall_id)
            VALUES ($1, $2, $3, $4, $5, $6)"#,
    )
    .bind(set_code)
    .bind(collector_number)
    .bind(language_code)
    .bind(name)
    .bind(rarity)
    .bind(Uuid::new_v4())
    .execute(pool)
    .await
    .unwrap();
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_collection_entry(
    pool: &PgPool,
    set_code: &str,
    collector_number: &str,
    language_code: &str,
    foil: bool,
    user_id: &str,
    quantity: i32,
    purchase_price: i32,
    date: chrono::DateTime<chrono::Utc>,
) {
    insert_collection_entry_with_binder(
        pool,
        set_code,
        collector_number,
        language_code,
        foil,
        user_id,
        quantity,
        purchase_price,
        date,
        None,
    )
    .await;
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_collection_entry_with_binder(
    pool: &PgPool,
    set_code: &str,
    collector_number: &str,
    language_code: &str,
    foil: bool,
    user_id: &str,
    quantity: i32,
    purchase_price: i32,
    date: chrono::DateTime<chrono::Utc>,
    binder_name: Option<&str>,
) {
    let binder_id = match binder_name {
        Some(name) => Some(insert_binder(pool, user_id, name).await),
        None => None,
    };
    sqlx::query(
        r#"INSERT INTO collection_entry (set_code, collector_number, language_code, foil, user_id, quantity, purchase_price, added_at, binder_id)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)"#)
        .bind(set_code)
        .bind(collector_number)
        .bind(language_code)
        .bind(foil)
        .bind(user_id)
        .bind(quantity)
        .bind(purchase_price)
        .bind(date)
        .bind(binder_id)
    .execute(pool)
    .await
    .unwrap();
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_collection_entry_without_price(
    pool: &PgPool,
    set_code: &str,
    collector_number: &str,
    language_code: &str,
    foil: bool,
    user_id: &str,
    quantity: i32,
    date: chrono::DateTime<chrono::Utc>,
) {
    sqlx::query(
        r#"INSERT INTO collection_entry (set_code, collector_number, language_code, foil, user_id, quantity, purchase_price, added_at)
            VALUES ($1, $2, $3, $4, $5, $6, NULL, $7)"#)
        .bind(set_code)
        .bind(collector_number)
        .bind(language_code)
        .bind(foil)
        .bind(user_id)
        .bind(quantity)
        .bind(date)
    .execute(pool)
    .await
    .unwrap();
}

pub struct CollectionEntryRow {
    pub binder_name: Option<String>,
    pub quantity: i32,
    pub purchase_price: Option<i32>,
}

pub async fn fetch_collection_entries(pool: &PgPool, user_id: &str) -> Vec<CollectionEntryRow> {
    sqlx::query_as!(
        CollectionEntryRow,
        r#"SELECT b.name AS "binder_name?", ce.quantity, ce.purchase_price FROM collection_entry ce
             LEFT JOIN binder b ON b.id = ce.binder_id
             WHERE ce.user_id = $1 ORDER BY b.name"#,
        user_id
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

pub async fn insert_card_with_scryfall_id(
    pool: &PgPool,
    set_code: &str,
    collector_number: &str,
    language_code: &str,
    name: &str,
    scryfall_id: Uuid,
) {
    sqlx::query(
        r#"INSERT INTO card (set_code, collector_number, language_code, name, rarity, scryfall_id)
            VALUES ($1, $2, $3, $4, $5, $6)"#,
    )
    .bind(set_code)
    .bind(collector_number)
    .bind(language_code)
    .bind(name)
    .bind("C")
    .bind(scryfall_id)
    .execute(pool)
    .await
    .unwrap();
}

pub async fn insert_card_without_catalog(
    pool: &PgPool,
    set_code: &str,
    collector_number: &str,
    language_code: &str,
    name: &str,
) {
    sqlx::query(
        r#"INSERT INTO card (set_code, collector_number, language_code, name, rarity, scryfall_id)
            VALUES ($1, $2, $3, $4, $5, $6)"#,
    )
    .bind(set_code)
    .bind(collector_number)
    .bind(language_code)
    .bind(name)
    .bind("C")
    .bind(Uuid::new_v4())
    .execute(pool)
    .await
    .unwrap();
}

pub async fn insert_price(pool: &PgPool, entity: CardMarketPriceEntity) {
    sqlx::query(
        r#"INSERT INTO cardmarket_price (id_produit, date, low, avg, trend, low_foil, avg_foil, trend_foil)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8)"#,
    )
    .bind(entity.id_produit)
    .bind(entity.date)
    .bind(entity.normal.low)
    .bind(entity.normal.avg)
    .bind(entity.normal.trend)
    .bind(entity.foil.low)
    .bind(entity.foil.avg)
    .bind(entity.foil.trend)
    .execute(pool)
    .await
    .unwrap();
}

pub async fn fetch_collection_price_history(
    pool: &PgPool,
    date: chrono::NaiveDate,
    user_id: &str,
) -> Vec<CollectionPriceHistoryEntity> {
    sqlx::query_as!(
        CollectionPriceHistoryEntity,
        r#"SELECT date, low, trend, avg
                FROM collection_price_history
                WHERE user_id = $1
                  AND date >= $2
                  AND date <= $3
                ORDER BY date"#,
        user_id,
        date,
        date,
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

pub async fn fetch_cardmarket_price(
    pool: &PgPool,
    id_produit: i32,
    date: chrono::NaiveDate,
) -> CardMarketPriceEntity {
    sqlx::query_as!(
        CardMarketPriceRaw,
        "SELECT id_produit, date, low, trend, avg,
                    low_foil, trend_foil, avg_foil
             FROM cardmarket_price
             WHERE id_produit = $1 AND date = $2",
        id_produit,
        date
    )
    .fetch_one(pool)
    .await
    .unwrap()
    .into()
}

pub async fn insert_collection_price_history(
    pool: &PgPool,
    date: chrono::NaiveDate,
    user_id: &str,
    low: i32,
    avg: i32,
    trend: i32,
) {
    sqlx::query(
        r#"INSERT INTO collection_price_history (date, user_id, low, avg, trend)
           VALUES ($1, $2, $3, $4, $5)"#,
    )
    .bind(date)
    .bind(user_id)
    .bind(low)
    .bind(avg)
    .bind(trend)
    .execute(pool)
    .await
    .unwrap();
}

pub async fn insert_user(pool: &PgPool, id: &str, username: &str) {
    sqlx::query(r#"INSERT INTO users (id, username) VALUES ($1, $2)"#)
        .bind(id)
        .bind(username)
        .execute(pool)
        .await
        .unwrap();
}

pub async fn insert_user_with_visibility(
    pool: &PgPool,
    id: &str,
    username: &str,
    visibility: &str,
) {
    sqlx::query(r#"INSERT INTO users (id, username, visibility) VALUES ($1, $2, $3)"#)
        .bind(id)
        .bind(username)
        .bind(visibility)
        .execute(pool)
        .await
        .unwrap();
}

pub async fn insert_rarity_filter(
    pool: &PgPool,
    user_id: &str,
    rarity: &str,
    is_open: bool,
    kept_copies: i16,
) {
    sqlx::query(
        r#"INSERT INTO collection_rarity_filters (user_id, rarity, is_open, kept_copies)
             VALUES ($1, $2, $3, $4)"#,
    )
    .bind(user_id)
    .bind(rarity)
    .bind(is_open)
    .bind(kept_copies)
    .execute(pool)
    .await
    .unwrap();
}

/// Creates the binder `name` of `user_id`, or returns the existing one's identifier.
pub async fn insert_binder(pool: &PgPool, user_id: &str, name: &str) -> Uuid {
    sqlx::query_scalar(
        r#"INSERT INTO binder (user_id, name) VALUES ($1, $2)
             ON CONFLICT (user_id, name) DO UPDATE SET name = EXCLUDED.name
             RETURNING id"#,
    )
    .bind(user_id)
    .bind(name)
    .fetch_one(pool)
    .await
    .unwrap()
}

pub async fn insert_trading_binder(pool: &PgPool, user_id: &str, binder_name: &str) {
    let binder_id = insert_binder(pool, user_id, binder_name).await;
    sqlx::query(r#"INSERT INTO trading_binders (binder_id) VALUES ($1)"#)
        .bind(binder_id)
        .execute(pool)
        .await
        .unwrap();
}

pub async fn insert_trade(
    pool: &PgPool,
    id: Uuid,
    initiator_user_id: &str,
    respondent_user_id: &str,
    status: &str,
) {
    sqlx::query(
        r#"INSERT INTO trade (id, initiator_user_id, respondent_user_id, status)
             VALUES ($1, $2, $3, $4)"#,
    )
    .bind(id)
    .bind(initiator_user_id)
    .bind(respondent_user_id)
    .bind(status)
    .execute(pool)
    .await
    .unwrap();
}

pub async fn insert_trade_with_created_at(
    pool: &PgPool,
    id: Uuid,
    initiator_user_id: &str,
    respondent_user_id: &str,
    status: &str,
    created_at: chrono::DateTime<chrono::Utc>,
) {
    sqlx::query(
        r#"INSERT INTO trade (id, initiator_user_id, respondent_user_id, status, created_at)
             VALUES ($1, $2, $3, $4, $5)"#,
    )
    .bind(id)
    .bind(initiator_user_id)
    .bind(respondent_user_id)
    .bind(status)
    .bind(created_at)
    .execute(pool)
    .await
    .unwrap();
}

pub async fn mark_trade_accepted_by_both(pool: &PgPool, id: Uuid) {
    sqlx::query(
        r#"UPDATE trade SET initiator_accepted_at = NOW(), respondent_accepted_at = NOW()
             WHERE id = $1"#,
    )
    .bind(id)
    .execute(pool)
    .await
    .unwrap();
}

pub async fn mark_trade_party_accepted(pool: &PgPool, id: Uuid, is_initiator: bool) {
    sqlx::query(
        r#"UPDATE trade
             SET initiator_accepted_at = CASE WHEN $2 THEN NOW() ELSE initiator_accepted_at END,
                 respondent_accepted_at = CASE WHEN NOT $2 THEN NOW() ELSE respondent_accepted_at END
             WHERE id = $1"#,
    )
    .bind(id)
    .bind(is_initiator)
    .execute(pool)
    .await
    .unwrap();
}

pub async fn mark_trade_party_confirmed(pool: &PgPool, id: Uuid, is_initiator: bool) {
    sqlx::query(
        r#"UPDATE trade
             SET initiator_confirmed_at = CASE WHEN $2 THEN NOW() ELSE initiator_confirmed_at END,
                 respondent_confirmed_at = CASE WHEN NOT $2 THEN NOW() ELSE respondent_confirmed_at END
             WHERE id = $1"#,
    )
    .bind(id)
    .bind(is_initiator)
    .execute(pool)
    .await
    .unwrap();
}

pub async fn mark_trade_party_rated(pool: &PgPool, id: Uuid, is_initiator: bool, rating: i16) {
    sqlx::query(
        r#"UPDATE trade
             SET initiator_rating = CASE WHEN $2 THEN $3 ELSE initiator_rating END,
                 respondent_rating = CASE WHEN NOT $2 THEN $3 ELSE respondent_rating END
             WHERE id = $1"#,
    )
    .bind(id)
    .bind(is_initiator)
    .bind(rating)
    .execute(pool)
    .await
    .unwrap();
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_trade_card(
    pool: &PgPool,
    trade_id: Uuid,
    set_code: &str,
    collector_number: &str,
    language_code: &str,
    foil: bool,
    owner_user_id: &str,
    quantity: i32,
) {
    sqlx::query(
        r#"INSERT INTO trade_card (trade_id, set_code, collector_number, language_code, foil, owner_user_id, quantity)
            VALUES ($1, $2, $3, $4, $5, $6, $7)"#)
        .bind(trade_id)
        .bind(set_code)
        .bind(collector_number)
        .bind(language_code)
        .bind(foil)
        .bind(owner_user_id)
        .bind(quantity)
    .execute(pool)
    .await
    .unwrap();
}

/// Recomputes the latest price of each Cardmarket product, which the Search and
/// `mv_last_cardmarket_prices` read: call it after inserting prices.
pub async fn refresh_latest_cardmarket_price(pool: &PgPool) {
    sqlx::query("REFRESH MATERIALIZED VIEW mv_latest_cardmarket_price")
        .execute(pool)
        .await
        .unwrap();
}

pub async fn refresh_view(pool: &PgPool) {
    // Same order as production (`refresh_after_price_import`): each view reads the previous one.
    refresh_latest_cardmarket_price(pool).await;
    sqlx::query("REFRESH MATERIALIZED VIEW mv_last_cardmarket_prices")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("REFRESH MATERIALIZED VIEW mv_card_prices")
        .execute(pool)
        .await
        .unwrap();
}
