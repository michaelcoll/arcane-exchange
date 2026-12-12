-- The latest price of each Cardmarket product, computed once after a price import. A product
-- absent from the latest import keeps its last known price: the row is the one of its most
-- recent date, not of the most recent date of the table.
CREATE MATERIALIZED VIEW mv_latest_cardmarket_price AS
SELECT DISTINCT ON (id_produit) id_produit, low, avg, trend, low_foil, avg_foil, trend_foil
FROM cardmarket_price
ORDER BY id_produit, date DESC;

CREATE UNIQUE INDEX mv_latest_cardmarket_price_unique ON mv_latest_cardmarket_price (id_produit);
