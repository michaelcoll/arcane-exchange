-- mv_card_prices has one row per card, finish, language, player and binder, plus one for the copies
-- in no binder. Whoever reads the view filters the rows, then sums the rows of a card.
--
-- The purchase price is exposed as the total paid (purchase_total) and the number of copies priced
-- (priced_quantity), from which readers compute the average once the rows are summed. The quantity
-- is the uncapped count of copies: readers cap the sum.
DROP MATERIALIZED VIEW mv_card_prices;

CREATE MATERIALIZED VIEW mv_card_prices AS
WITH aggregated_entry AS (
    SELECT collection_entry.set_code,
           collection_entry.collector_number,
           collection_entry.language_code,
           collection_entry.foil,
           collection_entry.user_id,
           collection_entry.binder_id,
           sum(collection_entry.quantity)                                                               AS quantity,
           sum(collection_entry.purchase_price::bigint * collection_entry.quantity)                     AS purchase_total,
           COALESCE(sum(collection_entry.quantity) FILTER (WHERE collection_entry.purchase_price IS NOT NULL),
                    0)                                                                                  AS priced_quantity,
           min(collection_entry.added_at)                                                               AS added_at
    FROM collection_entry
    GROUP BY collection_entry.set_code, collection_entry.collector_number, collection_entry.language_code,
             collection_entry.foil, collection_entry.user_id, collection_entry.binder_id
)
SELECT c.set_code,
       c.collector_number,
       c.language_code,
       ce.foil,
       c.name,
       c.rarity,
       c.scryfall_id,
       ce.user_id,
       ce.binder_id,
       ce.quantity,
       ce.purchase_total,
       ce.priced_quantity,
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

-- A concurrent refresh needs a unique index on every row: the copies in no binder (`binder_id` NULL)
-- form a single group.
CREATE UNIQUE INDEX mv_card_prices_unique
    ON mv_card_prices (set_code, collector_number, language_code, foil, user_id, binder_id) NULLS NOT DISTINCT;

CREATE INDEX idx_mv_card_prices_name_trgm
    ON mv_card_prices USING GIN (name gin_trgm_ops);
