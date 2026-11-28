-- ADR-0028: a Product reference is a sealed product as sold in the trade, loaded every day from
-- MTGJSON. Its identity is the MTGJSON uuid. The external ids are optional: without a TCGplayer id
-- there is no image, without a Cardmarket id there is no sealed value.
CREATE TABLE product_reference
(
    id                    UUID        NOT NULL PRIMARY KEY,
    set_code              VARCHAR(6)  NOT NULL REFERENCES set_name (set_code),
    product_type          VARCHAR(30) NOT NULL,
    name                  TEXT        NOT NULL,
    tcgplayer_product_id  INTEGER,
    cardmarket_product_id INTEGER,
    -- A reference that left MTGJSON while a purchase is linked to it is kept, out of the selector.
    removed               BOOLEAN     NOT NULL DEFAULT FALSE,
    CONSTRAINT product_reference_product_type_check CHECK (
        product_type IN ('BOOSTER', 'DISPLAY', 'BUNDLE', 'PRERELEASE_PACK', 'PRECONSTRUCTED_DECK'))
);

CREATE INDEX product_reference_set_idx ON product_reference (set_code);

-- A linked purchase keeps its own type, set and name: they are copied from the reference.
ALTER TABLE purchase
    ADD COLUMN product_reference_id UUID REFERENCES product_reference (id);
