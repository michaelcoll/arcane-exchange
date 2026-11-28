use crate::domain::purchase::SealedProductType;
use crate::domain::set_name::SetCode;
use uuid::Uuid;

/// A sealed product as sold in the trade, independent of any purchase (ADR-0028).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProductReference {
    /// The MTGJSON uuid.
    pub id: Uuid,
    pub set_code: SetCode,
    pub product_type: SealedProductType,
    /// The English name.
    pub name: String,
    pub tcgplayer_product_id: Option<u32>,
    pub cardmarket_product_id: Option<u32>,
    /// Written by the image enrichment only, never by the refresh of the references.
    pub image_status: ProductImageStatus,
}

/// Where the image of a Product reference stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProductImageStatus {
    /// Not downloaded yet, or the last attempt failed technically: it is queued again.
    Pending,
    /// The platform stores the image.
    Stored,
    /// TCGplayer does not have the image: it is never queued again.
    NotFound,
}

impl ProductImageStatus {
    /// The value stored in `product_reference.image_status`.
    pub fn as_str(self) -> &'static str {
        match self {
            ProductImageStatus::Pending => "pending",
            ProductImageStatus::Stored => "stored",
            ProductImageStatus::NotFound => "not_found",
        }
    }

    pub fn from_str_opt(value: &str) -> Option<Self> {
        match value {
            "pending" => Some(ProductImageStatus::Pending),
            "stored" => Some(ProductImageStatus::Stored),
            "not_found" => Some(ProductImageStatus::NotFound),
            _ => None,
        }
    }
}

/// The file the image of the reference `id` is stored under: `{id}.webp`. Never derived from an
/// external id.
pub fn product_image_file_name(id: Uuid) -> String {
    format!("{id}.webp")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_image_file_is_named_after_the_reference() {
        let id = Uuid::from_u128(0x0123_4567_89ab_cdef_0123_4567_89ab_cdef);
        assert_eq!(
            product_image_file_name(id),
            "01234567-89ab-cdef-0123-456789abcdef.webp"
        );
    }
}
