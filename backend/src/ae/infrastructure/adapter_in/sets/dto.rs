use crate::domain::product_reference::ProductReference;
use crate::infrastructure::adapter_in::purchase::dto::SealedProductTypeParam;
use serde::Serialize;
use ts_rs::TS;
use utoipa::ToSchema;

#[derive(Debug, Serialize, TS, ToSchema)]
#[serde(rename = "ProductReference")]
#[ts(export)]
pub struct ProductReferenceResponse {
    pub id: String,
    pub product_type: SealedProductTypeParam,
    /// The English name.
    pub name: String,
}

impl From<ProductReference> for ProductReferenceResponse {
    fn from(reference: ProductReference) -> Self {
        Self {
            id: reference.id.to_string(),
            product_type: reference.product_type.into(),
            name: reference.name,
        }
    }
}
