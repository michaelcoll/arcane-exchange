-- ADR-0028: the image of a Product reference is downloaded from TCGplayer and stored by the
-- platform. `pending` is queued for the download (also after a technical failure, which is
-- retried), `stored` has its image, `not_found` is unknown to TCGplayer and never queued again.
ALTER TABLE product_reference
    ADD COLUMN image_status TEXT NOT NULL DEFAULT 'pending',
    ADD CONSTRAINT product_reference_image_status_check CHECK (
        image_status IN ('pending', 'stored', 'not_found'));
