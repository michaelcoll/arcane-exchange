use crate::application::caller::TcgPlayerCaller;
use crate::application::error::{AppError, InfraError};
use crate::infrastructure::adapter_out::caller::http;
use crate::infrastructure::adapter_out::caller::image_encoding::jpeg_to_webp;
use async_trait::async_trait;
use reqwest::StatusCode;

/// Reads the product images of the TCGplayer CDN, a public but undocumented one (ADR-0023).
pub struct TcgPlayerCallerAdapter {
    client: reqwest::Client,
    cdn_base_url: String,
}

impl TcgPlayerCallerAdapter {
    pub fn new(cdn_base_url: impl Into<String>) -> Self {
        Self {
            client: http::client(),
            cdn_base_url: cdn_base_url.into(),
        }
    }
}

#[async_trait]
impl TcgPlayerCaller for TcgPlayerCallerAdapter {
    #[tracing::instrument(name = "tcgplayer.get_product_image", skip_all, fields(sentry.op = "http.client"))]
    async fn get_product_image(&self, product_id: u32) -> Result<Option<Vec<u8>>, AppError> {
        let url = format!(
            "{}/product/{product_id}_in_1000x1000.jpg",
            self.cdn_base_url
        );
        let response = self.client.get(&url).send().await?;
        // The CDN answers 403, not 404, for an image it does not have.
        if response.status() == StatusCode::FORBIDDEN {
            return Ok(None);
        }
        let Some(response) = http::check_status(&url, response)? else {
            return Ok(None);
        };
        let jpeg = response.bytes().await?;
        let webp = tokio::task::spawn_blocking(move || jpeg_to_webp(&jpeg))
            .await
            .map_err(|e| InfraError::CallError(format!("WebP encoding task failed: {e}")))??;
        Ok(Some(webp))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::card_image::webp_width;
    use wiremock::matchers::path;
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn jpeg(width: u32) -> Vec<u8> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(width, width)
            .write_to(&mut bytes, image::ImageFormat::Jpeg)
            .unwrap();
        bytes.into_inner()
    }

    #[tokio::test]
    async fn the_1000_px_image_of_the_product_is_converted_to_webp() {
        let server = MockServer::start().await;
        Mock::given(path("/product/27257_in_1000x1000.jpg"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(jpeg(64)))
            .mount(&server)
            .await;

        let image = TcgPlayerCallerAdapter::new(server.uri())
            .get_product_image(27257)
            .await
            .unwrap()
            .unwrap();

        assert_eq!(webp_width(&image), Some(64));
    }

    #[tokio::test]
    async fn an_unknown_product_has_no_image() {
        let server = MockServer::start().await;
        Mock::given(path("/product/1_in_1000x1000.jpg"))
            .respond_with(ResponseTemplate::new(404))
            .mount(&server)
            .await;

        let image = TcgPlayerCallerAdapter::new(server.uri())
            .get_product_image(1)
            .await
            .unwrap();

        assert_eq!(image, None);
    }

    #[tokio::test]
    async fn a_forbidden_image_is_a_missing_one() {
        let server = MockServer::start().await;
        Mock::given(path("/product/78307_in_1000x1000.jpg"))
            .respond_with(ResponseTemplate::new(403))
            .mount(&server)
            .await;

        let image = TcgPlayerCallerAdapter::new(server.uri())
            .get_product_image(78307)
            .await
            .unwrap();

        assert_eq!(image, None);
    }

    #[tokio::test]
    async fn a_server_error_is_a_technical_failure() {
        let server = MockServer::start().await;
        Mock::given(path("/product/1_in_1000x1000.jpg"))
            .respond_with(ResponseTemplate::new(503))
            .mount(&server)
            .await;

        let result = TcgPlayerCallerAdapter::new(server.uri())
            .get_product_image(1)
            .await;

        assert!(result.is_err());
    }
}
