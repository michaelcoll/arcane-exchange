-- mv_last_cardmarket_prices reads the latest price of each product from mv_latest_cardmarket_price
-- instead of aggregating the whole of `cardmarket_price` again: same key, same columns, same
-- content. mv_card_prices reads it, so both are dropped and recreated with their indexes.
DROP MATERIALIZED VIEW mv_card_prices;
DROP MATERIALIZED VIEW mv_last_cardmarket_prices;

CREATE MATERIALIZED VIEW mv_last_cardmarket_prices AS
WITH imported_card AS (SELECT DISTINCT set_code, collector_number
                       FROM card)
SELECT ic.set_code,
       ic.collector_number,
       f.foil,
       CASE WHEN f.foil THEN lp.low_foil ELSE lp.low END     AS low,
       CASE WHEN f.foil THEN lp.trend_foil ELSE lp.trend END AS trend,
       CASE WHEN f.foil THEN lp.avg_foil ELSE lp.avg END     AS avg
FROM imported_card ic
         CROSS JOIN (VALUES (FALSE), (TRUE)) AS f (foil)
         LEFT JOIN catalog_card cc
                   ON cc.set_code = ic.set_code AND cc.collector_number = ic.collector_number
         LEFT JOIN mv_latest_cardmarket_price lp ON lp.id_produit = cc.cardmarket_id;

CREATE UNIQUE INDEX mv_last_cardmarket_prices_unique ON mv_last_cardmarket_prices (set_code, collector_number, foil);

-- mv_card_prices reads mv_last_cardmarket_prices, so it is recreated: definition of 0049, unchanged.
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
