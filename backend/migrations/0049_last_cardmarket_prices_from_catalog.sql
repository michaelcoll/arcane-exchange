-- mv_last_cardmarket_prices reads the Cardmarket id from `catalog_card`, one per impression. `card`
-- has one row per language and their ids can diverge, which would give two rows for the same key
-- and fail the REFRESH CONCURRENTLY.
DROP MATERIALIZED VIEW mv_card_prices;
DROP MATERIALIZED VIEW mv_last_cardmarket_prices;

CREATE MATERIALIZED VIEW mv_last_cardmarket_prices AS
WITH imported_card AS (SELECT DISTINCT set_code, collector_number
                       FROM card),
     last_price AS (SELECT id_produit, MAX(date) AS last_date
                    FROM cardmarket_price
                    GROUP BY id_produit)
SELECT ic.set_code,
       ic.collector_number,
       f.foil,
       CASE WHEN f.foil THEN cmp.low_foil ELSE cmp.low END     AS low,
       CASE WHEN f.foil THEN cmp.trend_foil ELSE cmp.trend END AS trend,
       CASE WHEN f.foil THEN cmp.avg_foil ELSE cmp.avg END     AS avg
FROM imported_card ic
         CROSS JOIN (VALUES (FALSE), (TRUE)) AS f (foil)
         LEFT JOIN catalog_card cc
                   ON cc.set_code = ic.set_code AND cc.collector_number = ic.collector_number
         LEFT JOIN last_price lp ON lp.id_produit = cc.cardmarket_id
         LEFT JOIN cardmarket_price cmp ON cmp.id_produit = cc.cardmarket_id AND cmp.date = lp.last_date;

CREATE UNIQUE INDEX mv_last_cardmarket_prices_unique ON mv_last_cardmarket_prices (set_code, collector_number, foil);

-- mv_card_prices reads mv_last_cardmarket_prices, so it is recreated: definition of 0036, unchanged.
CREATE MATERIALIZED VIEW mv_card_prices AS
WITH aggregated_entry AS (
    SELECT collection_entry.set_code,
           collection_entry.collector_number,
           collection_entry.language_code,
           collection_entry.foil,
           collection_entry.user_id,
           LEAST(sum(collection_entry.quantity), 255::bigint)::integer                                         AS quantity,
           (sum(collection_entry.purchase_price::bigint * collection_entry.quantity)::bigint /
            NULLIF(sum(collection_entry.quantity) FILTER (WHERE collection_entry.purchase_price IS NOT NULL),
                   0))::integer                                                                                AS purchase_price,
           min(collection_entry.added_at)                                                                      AS added_at
    FROM collection_entry
    GROUP BY collection_entry.set_code, collection_entry.collector_number, collection_entry.language_code,
             collection_entry.foil, collection_entry.user_id
)
SELECT c.set_code,
       c.collector_number,
       c.language_code,
       ce.foil,
       c.name,
       c.rarity,
       c.scryfall_id,
       ce.user_id,
       ce.quantity,
       ce.purchase_price,
       ce.added_at,
       lcp.low,
       lcp.trend,
       lcp.avg
FROM card c
         JOIN aggregated_entry ce
              ON c.set_code::text = ce.set_code::text AND c.collector_number::text = ce.collector_number::text AND
                 c.language_code::text = ce.language_code::text
         LEFT JOIN mv_last_cardmarket_prices lcp
                   ON c.set_code = lcp.set_code AND c.collector_number = lcp.collector_number AND ce.foil = lcp.foil;

CREATE UNIQUE INDEX mv_card_prices_unique
    ON mv_card_prices (set_code, collector_number, language_code, foil, user_id);

CREATE INDEX idx_mv_card_prices_name_trgm
    ON mv_card_prices USING GIN (name gin_trgm_ops);
