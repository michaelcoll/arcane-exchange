use crate::application::date_range::resolve_date_range;
use crate::application::error::AppError;
use crate::application::repository::{CardMarketPriceRepository, CatalogRepository};
use crate::application::use_case::GetCardPriceHistoryUseCase;
use crate::domain::card::ImpressionId;
use crate::domain::error::FunctionalError;
use crate::domain::price::PriceHistoryEntry;
use async_trait::async_trait;
use chrono::NaiveDate;
use std::sync::Arc;

pub struct CardPriceHistoryService {
    catalog_repository: Arc<dyn CatalogRepository>,
    cardmarket_price_repository: Arc<dyn CardMarketPriceRepository>,
}

impl CardPriceHistoryService {
    pub fn new(
        catalog_repository: Arc<dyn CatalogRepository>,
        cardmarket_price_repository: Arc<dyn CardMarketPriceRepository>,
    ) -> Self {
        Self {
            catalog_repository,
            cardmarket_price_repository,
        }
    }
}

#[async_trait]
impl GetCardPriceHistoryUseCase for CardPriceHistoryService {
    async fn get_card_price_history(
        &self,
        impression: ImpressionId,
        foil: bool,
        start_date: Option<NaiveDate>,
        end_date: Option<NaiveDate>,
    ) -> Result<Vec<PriceHistoryEntry>, AppError> {
        let (start_date, end_date) = resolve_date_range(start_date, end_date)?;

        let impression = impression.without_leading_zeros();
        let Some(catalog_card) = self.catalog_repository.find(&impression).await? else {
            return Err(FunctionalError::CardNotFound.into());
        };

        let Some(cardmarket_id) = catalog_card.cardmarket_id else {
            return Ok(vec![]);
        };

        self.cardmarket_price_repository
            .find_by_id_and_date_range(cardmarket_id, foil, start_date, end_date)
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::error::InfraError;
    use crate::application::repository::{MockCardMarketPriceRepository, MockCatalogRepository};
    use crate::domain::catalog::CatalogCard;
    use crate::domain::price::{Price, PriceGuide};
    use crate::domain::rarity_code::RarityCode;
    use chrono::NaiveDate;
    use uuid::Uuid;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn impression() -> ImpressionId {
        ImpressionId::new("MKM", "12")
    }

    fn catalog_with(cardmarket_id: Option<u32>) -> MockCatalogRepository {
        let mut catalog = MockCatalogRepository::new();
        catalog.expect_find().returning(move |impression| {
            let found = CatalogCard {
                impression: impression.clone(),
                rarity: RarityCode::R,
                name: "Sample Card".to_string(),
                french_name: None,
                scryfall_id: Uuid::from_u128(7),
                cardmarket_id,
                image_url: None,
            };
            Box::pin(async move { Ok(Some(found)) })
        });
        catalog
    }

    fn service(
        catalog: MockCatalogRepository,
        prices: MockCardMarketPriceRepository,
    ) -> CardPriceHistoryService {
        CardPriceHistoryService::new(Arc::new(catalog), Arc::new(prices))
    }

    #[tokio::test]
    async fn returns_history_of_the_catalog_cardmarket_product() {
        let mut mock_price_repo = MockCardMarketPriceRepository::new();
        mock_price_repo
            .expect_find_by_id_and_date_range()
            .withf(|id_product, foil, start, end| {
                *id_product == 42
                    && !*foil
                    && *start == date(2025, 1, 1)
                    && *end == date(2025, 1, 31)
            })
            .returning(|_, _, _, _| {
                Box::pin(async {
                    Ok(vec![PriceHistoryEntry {
                        date: date(2025, 1, 15),
                        price_guide: PriceGuide {
                            low: Price { value: Some(100) },
                            trend: Price { value: Some(150) },
                            avg: Price { value: Some(130) },
                        },
                    }])
                })
            });

        let result = service(catalog_with(Some(42)), mock_price_repo)
            .get_card_price_history(
                impression(),
                false,
                Some(date(2025, 1, 1)),
                Some(date(2025, 1, 31)),
            )
            .await;

        let entries = result.unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].price_guide.low.value, Some(100));
    }

    #[tokio::test]
    async fn looks_the_impression_up_by_its_number_without_leading_zeros() {
        let mut catalog = MockCatalogRepository::new();
        catalog
            .expect_find()
            .withf(|impression| *impression == ImpressionId::new("MKM", "12"))
            .times(1)
            .returning(|_| Box::pin(async { Ok(None) }));

        let result = service(catalog, MockCardMarketPriceRepository::new())
            .get_card_price_history(ImpressionId::new("MKM", "012"), false, None, None)
            .await;

        assert!(matches!(
            result,
            Err(AppError::Functional(FunctionalError::CardNotFound))
        ));
    }

    #[tokio::test]
    async fn reads_the_foil_series_when_foil() {
        let mut mock_price_repo = MockCardMarketPriceRepository::new();
        mock_price_repo
            .expect_find_by_id_and_date_range()
            .withf(|_, foil, _, _| *foil)
            .returning(|_, _, _, _| Box::pin(async { Ok(vec![]) }));

        let result = service(catalog_with(Some(42)), mock_price_repo)
            .get_card_price_history(impression(), true, None, None)
            .await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn returns_card_not_found_when_impression_absent_from_the_catalog() {
        let mut catalog = MockCatalogRepository::new();
        catalog
            .expect_find()
            .returning(|_| Box::pin(async { Ok(None) }));

        let result = service(catalog, MockCardMarketPriceRepository::new())
            .get_card_price_history(impression(), false, None, None)
            .await;

        match result.unwrap_err() {
            AppError::Functional(FunctionalError::CardNotFound) => {}
            other => panic!("Expected CardNotFound, got {:?}", other),
        }
    }

    #[tokio::test]
    async fn returns_empty_vec_when_impression_has_no_cardmarket_product() {
        // find_by_id_and_date_range must never be called: no expectation set on the mock,
        // mockall panics if it is called unexpectedly.
        let result = service(catalog_with(None), MockCardMarketPriceRepository::new())
            .get_card_price_history(impression(), false, None, None)
            .await;

        assert!(result.unwrap().is_empty());
    }

    #[tokio::test]
    async fn returns_error_when_start_after_end() {
        let result = service(
            MockCatalogRepository::new(),
            MockCardMarketPriceRepository::new(),
        )
        .get_card_price_history(
            impression(),
            false,
            Some(date(2025, 2, 1)),
            Some(date(2025, 1, 1)),
        )
        .await;

        match result.unwrap_err() {
            AppError::Functional(FunctionalError::WrongFormat(msg)) => {
                assert_eq!(msg, "start_date must be before or equal to end_date");
            }
            other => panic!("Expected WrongFormat, got {:?}", other),
        }
    }

    #[tokio::test]
    async fn defaults_to_last_30_days_when_no_dates_provided() {
        use chrono::{Days, Utc};

        let today = Utc::now().date_naive();
        let expected_start = today - Days::new(30);

        let mut mock_price_repo = MockCardMarketPriceRepository::new();
        mock_price_repo
            .expect_find_by_id_and_date_range()
            .withf(move |_, _, start, end| *start == expected_start && *end == today)
            .returning(|_, _, _, _| Box::pin(async { Ok(vec![]) }));

        let result = service(catalog_with(Some(1)), mock_price_repo)
            .get_card_price_history(impression(), false, None, None)
            .await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn propagates_repository_error() {
        let mut mock_price_repo = MockCardMarketPriceRepository::new();
        mock_price_repo
            .expect_find_by_id_and_date_range()
            .returning(|_, _, _, _| {
                Box::pin(async {
                    Err(AppError::Infra(InfraError::RepositoryError(
                        "db error".to_string(),
                    )))
                })
            });

        let result = service(catalog_with(Some(1)), mock_price_repo)
            .get_card_price_history(
                impression(),
                false,
                Some(date(2025, 1, 1)),
                Some(date(2025, 1, 31)),
            )
            .await;

        match result.unwrap_err() {
            AppError::Infra(InfraError::RepositoryError(msg)) => assert_eq!(msg, "db error"),
            other => panic!("Expected RepositoryError, got {:?}", other),
        }
    }
}
