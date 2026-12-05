-- The Cardmarket id lives in `catalog_card`, one per impression (0049). No view reads
-- `card.cardmarket_id` any more, nothing writes it.
ALTER TABLE card
    DROP COLUMN cardmarket_id;
