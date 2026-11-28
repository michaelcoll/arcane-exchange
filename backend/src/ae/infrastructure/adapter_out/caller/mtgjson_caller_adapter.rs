use crate::application::caller::{MtgJsonCaller, MtgJsonSealedProduct};
use crate::application::error::{AppError, InfraError};
use crate::infrastructure::adapter_out::caller::dto::MtgJsonSetList;
use crate::infrastructure::adapter_out::caller::http;
use async_trait::async_trait;

/// Reads the sealed products of every set in `SetList.json` of MTGJSON (~12 MB, one request).
pub struct MtgJsonCallerAdapter {
    client: reqwest::Client,
    mtgjson_base_url: String,
}

impl MtgJsonCallerAdapter {
    pub fn new(mtgjson_base_url: impl Into<String>) -> Self {
        Self {
            client: http::client(),
            mtgjson_base_url: mtgjson_base_url.into(),
        }
    }
}

#[async_trait]
impl MtgJsonCaller for MtgJsonCallerAdapter {
    #[tracing::instrument(name = "mtgjson.get_sealed_products", skip_all, fields(sentry.op = "http.client"))]
    async fn get_sealed_products(&self) -> Result<Vec<MtgJsonSealedProduct>, AppError> {
        let url = format!("{}/api/v5/SetList.json", self.mtgjson_base_url);
        let response = http::get_unless_not_found(&self.client, &url)
            .await?
            .ok_or_else(|| InfraError::CallError(format!("GET {url} answered 404")))?;
        let set_list: MtgJsonSetList = response.json().await?;

        Ok(set_list
            .data
            .into_iter()
            .flat_map(|set| set.into_sealed_products())
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    const SET_LIST: &str = r#"{
      "meta": {"date": "2026-11-28"},
      "data": [
        {
          "code": "FDN",
          "name": "Foundations",
          "sealedProduct": [
            {
              "category": "booster_box",
              "identifiers": {"tcgplayerProductId": "27257", "mcmId": "210128", "scgId": "x"},
              "name": "Foundations Play Booster Box",
              "subtype": "play",
              "uuid": "d1c206a4-0452-551a-bc1a-d40859631ade"
            },
            {
              "category": "deck",
              "identifiers": {},
              "name": "A deck",
              "uuid": "582315ea-2b38-5903-ae7b-1c0baded64dc"
            }
          ]
        },
        {"code": "DSK", "name": "Duskmourn"}
      ]
    }"#;

    #[tokio::test]
    async fn the_sealed_products_of_every_set_are_read_with_their_external_ids() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/v5/SetList.json"))
            .respond_with(ResponseTemplate::new(200).set_body_string(SET_LIST))
            .mount(&server)
            .await;

        let products = MtgJsonCallerAdapter::new(server.uri())
            .get_sealed_products()
            .await
            .unwrap();

        assert_eq!(
            products,
            vec![
                MtgJsonSealedProduct {
                    uuid: Uuid::parse_str("d1c206a4-0452-551a-bc1a-d40859631ade").unwrap(),
                    set_code: "FDN".to_string(),
                    category: "booster_box".to_string(),
                    subtype: Some("play".to_string()),
                    name: "Foundations Play Booster Box".to_string(),
                    tcgplayer_product_id: Some(27257),
                    cardmarket_product_id: Some(210128),
                },
                MtgJsonSealedProduct {
                    uuid: Uuid::parse_str("582315ea-2b38-5903-ae7b-1c0baded64dc").unwrap(),
                    set_code: "FDN".to_string(),
                    category: "deck".to_string(),
                    subtype: None,
                    name: "A deck".to_string(),
                    tcgplayer_product_id: None,
                    cardmarket_product_id: None,
                },
            ]
        );
    }

    #[tokio::test]
    async fn a_server_error_is_an_error() {
        let server = MockServer::start().await;
        Mock::given(path("/api/v5/SetList.json"))
            .respond_with(ResponseTemplate::new(503))
            .mount(&server)
            .await;

        let result = MtgJsonCallerAdapter::new(server.uri())
            .get_sealed_products()
            .await;

        assert!(result.is_err());
    }
}
