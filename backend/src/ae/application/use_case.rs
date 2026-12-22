use crate::application::error::AppError;
use async_trait::async_trait;

use crate::application::card_import_job::CardImportJob;
use crate::domain::binder::{Binder, BinderId, ReceivingBinder};
use crate::domain::card::{Card, CardId, CollectionEntry, CopyId, ImpressionId};
use crate::domain::card_import::{CardImport, CardImportId};
use crate::domain::card_offer::{CardOfferSortField, CardOffersQuery};
use crate::domain::catalog::{ScanIndex, TrendPrices};
use crate::domain::collection::CollectionQuery;
use crate::domain::collection_entry::{CardEntries, CollectionEntryId};
use crate::domain::collection_stats::CollectionStats;
use crate::domain::pagination::{PageRequest, Paginated};
use crate::domain::price::PriceHistoryEntry;
use crate::domain::product_reference::ProductReference;
use crate::domain::purchase::{
    Purchase, PurchaseDetail, PurchaseEditRequest, PurchaseId, PurchaseImpressionFilter,
    PurchaseKindFilter, PurchaseListItem, PurchasePrice, SealedProductRequest,
};
use crate::domain::rarity_trade_filter::{RarityTradeFilter, RarityTradeFilterRule};
use crate::domain::scan_batch::{ScanBatchId, ScanBatchLine, ScanBatchOutcome};
use crate::domain::search::{SearchCard, SearchQuery, SearchScope};
use crate::domain::set_name::{SetCode, SetName};
use crate::domain::showcase::ShowcaseCard;
use crate::domain::stats::Stats;
use crate::domain::trade::{TradeDetail, TradeId, TradeListQuery, TradeSummary};
use crate::domain::user::{CollectionVisibility, User, UserId, UserSuggestion};
#[cfg(test)]
use mockall::automock;
use std::sync::Arc;

#[async_trait]
#[cfg_attr(test, automock)]
pub trait ImportCardUseCase: Send + Sync {
    /// Parses `csv`, creates the `CardImport` at `Pending` and hands the parsed cards off to the
    /// background worker. Returns the import's id. A parsing error (`400`) or an already-running
    /// import for this user (`ImportAlreadyRunning`, `409`) is returned before any effect.
    async fn start_import(&self, csv: &str, user: User) -> Result<CardImportId, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait RunCardImportUseCase: Send + Sync {
    /// Executes one import job: writes the cards in batches, updating progress as it goes, then
    /// marks the import `Completed` or `Failed`. Called by the import worker, never directly by
    /// an HTTP handler.
    async fn run(&self, job: CardImportJob) -> Result<(), AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait GetCardImportUseCase: Send + Sync {
    /// Returns `FunctionalError::ImportNotFound` both when the import does not exist and when it
    /// belongs to another user, so as not to leak whether it exists.
    async fn find(&self, id: &CardImportId, user: &User) -> Result<CardImport, AppError>;

    /// The caller's imports, most recent first.
    async fn list(&self, user: &User) -> Result<Vec<CardImport>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait RegisterUserUseCase: Send + Sync {
    async fn register_user(&self, user: &User) -> Result<(), AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait GetUserProfileUseCase: Send + Sync {
    async fn get_user_profile(&self, username: &str) -> Result<User, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait GetCollectionVisibilityUseCase: Send + Sync {
    async fn get_visibility(&self, user_id: UserId) -> Result<CollectionVisibility, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait SetCollectionVisibilityUseCase: Send + Sync {
    async fn set_visibility(
        &self,
        user_id: UserId,
        visibility: CollectionVisibility,
    ) -> Result<(), AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait GetReceivingBinderUseCase: Send + Sync {
    /// The binder the player receives their Trades' cards into, `None` for the default (`trades`).
    async fn get_receiving_binder(
        &self,
        user_id: UserId,
    ) -> Result<Option<ReceivingBinder>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait SetReceivingBinderUseCase: Send + Sync {
    /// Chooses the receiving binder, back to the default for `None`, and returns the setting as
    /// stored. `BinderNotFound` (`404`), also for a binder of another player.
    async fn set_receiving_binder(
        &self,
        user_id: UserId,
        binder_id: Option<BinderId>,
    ) -> Result<Option<ReceivingBinder>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait GetTradeBindersUseCase: Send + Sync {
    async fn get_trade_binders(&self, user_id: UserId) -> Result<Vec<String>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait AddTradeBinderUseCase: Send + Sync {
    async fn add_trade_binder(&self, user_id: UserId, binder_name: String) -> Result<(), AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait RemoveTradeBinderUseCase: Send + Sync {
    async fn remove_trade_binder(
        &self,
        user_id: UserId,
        binder_name: String,
    ) -> Result<(), AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait ListBindersUseCase: Send + Sync {
    async fn list_binders(&self, user_id: UserId) -> Result<Vec<Binder>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait CreateBinderUseCase: Send + Sync {
    /// Creates a binder closed to trade. `InvalidBinderName` (`400`) for a blank or too long name,
    /// `BinderNameTaken` (`409`) for a name the player already uses.
    async fn create_binder(&self, user_id: UserId, name: &str) -> Result<Binder, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait RenameBinderUseCase: Send + Sync {
    /// Renames a binder, which keeps its trade opening. Same refusals as creation, plus
    /// `BinderNotFound` (`404`), also for a binder of another player.
    async fn rename_binder(
        &self,
        user_id: UserId,
        id: BinderId,
        name: &str,
    ) -> Result<Binder, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait DeleteBinderUseCase: Send + Sync {
    /// Deletes an empty binder with its trade opening. `BinderNotFound` (`404`), also for a binder
    /// of another player, `BinderNotEmpty` (`409`) if it still holds copies.
    async fn delete_binder(&self, user_id: UserId, id: BinderId) -> Result<(), AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait ListPurchasesUseCase: Send + Sync {
    /// The player's Purchases, by purchase date then creation date, both most recent first,
    /// narrowed to one kind when `kind` is given and to those whose content has a line for
    /// `impression` (either finish, in its language or in any) when it is given, each with its
    /// summary when it is a sealed product.
    async fn list_purchases(
        &self,
        user_id: UserId,
        kind: Option<PurchaseKindFilter>,
        impression: Option<PurchaseImpressionFilter>,
        page: PageRequest,
    ) -> Result<Paginated<PurchaseListItem>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait GetPurchaseUseCase: Send + Sync {
    /// The Purchase with its content, each line with its current trend price. `PurchaseNotFound`
    /// (`404`), also for a Purchase of another player.
    async fn get_purchase(
        &self,
        user_id: UserId,
        id: PurchaseId,
    ) -> Result<PurchaseDetail, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait AttachCardToSealedProductUseCase: Send + Sync {
    /// Adds `quantity` copies of a card to the collection like
    /// [`AddCollectionEntryUseCase::add_collection_entry`], without purchase price, and adds the
    /// card, its finish and the quantity to the content of the sealed product `purchase_id`: a
    /// line already there for the same card and finish gets the quantity added. The entry and
    /// the content are written together. Refused like the addition, plus `PurchaseNotFound`
    /// (`404`) for an unknown Purchase, another player's, or one that is not a sealed product.
    async fn attach_card(
        &self,
        user_id: &UserId,
        purchase_id: PurchaseId,
        card_id: CardId,
        foil: bool,
        quantity: i32,
        binder_id: Option<BinderId>,
    ) -> Result<CardEntries, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait CreateSealedProductUseCase: Send + Sync {
    /// Records a sealed product. Linked to a Product reference, it takes the type, set and name of
    /// the reference; otherwise a blank name is stored as absent. `InvalidPurchasePrice` (`400`)
    /// for a negative amount, `SetNotFound` (`404`) for an unknown set,
    /// `ProductReferenceNotFound` (`404`) for an unknown or removed reference.
    async fn create_sealed_product(
        &self,
        user_id: UserId,
        request: SealedProductRequest,
    ) -> Result<Purchase, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait UpdatePurchaseUseCase: Send + Sync {
    /// Edits a Purchase, never the collection. An empty name clears the stored one. Refused like
    /// [`CreateSealedProductUseCase::create_sealed_product`], plus `InvalidPurchasePrice` (`400`)
    /// for an amount of 0 on a single card Purchase and `PurchaseNotFound` (`404`), also for a
    /// Purchase of another player.
    async fn update_purchase(
        &self,
        user_id: UserId,
        id: PurchaseId,
        edit: PurchaseEditRequest,
    ) -> Result<Purchase, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait DeletePurchaseUseCase: Send + Sync {
    /// Deletes a Purchase and its content, never a collection entry. `PurchaseNotFound` (`404`),
    /// also for a Purchase of another player.
    async fn delete_purchase(&self, user_id: UserId, id: PurchaseId) -> Result<(), AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait GetRarityTradeFiltersUseCase: Send + Sync {
    async fn get_rarity_trade_filters(
        &self,
        user_id: UserId,
    ) -> Result<Vec<RarityTradeFilter>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait SetRarityTradeFilterUseCase: Send + Sync {
    async fn set_rarity_trade_filter(
        &self,
        user_id: UserId,
        rule: RarityTradeFilterRule,
    ) -> Result<(), AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait EnqueueCardImageUpdateUseCase: Send + Sync {
    /// Queues the cards whose images are still pending.
    async fn enqueue_pending_updates(&self) -> Result<usize, AppError>;
    /// Queues again the cards in fallback, and the pending ones (maintenance).
    async fn enqueue_fallback_and_pending_updates(&self) -> Result<usize, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait EnqueueProductImageUpdateUseCase: Send + Sync {
    /// Queues the Product references still without image that have a TCGplayer id.
    async fn enqueue_pending_updates(&self) -> Result<usize, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait EnqueueInclusionRateUpdateUseCase: Send + Sync {
    /// Queues one card per English name that has no inclusion rate yet.
    async fn enqueue_pending_updates(&self) -> Result<usize, AppError>;
    /// Queues one card per English name present in at least one collection, whether it already
    /// has a rate or not (weekly refresh).
    async fn enqueue_collected_names(&self) -> Result<usize, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait CardCollectionPriceCalculationUseCase: Send + Sync {
    async fn calculate_total_price(&self) -> Result<(), AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait ImportPriceUseCase: Send + Sync {
    async fn import_prices_for_current_date(&self) -> Result<(), AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait UpdateCatalogUseCase: Send + Sync {
    /// Reloads the catalog from the Scryfall bulk. A failure leaves the previous catalog in place.
    /// A call made while a load is running is ignored (and logged): there is one load at a time.
    async fn update_catalog(&self) -> Result<(), AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait RefreshProductReferencesUseCase: Send + Sync {
    /// Reloads the Product references from MTGJSON (ADR-0023), then queues the images they miss.
    /// A failure of the source leaves the stored references untouched.
    async fn refresh_product_references(&self) -> Result<(), AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait ListProductReferencesUseCase: Send + Sync {
    /// The Product references of a set, without the removed ones.
    async fn list_product_references(
        &self,
        set_code: SetCode,
    ) -> Result<Vec<ProductReference>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait CreateCardUseCase: Send + Sync {
    /// Makes sure the card exists, without any import, and returns its id (the collector number
    /// without leading zeros). Idempotent: an existing card is returned untouched, even when the
    /// catalog lacks it. The language is taken as read, not checked against Scryfall. A newly
    /// created card enters the enrichment queues (images, inclusion
    /// rate). `FunctionalError::CardNotInCatalog` when the card does not exist and no catalog
    /// card has this set and number.
    async fn create_card(&self, card_id: CardId) -> Result<CardId, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait TrendPricesUseCase: Send + Sync {
    /// The latest Cardmarket trend prices of `cards` (set and collector number, the number
    /// without its leading zeros), in the order given: one entry per card, with no price for a
    /// card absent from the catalog or without a Cardmarket id. Written nowhere.
    ///
    /// `InvalidRequest` (`400`) for more than 500 cards.
    async fn get_trend_prices(
        &self,
        cards: Vec<ImpressionId>,
    ) -> Result<Vec<TrendPrices>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait ScanIndexUseCase: Send + Sync {
    /// Regenerates the scan index from the catalog and keeps it in memory. With no catalog
    /// loaded, there is no index. A failure keeps the previous index.
    async fn refresh_scan_index(&self) -> Result<(), AppError>;

    /// The scan index, or `ScanIndexUnavailable` while no catalog is loaded.
    async fn get_scan_index(&self) -> Result<Arc<ScanIndex>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait StatsUseCase: Send + Sync {
    async fn get_stats(&self) -> Result<Stats, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait GetShowcaseUseCase: Send + Sync {
    /// The showcase (« Vitrine »): the most expensive cards held in the platform's collections,
    /// most expensive first, whatever the visibility of the collection they belong to.
    async fn get_showcase(&self) -> Result<Vec<ShowcaseCard>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait GetCollectionUseCase: Send + Sync {
    /// Rejects the requested page with `InvalidPageSize` or `PaginationTooDeep` (`400`) when it
    /// is out of the collection's bounds.
    async fn get_collection(
        &self,
        user_id: &UserId,
        query: CollectionQuery<PageRequest>,
    ) -> Result<Paginated<Card>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait SearchCardsUseCase: Send + Sync {
    /// Rejects the requested page with `InvalidPageSize` or `PaginationTooDeep` (`400`) when it
    /// is out of the search's bounds.
    async fn search_cards(
        &self,
        user_id: &UserId,
        query: SearchQuery<PageRequest>,
    ) -> Result<Paginated<SearchCard>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait SearchSetsUseCase: Send + Sync {
    /// The sets a search over `scope` can return impressions from, sorted by name, whatever its
    /// rarity, set or price filters.
    async fn search_sets(
        &self,
        user_id: &UserId,
        scope: SearchScope,
    ) -> Result<Vec<SetName>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait GetCollectionPriceHistoryUseCase: Send + Sync {
    async fn get_collection_price_history(
        &self,
        user_id: &UserId,
        start_date: Option<chrono::NaiveDate>,
        end_date: Option<chrono::NaiveDate>,
    ) -> Result<Vec<PriceHistoryEntry>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait GetCardPriceHistoryUseCase: Send + Sync {
    async fn get_card_price_history(
        &self,
        impression: ImpressionId,
        foil: bool,
        start_date: Option<chrono::NaiveDate>,
        end_date: Option<chrono::NaiveDate>,
    ) -> Result<Vec<PriceHistoryEntry>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait ExportCollectionUseCase: Send + Sync {
    /// The whole Collection of the player as a ManaBox collection CSV, one line per card, finish
    /// and binder. A Collection without any entry gives the header alone. Refused with
    /// `ImportAlreadyRunning` (`409`) while an import runs: it would be read half-written.
    async fn export_collection(&self, user: &User) -> Result<String, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait GetCollectionStatsUseCase: Send + Sync {
    async fn get_collection_stats(&self, user_id: &UserId) -> Result<CollectionStats, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait GetCardOffersUseCase: Send + Sync {
    /// Rejects the requested page with `InvalidPageSize` or `PaginationTooDeep` (`400`) when it
    /// is out of the offers' bounds. A card nobody offers, known or not, gives an empty page.
    async fn get_card_offers(
        &self,
        user_id: &UserId,
        query: CardOffersQuery,
        sort_by: CardOfferSortField,
        page_request: PageRequest,
    ) -> Result<Paginated<CollectionEntry>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait CreateTradeUseCase: Send + Sync {
    async fn create_trade(
        &self,
        initiator_user_id: UserId,
        respondent_username: String,
    ) -> Result<TradeId, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait AddTradeCardUseCase: Send + Sync {
    async fn add_card(
        &self,
        trade_id: TradeId,
        caller_id: UserId,
        owner_username: String,
        copy_id: CopyId,
    ) -> Result<(), AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait RemoveTradeCardUseCase: Send + Sync {
    async fn remove_card(
        &self,
        trade_id: TradeId,
        caller_id: UserId,
        owner_username: String,
        copy_id: CopyId,
    ) -> Result<(), AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait AutocompleteUsersUseCase: Send + Sync {
    async fn autocomplete(&self, query: Option<String>) -> Result<Vec<UserSuggestion>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait AcceptTradeUseCase: Send + Sync {
    async fn accept(&self, trade_id: TradeId, caller_id: UserId) -> Result<(), AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait AbandonTradeUseCase: Send + Sync {
    async fn abandon(&self, trade_id: TradeId, caller_id: UserId) -> Result<(), AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait ConfirmTradeUseCase: Send + Sync {
    async fn confirm(&self, trade_id: TradeId, caller_id: UserId) -> Result<(), AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait RateTradeUseCase: Send + Sync {
    async fn rate(&self, trade_id: TradeId, caller_id: UserId, rating: u8) -> Result<(), AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait GetTradeUseCase: Send + Sync {
    async fn get_trade(
        &self,
        trade_id: TradeId,
        caller_id: UserId,
    ) -> Result<TradeDetail, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait ListTradesUseCase: Send + Sync {
    /// Rejects the requested page with `InvalidPageSize` or `PaginationTooDeep` (`400`) when it
    /// is out of the trade list's bounds.
    async fn list_trades(
        &self,
        caller_id: UserId,
        query: TradeListQuery<PageRequest>,
    ) -> Result<Paginated<TradeSummary>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait ListSetsUseCase: Send + Sync {
    /// The whole catalog of sets; with an `owner`, only the sets they own a card of.
    async fn list_sets(&self, owner: Option<UserId>) -> Result<Vec<SetName>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait GetSetUseCase: Send + Sync {
    async fn get_set(&self, code: SetCode) -> Result<SetName, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait GetCollectionEntriesUseCase: Send + Sync {
    /// What the player owns of a card, in both finishes, and what the accepted Trades committed
    /// of each. Empty entries for a card the player does not own.
    async fn get_collection_entries(
        &self,
        user_id: &UserId,
        card_id: CardId,
    ) -> Result<CardEntries, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait GetImpressionCollectionEntriesUseCase: Send + Sync {
    /// What the player owns of an Impression, in every language and both finishes, and what the
    /// accepted Trades committed of each finish, all languages together. Empty entries for an
    /// Impression the player does not own.
    async fn get_impression_collection_entries(
        &self,
        user_id: &UserId,
        impression: ImpressionId,
    ) -> Result<CardEntries, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait AddCollectionEntryUseCase: Send + Sync {
    /// Adds `quantity` copies of a card to the collection, in a finish and a binder (or none),
    /// and returns the entries of the card, then asks for a refresh of the card prices views
    /// without waiting for it. The Card is created when it does not exist ([`CreateCardUseCase`]),
    /// in the language asked even when Scryfall has none. The copies are merged into the entry of
    /// the same finish and binder when there is one.
    ///
    /// Without `purchase_price` the copies come without purchase price and no Purchase is
    /// recorded. With one (cents per copy), the copies carry it (a merge averages it with the
    /// entry's, weighted by quantity) and a single card Purchase of the price times the quantity
    /// is recorded, dated today, in the same transaction.
    ///
    /// With `sealed_product_id` the copies come from that sealed product instead
    /// ([`AttachCardToSealedProductUseCase`]): they have no purchase price, so it is refused
    /// together with `purchase_price`.
    ///
    /// Refused with `InvalidQuantity` (`400`) outside 1 to 255 (also when a merge goes over 255),
    /// `InvalidRequest` (`400`) for a `purchase_price` together with a `sealed_product_id`,
    /// `CardNotInCatalog` (`404`) for a set and number the catalog does not have,
    /// `BinderNotFound` (`404`) for an absent binder or another player's, and, with a
    /// `sealed_product_id`, `PurchaseNotFound` (`404`).
    #[allow(clippy::too_many_arguments)]
    async fn add_collection_entry(
        &self,
        user_id: &UserId,
        card_id: CardId,
        foil: bool,
        quantity: i32,
        binder_id: Option<BinderId>,
        purchase_price: Option<PurchasePrice>,
        sealed_product_id: Option<PurchaseId>,
    ) -> Result<CardEntries, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait ValidateScanBatchUseCase: Send + Sync {
    /// Adds the copies of a scan batch to the collection, all or none: for each line the Card is
    /// created when it does not exist ([`CreateCardUseCase`]) and its copies are added like
    /// [`AddCollectionEntryUseCase::add_collection_entry`], without purchase price. With
    /// `sealed_product_id` each card also joins the content of that sealed product; without it no
    /// Purchase is recorded. Then asks once for a refresh of the card prices views, without
    /// waiting for it.
    ///
    /// The batch is recorded under `batch_id` for the player in the same transaction: a batch
    /// already recorded writes nothing and answers like the first time, with
    /// `already_validated` set.
    ///
    /// Refused, writing nothing, with `InvalidRequest` (`400`) for a batch without line,
    /// `InvalidQuantity` (`400`) for a quantity outside 1 to 255 (also when a merge goes over
    /// 255), `CardsNotInCatalog` (`404`) naming the lines the catalog does not have,
    /// `BinderNotFound` (`404`) and `PurchaseNotFound` (`404`) for a binder or a sealed product
    /// that is absent, another player's, or (for the latter) a single card Purchase.
    async fn validate_scan_batch(
        &self,
        user_id: &UserId,
        batch_id: ScanBatchId,
        binder_id: Option<BinderId>,
        sealed_product_id: Option<PurchaseId>,
        lines: Vec<ScanBatchLine>,
    ) -> Result<ScanBatchOutcome, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait UpdateCollectionEntryUseCase: Send + Sync {
    /// Changes the quantity, the finish and/or the purchase price (cents per copy) of an entry and
    /// returns the entries of its card, then asks for a refresh of the card prices views without
    /// waiting for it. A finish change onto an existing entry merges the two. A new purchase
    /// price replaces the entry's and creates or changes no Purchase.
    ///
    /// Refused with `InvalidQuantity` (`400`) outside 1 to 255, `CollectionEntryNotFound`
    /// (`404`) for an absent entry or another player's, and `ReservedQuantityExceeded` (`409`)
    /// when it takes the owned copies under what the accepted Trades committed.
    async fn update_collection_entry(
        &self,
        user_id: &UserId,
        id: CollectionEntryId,
        quantity: Option<i32>,
        foil: Option<bool>,
        purchase_price: Option<PurchasePrice>,
    ) -> Result<CardEntries, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait MoveCollectionEntryUseCase: Send + Sync {
    /// Moves `quantity` copies of an entry (all of them when `None`) into `binder_id`, or out of
    /// any binder when `None`, and returns the entries of its card. It merges into the entry
    /// already there and removes the source entry when it empties. It does not change what the
    /// player owns, so the reservation guard does not apply. Then asks for a refresh of the card
    /// prices views without waiting for it.
    ///
    /// Refused with `CollectionEntryNotFound` (`404`) for an absent entry or another player's,
    /// `BinderNotFound` (`404`), also for a binder of another player, and `InvalidQuantity`
    /// (`400`) for a quantity of 0 or over the entry's.
    async fn move_collection_entry(
        &self,
        user_id: &UserId,
        id: CollectionEntryId,
        binder_id: Option<BinderId>,
        quantity: Option<i32>,
    ) -> Result<CardEntries, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait ClearPurchasePriceUseCase: Send + Sync {
    /// Empties the purchase price of an entry and returns the entries of its card, then asks for
    /// a refresh of the card prices views without waiting for it. An entry without price is
    /// accepted without effect. It creates or changes no Purchase, and the copies committed to
    /// accepted Trades do not matter.
    ///
    /// Refused with `CollectionEntryNotFound` (`404`) for an absent entry or another player's.
    async fn clear_purchase_price(
        &self,
        user_id: &UserId,
        id: CollectionEntryId,
    ) -> Result<CardEntries, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait RemoveCollectionEntryUseCase: Send + Sync {
    /// Removes an entry, then asks for a refresh of the card prices views without waiting for it.
    /// Refused like [`UpdateCollectionEntryUseCase::update_collection_entry`], minus the quantity.
    async fn remove_collection_entry(
        &self,
        user_id: &UserId,
        id: CollectionEntryId,
    ) -> Result<(), AppError>;
}
