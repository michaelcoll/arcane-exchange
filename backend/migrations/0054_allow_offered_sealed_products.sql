-- A sealed product the player was offered costs 0. A single card bought on its own never does.
ALTER TABLE purchase
    DROP CONSTRAINT purchase_amount_positive,
    ADD CONSTRAINT purchase_amount_check
        CHECK (amount_cents > 0 OR (amount_cents = 0 AND kind = 'sealed_product'));
