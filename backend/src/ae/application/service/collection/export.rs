use crate::application::error::AppError;
use crate::application::manabox_csv::write_cards;
use crate::application::repository::{CardImportRepository, CollectionEntryRepository};
use crate::application::use_case::ExportCollectionUseCase;
use crate::domain::error::FunctionalError;
use crate::domain::user::User;
use async_trait::async_trait;
use std::sync::Arc;

pub struct ExportCollectionService {
    card_import_repository: Arc<dyn CardImportRepository>,
    collection_entry_repository: Arc<dyn CollectionEntryRepository>,
}

impl ExportCollectionService {
    pub fn new(
        card_import_repository: Arc<dyn CardImportRepository>,
        collection_entry_repository: Arc<dyn CollectionEntryRepository>,
    ) -> Self {
        Self {
            card_import_repository,
            collection_entry_repository,
        }
    }
}

#[async_trait]
impl ExportCollectionUseCase for ExportCollectionService {
    async fn export_collection(&self, user: &User) -> Result<String, AppError> {
        // An import empties the Collection then fills it by batches: read meanwhile, the export
        // would be cut short. The imports are read around the entries to catch one that started,
        // even one that also ended, during the read.
        let before = self.card_import_repository.list_by_user(&user.id).await?;
        if before.iter().any(|import| import.status.is_active()) {
            return Err(FunctionalError::ImportAlreadyRunning.into());
        }

        let cards = self
            .collection_entry_repository
            .find_all_for_export(&user.id)
            .await?;

        let after = self.card_import_repository.list_by_user(&user.id).await?;
        let latest_changed =
            before.first().map(|import| &import.id) != after.first().map(|import| &import.id);
        if latest_changed || after.iter().any(|import| import.status.is_active()) {
            return Err(FunctionalError::ImportAlreadyRunning.into());
        }

        write_cards(&cards)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::exported_card::ExportedCard;
    use crate::application::repository::{MockCardImportRepository, MockCollectionEntryRepository};
    use crate::domain::card_import::{CardImport, CardImportId, CardImportStatus};
    use crate::domain::language_code::LanguageCode;
    use crate::domain::rarity_code::RarityCode;
    use crate::domain::set_name::SetCode;
    use chrono::{TimeZone, Utc};
    use uuid::Uuid;

    fn import_in(id: u128, status: CardImportStatus) -> CardImport {
        CardImport {
            id: CardImportId::from(Uuid::from_u128(id)),
            user_id: User::for_testing().id,
            status,
            source_lines: 0,
            total_lines: 0,
            processed_lines: 0,
            line_errors: vec![],
            line_error_count: 0,
            error_message: None,
            error_code: None,
            created_at: Utc::now(),
            finished_at: None,
        }
    }

    /// Imports listed most recent first, each with its own id.
    fn listed(statuses: &[CardImportStatus]) -> Vec<CardImport> {
        statuses
            .iter()
            .enumerate()
            .map(|(index, status)| import_in((statuses.len() - index) as u128, *status))
            .collect()
    }

    /// The same list of imports at every read.
    fn imports(statuses: Vec<CardImportStatus>) -> MockCardImportRepository {
        let mut repository = MockCardImportRepository::new();
        repository.expect_list_by_user().returning(move |_| {
            let imports = listed(&statuses);
            Box::pin(async { Ok(imports) })
        });
        repository
    }

    /// `first` at the first read, `second` at the second.
    fn imports_then(first: Vec<CardImport>, second: Vec<CardImport>) -> MockCardImportRepository {
        let mut repository = MockCardImportRepository::new();
        let mut sequence = mockall::Sequence::new();
        for imports in [first, second] {
            repository
                .expect_list_by_user()
                .times(1)
                .in_sequence(&mut sequence)
                .returning(move |_| {
                    let imports = imports.clone();
                    Box::pin(async { Ok(imports) })
                });
        }
        repository
    }

    fn entries(cards: Vec<ExportedCard>) -> MockCollectionEntryRepository {
        let mut repository = MockCollectionEntryRepository::new();
        repository
            .expect_find_all_for_export()
            .withf(|user_id| *user_id == User::for_testing().id)
            .times(1)
            .returning(move |_| {
                let cards = cards.clone();
                Box::pin(async { Ok(cards) })
            });
        repository
    }

    fn card() -> ExportedCard {
        ExportedCard {
            binder_name: None,
            name: "Goblin Boarders".to_string(),
            set_code: SetCode::new("FDN"),
            set_name: "Foundations".to_string(),
            collector_number: "87".to_string(),
            language_code: LanguageCode::FR,
            foil: true,
            rarity_code: RarityCode::C,
            quantity: 2,
            scryfall_id: Uuid::from_u128(7),
            purchase_price: None,
            added_at: Utc.with_ymd_and_hms(2026, 2, 5, 20, 44, 45).unwrap(),
        }
    }

    #[tokio::test]
    async fn exports_the_entries_of_the_player_as_csv() {
        let service = ExportCollectionService::new(
            Arc::new(imports(vec![CardImportStatus::Completed])),
            Arc::new(entries(vec![card()])),
        );

        let csv = service
            .export_collection(&User::for_testing())
            .await
            .unwrap();

        assert_eq!(csv.lines().count(), 2);
        assert!(csv.contains(",Goblin Boarders,FDN,Foundations,87,foil,common,2,"));
    }

    #[tokio::test]
    async fn an_empty_collection_exports_the_header_alone() {
        let service =
            ExportCollectionService::new(Arc::new(imports(vec![])), Arc::new(entries(vec![])));

        let csv = service
            .export_collection(&User::for_testing())
            .await
            .unwrap();

        assert_eq!(csv.lines().count(), 1);
        assert!(csv.starts_with("Binder Name,"));
    }

    #[tokio::test]
    async fn is_refused_while_an_import_is_pending_or_running() {
        for status in [CardImportStatus::Pending, CardImportStatus::Running] {
            let mut collection_entries = MockCollectionEntryRepository::new();
            collection_entries.expect_find_all_for_export().times(0);
            let service = ExportCollectionService::new(
                Arc::new(imports(vec![CardImportStatus::Completed, status])),
                Arc::new(collection_entries),
            );

            let result = service.export_collection(&User::for_testing()).await;

            assert!(matches!(
                result,
                Err(AppError::Functional(FunctionalError::ImportAlreadyRunning))
            ));
        }
    }

    #[tokio::test]
    async fn is_refused_when_an_import_started_during_the_read() {
        let before = listed(&[CardImportStatus::Completed]);
        let mut after = listed(&[CardImportStatus::Completed]);
        after.insert(0, import_in(99, CardImportStatus::Running));
        let service = ExportCollectionService::new(
            Arc::new(imports_then(before, after)),
            Arc::new(entries(vec![card()])),
        );

        let result = service.export_collection(&User::for_testing()).await;

        assert!(matches!(
            result,
            Err(AppError::Functional(FunctionalError::ImportAlreadyRunning))
        ));
    }

    #[tokio::test]
    async fn is_refused_when_an_import_started_and_completed_during_the_read() {
        let before = listed(&[CardImportStatus::Completed]);
        let mut after = listed(&[CardImportStatus::Completed]);
        after.insert(0, import_in(99, CardImportStatus::Completed));
        let service = ExportCollectionService::new(
            Arc::new(imports_then(before, after)),
            Arc::new(entries(vec![card()])),
        );

        let result = service.export_collection(&User::for_testing()).await;

        assert!(matches!(
            result,
            Err(AppError::Functional(FunctionalError::ImportAlreadyRunning))
        ));
    }
}
