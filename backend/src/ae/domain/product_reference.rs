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
}
