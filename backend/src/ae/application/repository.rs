use crate::application::error::AppError;
use crate::application::exported_card::ExportedCard;
use crate::application::imported_card::ImportedCard;
use crate::domain::binder::{Binder, BinderId, BinderName, ReceivingBinder};
use crate::domain::card::{Card, CardId, CollectionEntry, CopyId, ImpressionId};
use crate::domain::card_image::{CardImageSource, CardImages, EnglishImage};
use crate::domain::card_import::{CardImport, CardImportId, CardImportStatus};
use crate::domain::card_offer::{CardOfferSortField, CardOffersQuery};
use crate::domain::catalog::{CatalogCard, CatalogSet, ScanIndexEntry, TrendPrices};
use crate::domain::collection::CollectionQuery;
use crate::domain::collection_entry::{CardEntries, CollectionEntryId, EntryUpdate};
use crate::domain::collection_stats::CollectionStats;
use crate::domain::inclusion_rate::InclusionRate;
use crate::domain::pagination::{Paginated, Pagination};
use crate::domain::price::{FullPriceGuide, PriceHistoryEntry};
use crate::domain::product_reference::ProductReference;
use crate::domain::purchase::{
    NewSealedProduct, NewSingleCardPurchase, Purchase, PurchaseChanges, PurchaseContentLine,
    PurchaseId, PurchaseImpressionFilter, PurchaseKindFilter, PurchaseListItem,
};
use crate::domain::rarity_trade_filter::{RarityTradeFilter, RarityTradeFilterRule};
use crate::domain::scan_batch::{ScanBatchCopies, ScanBatchId, ScanBatchOutcome};
use crate::domain::search::{SearchCard, SearchQuery, SearchScope};
use crate::domain::set_name::{SetCode, SetName};
use crate::domain::showcase::ShowcaseCard;
use crate::domain::trade::{
    Trade, TradeCard, TradeCardDetail, TradeId, TradeListQuery, TradeSummary, TradeTransition,
};
use crate::domain::user::{CollectionVisibility, User, UserId, UserSuggestion};
use async_trait::async_trait;
use chrono::NaiveDate;
#[cfg(test)]
use mockall::automock;
use uuid::Uuid;

#[async_trait]
#[cfg_attr(test, automock)]
pub trait CardRepository: Send + Sync {
    /// Cards whose image source is still unknown (pending), with what finding their images needs.
    async fn get_all_without_image_source(
        &self,
    ) -> Result<Vec<(CardId, CardImageLookup)>, AppError>;
    /// Cards in fallback (image source other than Gatherer in the card's language), and pending
    /// cards.
    async fn get_all_in_fallback_or_pending(
        &self,
    ) -> Result<Vec<(CardId, CardImageLookup)>, AppError>;
    /// Writes `cards` in bulk (grouped `INSERT ... ON CONFLICT DO UPDATE`), in one transaction.
    /// `cards` is expected to already fit within a single statement's bound-parameter budget —
    /// callers importing a large collection chunk it themselves.
    async fn save_all(&self, user: &User, cards: &[ImportedCard]) -> Result<(), AppError>;
    /// Creates the card `id` from its `catalog_card` (rarity, reference `scryfall_id`,
    /// English name) unless it already exists, which is left untouched. Returns
    /// whether it was created.
    async fn create_if_absent(
        &self,
        id: &CardId,
        catalog_card: &CatalogCard,
    ) -> Result<bool, AppError>;
    /// Records that the card uses its own image, in its language.
    async fn update_image_source(
        &self,
        id: CardId,
        source: CardImageSource,
        has_back: bool,
    ) -> Result<(), AppError>;
    /// The English image of the card's set and number, as recorded on the cards already using it
    /// (the English card, or cards in fallback), or `None` if no card uses it yet.
    async fn find_english_image(&self, id: &CardId) -> Result<Option<EnglishImage>, AppError>;
    /// Records that the card uses the English image of its set and number, and aligns every card
    /// already using that image on it: they share one file.
    async fn record_english_image(&self, id: CardId, image: EnglishImage) -> Result<(), AppError>;
    async fn delete_all(&self, user: User) -> Result<(), AppError>;
}

/// Inclusion rates (ADR-0022), one per English card name.
#[async_trait]
#[cfg_attr(test, automock)]
pub trait InclusionRateRepository: Send + Sync {
    /// One card per English name that has no inclusion rate yet. The card is the smallest of all
    /// the cards of that name, the same one whatever the question asked (see
    /// [`Self::get_names_in_collections`]): a name is queued once.
    async fn get_names_without_rate(&self) -> Result<Vec<(CardId, InclusionRateLookup)>, AppError>;
    /// One card per English name present in at least one collection, whether it has a rate or
    /// not. The card is the smallest of all the cards of that name, collected or not.
    async fn get_names_in_collections(
        &self,
    ) -> Result<Vec<(CardId, InclusionRateLookup)>, AppError>;
    /// Stores the rate of `card_name`, replacing the previous one.
    async fn save(&self, card_name: String, rate: InclusionRate) -> Result<(), AppError>;
}

/// What fetching an inclusion rate needs besides the id of the card standing for its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InclusionRateLookup {
    /// The card's English name, which EDHREC pages are named after.
    pub card_name: String,
}

/// What finding a card's images needs besides its id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardImageLookup {
    /// The card's name, which Gatherer URLs contain.
    pub name: String,
    pub scryfall_id: uuid::Uuid,
}

/// Stored card image files, one per face, named after the card id.
#[async_trait]
#[cfg_attr(test, automock)]
pub trait CardImageRepository: Send + Sync {
    /// Writes every face atomically, replacing any previous file. A back left over from a
    /// previous source is removed when `images` has none.
    async fn save(&self, card_id: &CardId, images: &CardImages) -> Result<(), AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait SetNameRepository: Send + Sync {
    /// Writes `sets` in bulk, `ON CONFLICT DO NOTHING`: an already-known set's name is never
    /// overwritten.
    async fn save_all(&self, sets: &[SetName]) -> Result<(), AppError>;
    /// The whole catalog of sets, the most recent first; with an `owner`, only the sets they own
    /// a card of.
    async fn find_all(&self, owner: Option<UserId>) -> Result<Vec<SetName>, AppError>;
    async fn find_by_code(&self, code: SetCode) -> Result<Option<SetName>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait ProductReferenceRepository: Send + Sync {
    /// Makes the stored references match `references`, in one transaction: each one is written
    /// (and no longer marked removed). A stored reference absent from `references` is deleted, or
    /// marked removed when a purchase is linked to it.
    async fn synchronize(&self, references: &[ProductReference]) -> Result<(), AppError>;
    /// The references of a set, without the removed ones, by type then name.
    async fn find_by_set(&self, set_code: &SetCode) -> Result<Vec<ProductReference>, AppError>;
    /// The reference with this id, `None` when it is unknown or removed.
    async fn find(&self, id: Uuid) -> Result<Option<ProductReference>, AppError>;
    /// The id and TCGplayer id of the references whose image is pending, the removed ones and the
    /// ones without TCGplayer id left out.
    async fn find_pending_image(&self) -> Result<Vec<(Uuid, u32)>, AppError>;
    /// Records that the platform stores the image of the reference.
    async fn mark_image_stored(&self, id: Uuid) -> Result<(), AppError>;
    /// Records that TCGplayer has no image for the reference, so it is never queued again.
    async fn mark_image_not_found(&self, id: Uuid) -> Result<(), AppError>;
}

/// Stored Product reference image files, named after the reference id.
#[async_trait]
#[cfg_attr(test, automock)]
pub trait ProductImageRepository: Send + Sync {
    /// Writes the WebP image of the reference atomically, replacing any previous file.
    async fn save_image(&self, id: Uuid, image: &[u8]) -> Result<(), AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait CatalogRepository: Send + Sync {
    /// Replaces the whole catalog with `cards` and writes `sets` in one transaction: a failure
    /// leaves the previous catalog untouched. A known set gets its release date updated, never its
    /// name. No `Card` is ever read or written.
    async fn replace_all(&self, sets: &[CatalogSet], cards: &[CatalogCard])
    -> Result<(), AppError>;
    /// The catalog card with this set and collector number (as the catalog stores it, without
    /// leading zeros), if any.
    async fn find(&self, impression: &ImpressionId) -> Result<Option<CatalogCard>, AppError>;

    /// The catalog cards of the scan index: those whose collector number is purely numeric, ordered by
    /// set then number. Empty when no catalog is loaded.
    async fn scan_index_entries(&self) -> Result<Vec<ScanIndexEntry>, AppError>;

    /// The latest Cardmarket trend prices of each `ImpressionId` (the collector numbers as the
    /// catalog stores them), in the order given: one entry per impression, both prices `None` for a card
    /// absent from the catalog or without a Cardmarket id. Read from the catalog's Cardmarket id,
    /// so a card nobody owns has its price.
    async fn trend_prices(&self, cards: &[ImpressionId]) -> Result<Vec<TrendPrices>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait CollectionPriceHistoryRepository: Send + Sync {
    async fn get_date_and_user_to_update(&self) -> Result<Vec<(NaiveDate, User)>, AppError>;
    async fn update_for_date_and_user(&self, date: NaiveDate, user: User) -> Result<(), AppError>;
    async fn get_price_history(
        &self,
        user_id: &UserId,
        start_date: NaiveDate,
        end_date: NaiveDate,
    ) -> Result<Vec<PriceHistoryEntry>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait CardMarketPriceRepository: Send + Sync {
    async fn save(
        &self,
        date: NaiveDate,
        price_guides: Vec<FullPriceGuide>,
    ) -> Result<(), AppError>;

    async fn find_by_id_and_date(
        &self,
        id_product: u32,
        date: NaiveDate,
    ) -> Result<Option<FullPriceGuide>, AppError>;

    async fn find_by_id_and_date_range(
        &self,
        id_product: u32,
        foil: bool,
        start_date: NaiveDate,
        end_date: NaiveDate,
    ) -> Result<Vec<PriceHistoryEntry>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait CardPricesViewRepository: Send + Sync {
    /// Refreshes `mv_last_cardmarket_prices` before `mv_card_prices`, which reads it — this
    /// order is load-bearing, see the adapter implementation. Both refreshes are attempted even
    /// if the first one fails. It does not recompute `mv_latest_cardmarket_price`, which
    /// `mv_last_cardmarket_prices` reads: new prices only show up through
    /// `refresh_after_price_import()`.
    async fn refresh(&self) -> Result<(), AppError>;
    /// Refreshes `mv_latest_cardmarket_price` first, then what `refresh()` refreshes: the latest
    /// price of each product only changes with a price import, so only the price import calls
    /// it. Every view is attempted even if one fails.
    async fn refresh_after_price_import(&self) -> Result<(), AppError>;
    /// The authenticated user's private collection. Always filtered by `user_id`.
    async fn get_paginated(
        &self,
        user_id: &UserId,
        query: CollectionQuery,
    ) -> Result<Paginated<Card>, AppError>;
    /// Whether `card_id` exists in the catalog (table `card`), regardless of who owns it, or
    /// whether anyone owns it at all.
    async fn exists(&self, card_id: &CardId) -> Result<bool, AppError>;
    /// Other users' offers for the impression of `query`, one per player, language and finish
    /// (the caller's own entries are excluded). Empty when the impression is unknown.
    async fn get_offers(
        &self,
        user_id: &UserId,
        query: &CardOffersQuery,
        sort_by: CardOfferSortField,
        pagination: Pagination,
    ) -> Result<Paginated<CollectionEntry>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait SearchRepository: Send + Sync {
    /// Searches the Catalogue: one [`SearchCard`] per impression, whether anybody owns it or not.
    /// Its `owner_count` is the number of distinct players offering it (`v_tradable_entry`), and
    /// `query.offer` restricts the impressions to the offered ones, or to those a given player
    /// offers (exact username, case-insensitive), in which case `reserved` is set. `user_id` is
    /// the searching player: it gives each `owned_quantity` and `query.possession`.
    async fn search_paginated(
        &self,
        user_id: &UserId,
        query: SearchQuery,
    ) -> Result<Paginated<SearchCard>, AppError>;
    /// The sets of the impressions [`Self::search_paginated`] can return for `scope`, whatever
    /// the rarity, set or price filters, sorted by set name. `user_id` is the searching player,
    /// for `scope.possession`.
    async fn search_sets(
        &self,
        user_id: &UserId,
        scope: &SearchScope,
    ) -> Result<Vec<SetName>, AppError>;
}

/// The request side of the card prices views refresh, run in the background by
/// [`CardPricesRefresher`](crate::application::card_prices_refresher::CardPricesRefresher).
#[cfg_attr(test, automock)]
pub trait CardPricesRefreshRequester: Send + Sync {
    /// Asks for a refresh of the card prices views and returns at once, without waiting for it.
    /// Requests received while a refresh runs are coalesced into a single further refresh. A
    /// failed refresh is logged and never reaches the caller.
    fn request_card_prices_refresh(&self);
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait StatsRepository: Send + Sync {
    async fn get_card_number(&self) -> Result<u32, AppError>;
    async fn get_card_price_number(&self) -> Result<u32, AppError>;
    async fn get_db_size(&self) -> Result<u16, AppError>;
    /// Date of the most recent Cardmarket price, `None` when no price has been imported.
    async fn get_last_price_date(&self) -> Result<Option<NaiveDate>, AppError>;
    /// Sum of every player's proposed quantities, `0` when nothing is offered for trade.
    async fn get_proposed_copy_number(&self) -> Result<u32, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait ShowcaseRepository: Send + Sync {
    /// The cards of the showcase: at most [`SHOWCASE_SIZE`](crate::domain::showcase::SHOWCASE_SIZE)
    /// cards held in any collection, by decreasing trend price of the copy held, one per set and
    /// collector number. Cards whose image is pending or whose copy has no trend price are left
    /// out.
    async fn find_most_expensive(&self) -> Result<Vec<ShowcaseCard>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait CollectionStatsRepository: Send + Sync {
    async fn get_collection_stats(&self, user_id: &UserId) -> Result<CollectionStats, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait UserRepository: Send + Sync {
    async fn upsert(&self, user: &User) -> Result<(), AppError>;
    async fn find_by_id(&self, id: &UserId) -> Result<Option<User>, AppError>;
    /// Exact match on username, case-insensitive.
    async fn find_by_username(&self, username: &str) -> Result<Option<User>, AppError>;
    /// Fuzzy trigram search on username (ILIKE substring + word_similarity), ordered by
    /// descending similarity score, capped at `limit`. `query` is expected already trimmed
    /// and non-empty (checked at the service level).
    async fn autocomplete(&self, query: &str, limit: i64) -> Result<Vec<UserSuggestion>, AppError>;

    /// Current visibility of `id`'s collection. `None` if the user doesn't exist in `users`.
    async fn get_visibility(&self, id: &UserId) -> Result<Option<CollectionVisibility>, AppError>;

    /// Updates the visibility of `id`'s collection. Returns `false` if no user with this id exists
    /// (nothing updated), `true` otherwise.
    async fn set_visibility(
        &self,
        id: &UserId,
        visibility: CollectionVisibility,
    ) -> Result<bool, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait TradingBinderRepository: Send + Sync {
    /// Names of the binders selected by `user_id`, sorted by name.
    async fn list(&self, user_id: &UserId) -> Result<Vec<String>, AppError>;

    /// Selects `binder_name` for `user_id`. Idempotent: selecting an already-selected binder
    /// is a no-op.
    async fn add(&self, user_id: &UserId, binder_name: &str) -> Result<(), AppError>;

    /// Deselects `binder_name` for `user_id`. Idempotent: removing a binder that isn't selected
    /// is a no-op.
    async fn remove(&self, user_id: &UserId, binder_name: &str) -> Result<(), AppError>;

    async fn binder_exists(&self, user_id: &UserId, binder_name: &str) -> Result<bool, AppError>;

    /// Deletes `user_id`'s binders that no `collection_entry` row refers to, with their trade
    /// opening. Run at the end of an import, which replaces the player's binders.
    async fn purge_missing(&self, user_id: &UserId) -> Result<(), AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait ReceivingBinderRepository: Send + Sync {
    /// The binder `user_id` chose to receive their Trades' cards into, `None` while they chose
    /// none (or the chosen one was deleted).
    async fn find(&self, user_id: &UserId) -> Result<Option<ReceivingBinder>, AppError>;

    /// Chooses `binder_id` as `user_id`'s receiving binder, back to the default for `None`, and
    /// returns the setting as stored. `BinderNotFound` if the binder is absent. The binder being
    /// the player's own is for the caller to check.
    async fn set(
        &self,
        user_id: &UserId,
        binder_id: Option<BinderId>,
    ) -> Result<Option<ReceivingBinder>, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait BinderRepository: Send + Sync {
    /// `user_id`'s binders, empty ones included, sorted by name.
    async fn list(&self, user_id: &UserId) -> Result<Vec<Binder>, AppError>;

    /// Creates a binder, closed to trade. `BinderNameTaken` if `user_id` already has one of this
    /// name.
    async fn create(&self, user_id: &UserId, name: &BinderName) -> Result<Binder, AppError>;

    /// Renames `id`, which keeps its trade opening. `BinderNotFound` if it is not one of
    /// `user_id`'s binders, `BinderNameTaken` if another of their binders has the name.
    async fn rename(
        &self,
        user_id: &UserId,
        id: BinderId,
        name: &BinderName,
    ) -> Result<Binder, AppError>;

    /// Deletes the empty binder `id`, with its trade opening. `BinderNotFound` if it is not one
    /// of `user_id`'s binders, `BinderNotEmpty` if a collection entry is stored in it.
    async fn delete(&self, user_id: &UserId, id: BinderId) -> Result<(), AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait PurchaseRepository: Send + Sync {
    /// `user_id`'s Purchases, by purchase date then creation date, both most recent first,
    /// narrowed to one kind when `kind` is given and to those whose content has a line for
    /// `impression` (either finish, in its language or in any) when it is given: the page and the
    /// total both are. A sealed product comes with its summary: its cards, the value of its
    /// content and its Sealed value.
    async fn list(
        &self,
        user_id: &UserId,
        kind: Option<PurchaseKindFilter>,
        impression: Option<&PurchaseImpressionFilter>,
        pagination: Pagination,
    ) -> Result<Paginated<PurchaseListItem>, AppError>;

    /// `PurchaseNotFound` if `id` is not one of `user_id`'s Purchases.
    async fn find(&self, user_id: &UserId, id: PurchaseId) -> Result<Purchase, AppError>;

    /// The content of `id`, by card name, set and collector number, each line with the current
    /// trend price of its card in its finish. `PurchaseNotFound` if `id` is not one of
    /// `user_id`'s Purchases.
    async fn content(
        &self,
        user_id: &UserId,
        id: PurchaseId,
    ) -> Result<Vec<PurchaseContentLine>, AppError>;

    /// The Sealed value of `id` in cents: the last Cardmarket trend price of the Cardmarket id of
    /// its Product reference. `None` when `id` is not linked, or the reference has no Cardmarket
    /// id or no price. `PurchaseNotFound` if `id` is not one of `user_id`'s Purchases.
    async fn sealed_value(&self, user_id: &UserId, id: PurchaseId)
    -> Result<Option<u32>, AppError>;

    /// In one transaction, adds `quantity` copies of the card to the collection like
    /// [`CollectionEntryRepository::add`] and adds the card, its finish and the quantity to the
    /// content of the sealed product `id` (a line already there gets the quantity added).
    /// `PurchaseNotFound` if `id` is not a sealed product of `user_id`, plus the errors of
    /// [`CollectionEntryRepository::add`]. Nothing is written on error.
    async fn add_card_to_sealed_product(
        &self,
        user_id: &UserId,
        id: PurchaseId,
        card_id: &CardId,
        foil: bool,
        quantity: u8,
        binder_id: Option<BinderId>,
    ) -> Result<CardEntries, AppError>;

    /// Records a sealed product. `SetNotFound` if its set is unknown.
    async fn create_sealed_product(
        &self,
        user_id: &UserId,
        product: NewSealedProduct,
    ) -> Result<Purchase, AppError>;

    /// Replaces the fields of `changes` that are set. `PurchaseNotFound` if `id` is not one of
    /// `user_id`'s Purchases, `SetNotFound` if the new set is unknown.
    async fn update(
        &self,
        user_id: &UserId,
        id: PurchaseId,
        changes: PurchaseChanges,
    ) -> Result<Purchase, AppError>;

    /// Deletes `id` with its content, no collection entry. `PurchaseNotFound` if it is not one
    /// of `user_id`'s Purchases.
    async fn delete(&self, user_id: &UserId, id: PurchaseId) -> Result<(), AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait RarityTradeFilterRepository: Send + Sync {
    /// Rarities actually owned by `user_id` within their binders selected for trade
    /// (`trading_binders`), each with its trade rule (defaulting to closed / 0 kept copies
    /// when no `collection_rarity_filters` row exists), its total copies, and the copies
    /// still proposable under that rule. Ordered `M, R, U, C, S`.
    async fn list_with_counts(&self, user_id: &UserId) -> Result<Vec<RarityTradeFilter>, AppError>;

    async fn upsert(&self, user_id: &UserId, rule: &RarityTradeFilterRule) -> Result<(), AppError>;
}

/// Which quantity bounds a card added to a trade.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardAvailability {
    /// Every copy the owner has in their collection: the caller disposes freely of their own side.
    Owned,
    /// Only what the owner actually offers to trade (`v_tradable_entry`: visibility, trade binders
    /// and rarity filters applied), for a card put up on the other party's behalf.
    Offered,
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait TradeRepository: Send + Sync {
    /// Returns the active trade (`PENDING`, `ONE_ACCEPTED` or `FULLY_ACCEPTED`) between the two
    /// users, whichever of them opened it, or creates it at `PENDING` with `initiator_id` as
    /// initiator when there is none. Atomic: the unique partial index `trade_one_active_per_pair`
    /// makes concurrent calls for the same pair converge on a single trade.
    async fn create_or_find_active(
        &self,
        initiator_id: &UserId,
        respondent_id: &UserId,
    ) -> Result<TradeId, AppError>;

    async fn find_by_id(&self, id: TradeId) -> Result<Option<Trade>, AppError>;

    async fn find_trade_cards(&self, trade_id: TradeId) -> Result<Vec<TradeCard>, AppError>;

    /// Fetches every card offered in a trade, enriched with name/price/image ids for display.
    /// Unlike `find_trade_cards`, this survives the owner later removing the card from their
    /// collection (it joins `card`/`mv_last_cardmarket_prices`, not the collection-gated
    /// `mv_card_prices` view).
    async fn find_trade_cards_with_details(
        &self,
        trade_id: TradeId,
    ) -> Result<Vec<TradeCardDetail>, AppError>;

    /// Lists every trade `caller_id` is a party to (as initiator or respondent), optionally
    /// filtered by status, ordered by `updated_at` descending.
    async fn list_trades(
        &self,
        caller_id: &UserId,
        query: TradeListQuery,
    ) -> Result<Paginated<TradeSummary>, AppError>;

    /// Adds one copy of `copy_id` on `owner_id`'s side of the trade of `transition`, and writes
    /// `transition` (see `Trade::add_card`). Idempotent: when the card is already there, under
    /// the trade's lock, nothing is written, `transition` included, and the quantity it already
    /// holds stays as is.
    ///
    /// Fails, changing nothing, with:
    /// - `TradeNotFound` if the trade doesn't exist;
    /// - `TradeNotModifiable` if the trade has ended (`COMPLETED`, `CLOSED` or `ABANDONED`) since
    ///   it was read, or if the card is absent and the trade's status is no longer
    ///   `transition.from`;
    /// - `CardNotFound` if `availability` allows none of `copy_id` for `owner_id`;
    /// - `CardAlreadyReserved` if the card is committed to another `ONE_ACCEPTED` or
    ///   `FULLY_ACCEPTED` trade.
    ///
    /// Atomic: concurrent additions of the same card to the same trade give a single copy.
    async fn add_card_to_trade(
        &self,
        transition: &TradeTransition,
        copy_id: &CopyId,
        owner_id: &UserId,
        availability: CardAvailability,
    ) -> Result<(), AppError>;

    /// Removes the trade_card row identified by `copy_id` + `owner_id` from the trade of
    /// `transition`, entirely (no partial quantity decrement), and writes `transition` (see
    /// `Trade::modify`). Fails with `TradeNotModifiable` if the trade's status is no longer
    /// `transition.from`. Returns `false` if no matching row existed (nothing changed, trade
    /// untouched).
    async fn remove_card_from_trade(
        &self,
        transition: &TradeTransition,
        copy_id: &CopyId,
        owner_id: &UserId,
    ) -> Result<bool, AppError>;

    /// Writes the status and party columns of `transition.next`, provided the trade still has
    /// status `transition.from`. When the transition reserves the trade's cards, every other
    /// active trade (`PENDING`/`ONE_ACCEPTED`) sharing one of them is abandoned in the same
    /// transaction. Returns `false`, changing nothing, if the status no longer matched: the
    /// decision was taken on a stale read.
    async fn apply_transition(&self, transition: &TradeTransition) -> Result<bool, AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait CardImportRepository: Send + Sync {
    /// Creates the import at `Pending`. Returns `FunctionalError::ImportAlreadyRunning` if the
    /// user already has an import at `Pending` or `Running` (enforced by a unique partial index,
    /// not a prior `SELECT`, so it stays correct under concurrent requests).
    async fn create(&self, import: &CardImport) -> Result<(), AppError>;

    async fn find_by_id(&self, id: &CardImportId) -> Result<Option<CardImport>, AppError>;

    /// Most recent first.
    async fn list_by_user(&self, user_id: &UserId) -> Result<Vec<CardImport>, AppError>;

    async fn mark_running(&self, id: &CardImportId) -> Result<(), AppError>;

    async fn update_progress(
        &self,
        id: &CardImportId,
        processed_lines: u32,
    ) -> Result<(), AppError>;

    /// Records the outcome; a failed import keeps the error's message and code.
    async fn finish(
        &self,
        id: &CardImportId,
        status: CardImportStatus,
        error: Option<&AppError>,
    ) -> Result<(), AppError>;

    /// Marks every `Pending`/`Running` import as `Failed` with `reason` (used at server startup).
    /// Returns the number of imports affected.
    async fn fail_all_active(&self, reason: &AppError) -> Result<u64, AppError>;

    /// Deletes the user's completed/failed imports beyond the `keep` most recent ones. An active
    /// (`Pending`/`Running`) import is never purged.
    async fn purge_old(&self, user_id: &UserId, keep: i64) -> Result<(), AppError>;
}

#[async_trait]
#[cfg_attr(test, automock)]
pub trait CollectionEntryRepository: Send + Sync {
    /// What `user_id` owns of the card, in both finishes, and what the accepted Trades committed
    /// of each finish. Read from `collection_entry`, so it reflects an edit at once.
    async fn find_by_card(
        &self,
        user_id: &UserId,
        card_id: &CardId,
    ) -> Result<CardEntries, AppError>;

    /// What `user_id` owns of the Impression, in every language and both finishes, and what the
    /// accepted Trades committed of each finish, all languages together. Empty for an Impression
    /// the player does not own, known or not.
    async fn find_by_impression(
        &self,
        user_id: &UserId,
        impression: &ImpressionId,
    ) -> Result<CardEntries, AppError>;

    /// Adds `quantity` copies of the card in the finish, stored in `binder_id` (or in no binder).
    /// The card must exist. An entry of the same card, finish and binder absorbs them
    /// ([`EntryCopies::merge`](crate::domain::collection_entry::EntryCopies::merge)), otherwise a new
    /// entry is written. The copies have no purchase price, unless `purchase` is given: they then
    /// carry its price per copy, and the single card Purchase is recorded with its content (the
    /// card, the finish, the quantity) in the same transaction. Returns the entries of the card.
    ///
    /// # Errors
    ///
    /// - `BinderNotFound` when the binder is absent or another player's;
    /// - `InvalidQuantity` when the merge goes over 255.
    async fn add(
        &self,
        user_id: &UserId,
        card_id: &CardId,
        foil: bool,
        quantity: u8,
        binder_id: Option<BinderId>,
        purchase: Option<NewSingleCardPurchase>,
    ) -> Result<CardEntries, AppError>;

    /// What the first validation of the scan batch `batch_id` answered for `user_id`
    /// (`already_validated` set), `None` when the batch was never recorded.
    async fn find_scan_batch(
        &self,
        user_id: &UserId,
        batch_id: ScanBatchId,
    ) -> Result<Option<ScanBatchOutcome>, AppError>;

    /// Reads, writing nothing, that `binder_id` is a binder of the player and `sealed_product_id`
    /// a sealed product of the player, so a scan batch is refused before any card is created.
    ///
    /// # Errors
    ///
    /// - `BinderNotFound` when the binder is absent or another player's;
    /// - `PurchaseNotFound` when `sealed_product_id` is not a sealed product of the player.
    async fn ensure_scan_batch_destination(
        &self,
        user_id: &UserId,
        binder_id: Option<BinderId>,
        sealed_product_id: Option<PurchaseId>,
    ) -> Result<(), AppError>;

    /// In one transaction, records the scan batch `batch_id` for `user_id`, with the copies it
    /// holds, and adds the copies of each line like [`add`](Self::add), without purchase price,
    /// to `binder_id` (or to no binder). With `sealed_product_id` each line also joins the content
    /// of that sealed product like [`PurchaseRepository::add_card_to_sealed_product`]. When the
    /// batch was already recorded for the player, writes nothing and answers what the first
    /// validation answered (`already_validated` set). The cards must exist.
    ///
    /// # Errors
    ///
    /// - `BinderNotFound` when the binder is absent or another player's;
    /// - `PurchaseNotFound` when `sealed_product_id` is not a sealed product of the player;
    /// - `InvalidQuantity` when a merge goes over 255.
    ///
    /// Nothing is written on error, the batch is not recorded.
    async fn add_scan_batch(
        &self,
        user_id: &UserId,
        batch_id: ScanBatchId,
        binder_id: Option<BinderId>,
        sealed_product_id: Option<PurchaseId>,
        lines: &[ScanBatchCopies],
    ) -> Result<ScanBatchOutcome, AppError>;

    /// Applies `update` to the entry and returns the entries of its card. The reservation guard
    /// and the write share one transaction, with the card's entries locked and the Trades that
    /// hold the card kept from moving on until it commits. An update onto an entry that already
    /// exists merges the two ([`EntryCopies::merge`](crate::domain::collection_entry::EntryCopies::merge)).
    ///
    /// # Errors
    ///
    /// - `CollectionEntryNotFound` when the entry is absent or another player's;
    /// - `ReservedQuantityExceeded` when the update takes the owned copies of a finish under what
    ///   the accepted Trades committed of it;
    /// - `InvalidQuantity` when a merge goes over 255.
    async fn update(
        &self,
        user_id: &UserId,
        id: CollectionEntryId,
        update: EntryUpdate,
    ) -> Result<CardEntries, AppError>;

    /// Moves `quantity` copies of the entry (all of them when `None`) into `binder_id`, or out of
    /// any binder when `None`, and returns the entries of its card. The copies merge into the
    /// entry already there ([`EntryCopies::merge`](crate::domain::collection_entry::EntryCopies::merge)),
    /// and the source entry is removed when it empties. The owned copies do not change, so no
    /// reservation guard applies.
    ///
    /// # Errors
    ///
    /// - `CollectionEntryNotFound` when the entry is absent or another player's;
    /// - `BinderNotFound` when `binder_id` is absent or another player's;
    /// - `InvalidQuantity` when `quantity` is over the entry's, or a merge goes over 255.
    async fn move_to_binder(
        &self,
        user_id: &UserId,
        id: CollectionEntryId,
        binder_id: Option<BinderId>,
        quantity: Option<u8>,
    ) -> Result<CardEntries, AppError>;

    /// Empties the purchase price of the entry and returns the entries of its card. The entry
    /// keeps its copies, binder and added date, and no Purchase changes. An entry without price
    /// is returned as is. The owned copies do not change, so no reservation guard applies.
    ///
    /// # Errors
    ///
    /// `CollectionEntryNotFound` when the entry is absent or another player's.
    async fn clear_purchase_price(
        &self,
        user_id: &UserId,
        id: CollectionEntryId,
    ) -> Result<CardEntries, AppError>;

    /// Removes the entry, under the same guard and transaction as [`Self::update`].
    ///
    /// # Errors
    ///
    /// `CollectionEntryNotFound` and `ReservedQuantityExceeded`, as for [`Self::update`].
    async fn remove(&self, user_id: &UserId, id: CollectionEntryId) -> Result<(), AppError>;

    /// Every entry of the player, one line per card, finish and binder, ordered by binder (none
    /// first), set, collector number, language and finish. Read from the tables, not from the
    /// prices view, which may lag. An unknown `added_at` reads as now.
    async fn find_all_for_export(&self, user_id: &UserId) -> Result<Vec<ExportedCard>, AppError>;
}
