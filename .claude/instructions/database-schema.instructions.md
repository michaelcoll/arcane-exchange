# Database Schema Guide

**Source of truth for the schema: [`docs/db.md`](../../docs/db.md)** — generated ERD (tables, columns, types, PK/FK,
indexes, constraints). Read it for column names and relations; this file only documents what the ERD cannot express.

## Invariants

- **Card identity is `(set_code, collector_number, language_code)`** — never key a card by `scryfall_id` or
  `cardmarket_id`. `foil` belongs to the _copy_, so it is part of the unique key of `collection_entry` /
  `trade_card`, never of their foreign key to `card`.
- **All prices are integers in cents**, `_foil` variants included.
- **`cardmarket_price` is append-only**: one row per product per day, never updated.
- **The materialized views are stale by design and read-only.** `mv_card_prices` is collection-gated (one row per
  card, finish, language, player and binder; readers must re-sum the rows of a card, and use `DISTINCT` for offers);
  `mv_last_cardmarket_prices` is keyed `(set_code, collector_number, foil)` without `language_code`,
  because a Cardmarket price doesn't depend on the language. The Cardmarket id lives only on `catalog_card` (one
  per impression).
- **`mv_latest_cardmarket_price` is the latest price of each Cardmarket product**: one row per `id_produit`, the one of
  its most recent date, so a product absent from the last import keeps its last known price. The Search reads it
  (joined on `catalog_card.cardmarket_id`); it is only recomputed by a price import.
- **`mv_last_cardmarket_prices` reads `mv_latest_cardmarket_price`** instead of aggregating `cardmarket_price`
  itself; the Search and the price views rely on it.
- **Refresh order is load-bearing**: `mv_latest_cardmarket_price`, then `mv_last_cardmarket_prices`, then
  `mv_card_prices`, each reading the one before. Get it wrong and the next views silently serve prices one cycle
  stale — no error either way. `CardPricesViewRepositoryAdapter` is the single place doing it, in two operations:
  `refresh_after_price_import()` refreshes the three, and only the price import calls it; `refresh()` refreshes the
  last two and never `mv_latest_cardmarket_price`, for every flow that imports cards or changes a collection.
  A view that fails is logged and does not stop the next ones; the first failure is returned.
- `REFRESH MATERIALIZED VIEW CONCURRENTLY` requires a unique index — keep `mv_card_prices_unique` (and
  `mv_latest_cardmarket_price_unique`) if the view changes.
- **A trade reads `mv_last_cardmarket_prices` directly** (joined on `trade_card`, whose own `foil` supplies the
  finish) rather than the collection-gated `mv_card_prices`, so a trade still shows a card's price after its owner
  removes the card from their collection.
- **One active trade per pair of players is enforced by the data**: the partial unique index
  `trade_one_active_per_pair` is keyed on `(LEAST, GREATEST)` of the two user ids, so it ignores direction, and it only
  covers `PENDING`/`ONE_ACCEPTED`/`FULLY_ACCEPTED`. The active-status list in `create_or_find_active`'s fallback
  `SELECT` must stay identical to the index predicate, or a conflicting insert finds nothing to return.
- **Who abandoned a trade follows the paired per-party columns (ADR-0004)**: `trade.initiator_abandoned_at` /
  `respondent_abandoned_at`, both nullable. A voluntary abandon sets the abandoning party's column; the automatic
  abandon (cards reserved by another trade, `apply_transition`) and every trade abandoned before migration 0032 leave
  both `NULL` — "nobody abandoned", which is what forbids rating such a trade.
- **Card reservation is derived, not stored**: a card is reserved when it appears in `trade_card` of a non-terminal
  trade.
- **`v_tradable_entry` is the only source of what a player actually offers**, derived from `users.visibility`,
  `trading_binders` and `collection_rarity_filters`. It deducts `kept_copies` **per `collection_entry` row (per
  binder)**, not once per aggregated card total — this must stay numerically identical to the "Proposés" counter of
  `/collection/trade-settings/rarities`, or a card split across several checked binders offers more copies for trade
  than the profile screen announces.

## Changing the schema

1. Add `backend/migrations/NNNN_description.sql` (4-digit sequence, forward-only — no down migrations). Applied at startup.
2. If a view's shape changes, drop and recreate it in the same migration — dropping it drops its indexes too, so
   recreate them (`mv_card_prices_unique` in particular).
3. Run `mise run migrate`, then `mise run rebuild-db-doc` (regenerates `docs/db.md`) and `mise run sqlx-prepare`, and
   commit `docs/db.md`, `docs/erdify.lock` and `backend/.sqlx`; `mise run checks` fails if any is stale. The doc
   check compares the live dev database, so a pending migration makes it report a stale `docs/db.md` that is not.
