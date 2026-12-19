use crate::application::error::AppError;
use crate::application::repository::CollectionEntryRepository;
use crate::application::use_case::GetImpressionCollectionEntriesUseCase;
use crate::domain::card::ImpressionId;
use crate::domain::collection_entry::CardEntries;
use crate::domain::user::UserId;
use async_trait::async_trait;
use std::sync::Arc;

pub struct GetImpressionCollectionEntriesService {
    repository: Arc<dyn CollectionEntryRepository>,
}

impl GetImpressionCollectionEntriesService {
    pub fn new(repository: Arc<dyn CollectionEntryRepository>) -> Self {
        Self { repository }
    }
}

#[async_trait]
impl GetImpressionCollectionEntriesUseCase for GetImpressionCollectionEntriesService {
    async fn get_impression_collection_entries(
        &self,
        user_id: &UserId,
        impression: ImpressionId,
    ) -> Result<CardEntries, AppError> {
        self.repository
            .find_by_impression(user_id, &impression)
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::repository::MockCollectionEntryRepository;

    #[tokio::test]
    async fn returns_the_entries_of_the_impression_for_the_player() {
        let mut repository = MockCollectionEntryRepository::new();
        repository
            .expect_find_by_impression()
            .withf(|user_id, impression| {
                user_id.as_str() == "user_1" && impression == &ImpressionId::new("FDN", "1")
            })
            .times(1)
            .returning(|_, _| {
                Box::pin(async {
                    Ok(CardEntries {
                        reserved_normal: 3,
                        ..CardEntries::default()
                    })
                })
            });
        let service = GetImpressionCollectionEntriesService::new(Arc::new(repository));

        let entries = service
            .get_impression_collection_entries(
                &UserId::new("user_1"),
                ImpressionId::new("FDN", "1"),
            )
            .await
            .unwrap();

        assert_eq!(entries.reserved_normal, 3);
    }
}
