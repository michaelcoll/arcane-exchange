use crate::application::error::AppError;
use crate::application::repository::CardPricesViewRepository;
use crate::application::use_case::GetCardOffersUseCase;
use crate::domain::card::CollectionEntry;
use crate::domain::card_offer::{CardOfferSortField, CardOffersQuery};
use crate::domain::pagination::{PageRequest, Paginated};
use crate::domain::user::UserId;
use async_trait::async_trait;
use std::sync::Arc;

/// Only the first few offers for a given card are ever useful to a buyer, so pagination depth
/// stays shallow here — unlike the collection or search endpoints.
pub(crate) const CARD_OFFERS_MAX_OFFSET: u32 = 60;

pub struct CardOfferService {
    repository: Arc<dyn CardPricesViewRepository>,
}

impl CardOfferService {
    pub fn new(repository: Arc<dyn CardPricesViewRepository>) -> Self {
        Self { repository }
    }
}

#[async_trait]
impl GetCardOffersUseCase for CardOfferService {
    async fn get_card_offers(
        &self,
        user_id: &UserId,
        query: CardOffersQuery,
        sort_by: CardOfferSortField,
        page_request: PageRequest,
    ) -> Result<Paginated<CollectionEntry>, AppError> {
        let pagination = page_request.paginate(CARD_OFFERS_MAX_OFFSET)?;

        self.repository
            .get_offers(user_id, &query, sort_by, pagination)
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::error::{AppError, InfraError};
    use crate::application::repository::MockCardPricesViewRepository;
    use crate::domain::card::ImpressionId;
    use crate::domain::error::FunctionalError;

    fn query() -> CardOffersQuery {
        CardOffersQuery {
            impression: ImpressionId::new("FDN", "1"),
            language_code: None,
            foil: None,
        }
    }

    fn empty_page(mock_repo: &mut MockCardPricesViewRepository) {
        mock_repo
            .expect_get_offers()
            .returning(|_, _, _, pagination| {
                Box::pin(async move {
                    Ok(Paginated {
                        items: vec![],
                        total: 0,
                        pagination,
                    })
                })
            });
    }

    #[tokio::test]
    async fn returns_an_empty_page_without_looking_the_card_up() {
        // No `exists` expectation: mockall panics if the service asks whether the card exists.
        let mut mock_repo = MockCardPricesViewRepository::new();
        empty_page(&mut mock_repo);

        let service = CardOfferService::new(Arc::new(mock_repo));
        let result = service
            .get_card_offers(
                &UserId::new("user-1"),
                query(),
                CardOfferSortField::SellingPrice,
                PageRequest::default(),
            )
            .await
            .unwrap();

        assert!(result.items.is_empty());
        assert_eq!(result.total, 0);
    }

    #[tokio::test]
    async fn accepts_an_offset_at_the_card_offers_limit() {
        let mut mock_repo = MockCardPricesViewRepository::new();
        empty_page(&mut mock_repo);

        let service = CardOfferService::new(Arc::new(mock_repo));
        // 3 * 20 = 60, exactly CARD_OFFERS_MAX_OFFSET.
        let result = service
            .get_card_offers(
                &UserId::new("user-1"),
                query(),
                CardOfferSortField::SellingPrice,
                PageRequest {
                    page: 3,
                    page_size: 20,
                },
            )
            .await
            .unwrap();

        assert_eq!(result.pagination.offset(), CARD_OFFERS_MAX_OFFSET);
    }

    #[tokio::test]
    async fn rejects_an_offset_beyond_the_card_offers_limit() {
        // No expectation set: mockall panics if the repository is called at all.
        let service = CardOfferService::new(Arc::new(MockCardPricesViewRepository::new()));

        let result = service
            .get_card_offers(
                &UserId::new("user-1"),
                query(),
                CardOfferSortField::SellingPrice,
                PageRequest {
                    page: 4,
                    page_size: 20,
                },
            )
            .await;

        match result {
            Err(AppError::Functional(FunctionalError::PaginationTooDeep {
                requested_offset: 80,
                max: CARD_OFFERS_MAX_OFFSET,
            })) => {}
            other => panic!("Expected PaginationTooDeep, got {:?}", other),
        }
    }

    #[tokio::test]
    async fn rejects_a_page_size_above_the_max() {
        let service = CardOfferService::new(Arc::new(MockCardPricesViewRepository::new()));

        let result = service
            .get_card_offers(
                &UserId::new("user-1"),
                query(),
                CardOfferSortField::SellingPrice,
                PageRequest {
                    page: 0,
                    page_size: 101,
                },
            )
            .await;

        match result {
            Err(AppError::Functional(FunctionalError::InvalidPageSize {
                requested: 101, ..
            })) => {}
            other => panic!("Expected InvalidPageSize, got {:?}", other),
        }
    }

    #[tokio::test]
    async fn propagates_get_offers_error() {
        let mut mock_repo = MockCardPricesViewRepository::new();
        mock_repo.expect_get_offers().returning(|_, _, _, _| {
            Box::pin(async {
                Err(AppError::Infra(InfraError::RepositoryError(
                    "db error".to_string(),
                )))
            })
        });

        let service = CardOfferService::new(Arc::new(mock_repo));
        let result = service
            .get_card_offers(
                &UserId::new("user-1"),
                query(),
                CardOfferSortField::SellingPrice,
                PageRequest::default(),
            )
            .await;

        assert!(result.is_err());
    }
}
