import Foundation
import Testing

@testable import ArcaneExchangeCore

struct CollectionFiltersTests {
    @Test func countsEveryActiveFacet() {
        var filters = CollectionFilters()
        #expect(filters.activeCount == 0)

        filters.rarities = [.R, .M]
        filters.sets = ["MH3"]
        #expect(filters.activeCount == 3)
    }

    @Test func countsEveryBinderPickedInTheBadge() {
        let filters = CollectionFilters(rarities: [.R], binders: ["b1", CollectionFilters.noBinder])
        #expect(filters.activeCount == 3)
    }

    @Test func clearAllEmptiesTheBinders() {
        var filters = CollectionFilters(binders: ["b1"])
        filters.clearAll()

        #expect(filters.binders.isEmpty)
        #expect(filters.activeCount == 0)
    }

    @Test func sendsTheBindersSortedWithNoBinderAsNone() {
        #expect(CollectionFilters().bindersQuery == nil)
        #expect(CollectionFilters(binders: ["none", "b2", "b1"]).bindersQuery == "b1,b2,none")
    }

    @Test func dropsTheBindersThatNoLongerExist() {
        var filters = CollectionFilters(sets: ["MH3"], binders: ["b1", "gone", "none"])
        filters.dropBinders(notIn: [Self.binder("b1"), Self.binder("b2")])

        #expect(filters.binders == ["b1", "none"])
        #expect(filters.sets == ["MH3"])
    }

    @Test func dropsNoBinderToo_whenThePlayerHasNoBinderLeft() {
        var filters = CollectionFilters(binders: ["b1", "none"])
        filters.dropBinders(notIn: [])

        #expect(filters.binders.isEmpty)
    }

    private static func binder(_ id: String) -> Binder {
        Binder(copies: 0, id: id, is_open: false, name: id)
    }

    @Test func clearAllKeepsTheSortUntouched() {
        var filters = CollectionFilters(rarities: [.C], sets: ["EOE"], sortBy: .added_at, sortDir: .asc)
        filters.clearAll()

        #expect(filters.activeCount == 0)
        #expect(filters.sortBy == .added_at)
        #expect(filters.sortDir == .asc)
    }

    @Test func labelsEveryRarityAndExposedSortField() {
        #expect(RarityCode.allCases.allSatisfy { !$0.label.isEmpty })
        #expect(SortField.collectionOptions.allSatisfy { !$0.label.isEmpty })
    }

    /// The grid offers what a card is worth and when it arrived — nothing that duplicates a
    /// filter facet.
    @Test func exposesOnlyValueAndAddedAtSorts() {
        #expect(SortField.collectionOptions == [.trend, .added_at])
    }

    @Test func flipsTheArrowWithTheSortDirection() {
        #expect(SortDirection.desc.icon == "arrow.down")
        #expect(SortDirection.asc.icon == "arrow.up")
        #expect(SortDirection.desc.icon != SortDirection.asc.icon)
        #expect(SortDirection.desc.label == "Décroissant")
        #expect(SortDirection.asc.label == "Croissant")
    }

    @Test func readsNoRarityPickedAsNoRestriction() {
        #expect(CollectionCopy.raritySelection(selected: 0) == "Toutes")
        #expect(CollectionCopy.raritySelection(selected: 2) == "2 sur \(RarityCode.allCases.count)")
    }

    // MARK: Persistence

    @Test func startsFromTheDefaultsWhenNothingWasSaved() {
        #expect(CollectionFiltersStore(defaults: isolatedDefaults()).load() == CollectionFilters())
    }

    @Test func restoresTheSortAndTheFiltersSaved() {
        let defaults = isolatedDefaults()
        let saved = CollectionFilters(rarities: [.R, .M], sets: ["MH3"], binders: ["b1", "none"], sortBy: .added_at, sortDir: .asc)
        CollectionFiltersStore(defaults: defaults).save(saved)

        #expect(CollectionFiltersStore(defaults: defaults).load() == saved)
    }

    /// A payload from another app version must not crash the tab — it falls back to defaults.
    @Test func ignoresAnUnreadablePayload() {
        let defaults = isolatedDefaults()
        defaults.set(Data("{\"sortBy\":\"nope\"}".utf8), forKey: "collection.filters")

        #expect(CollectionFiltersStore(defaults: defaults).load() == CollectionFilters())
    }

    /// The persisted JSON shape must keep being restored as is.
    @Test func readsFiltersWrittenInTheCurrentFormat() {
        let defaults = isolatedDefaults()
        let json = #"{"rarities":["R"],"sets":["MH3"],"sortBy":"added_at","sortDir":"asc"}"#
        defaults.set(Data(json.utf8), forKey: "collection.filters")

        let expected = CollectionFilters(rarities: [.R], sets: ["MH3"], sortBy: .added_at, sortDir: .asc)
        #expect(CollectionFiltersStore(defaults: defaults).load() == expected)
    }

    /// Filters saved before the binders existed must keep being restored.
    @Test func readsFiltersSavedWithoutBinders() {
        let defaults = isolatedDefaults()
        let json = #"{"rarities":["R"],"sets":["MH3"],"sortBy":"added_at","sortDir":"asc"}"#
        defaults.set(Data(json.utf8), forKey: "collection.filters")

        #expect(CollectionFiltersStore(defaults: defaults).load().binders.isEmpty)
        #expect(CollectionFiltersStore(defaults: defaults).load().sets == ["MH3"])
    }

    @Test func readsTheBindersAsSavedInTheCurrentFormat() {
        let defaults = isolatedDefaults()
        let json = #"{"rarities":[],"sets":[],"binders":["b1","none"],"sortBy":"trend","sortDir":"desc"}"#
        defaults.set(Data(json.utf8), forKey: "collection.filters")

        #expect(CollectionFiltersStore(defaults: defaults).load().binders == ["b1", "none"])
    }

    @Test func labelsTheBindersRow() {
        #expect(CollectionCopy.binderFilterValue(selected: 0) == "Tous")
        #expect(CollectionCopy.binderFilterValue(selected: 1) == "1 choisi")
        #expect(CollectionCopy.binderFilterValue(selected: 2) == "2 choisis")
    }

    @MainActor
    @Test func theViewModelRestoresAndSavesItsFilters() {
        let defaults = isolatedDefaults()
        let saved = CollectionFilters(rarities: [.U], sortBy: .added_at)
        CollectionFiltersStore(defaults: defaults).save(saved)

        let model = CollectionViewModel(api: FakeAPI(), defaults: defaults)
        #expect(model.filters == saved)

        model.filters.sortDir = .asc
        #expect(CollectionFiltersStore(defaults: defaults).load().sortDir == .asc)
    }

    /// After a re-import a remembered set may no longer be owned: left in place it would blank
    /// the grid for no visible reason.
    @Test func dropsTheSetsNoLongerOwned() {
        var filters = CollectionFilters(rarities: [.R], sets: ["MH3", "ZZZ"])
        filters.dropSets(notIn: Self.sets)

        #expect(filters.sets == ["MH3"])
        #expect(filters.rarities == [.R])
    }

    // MARK: Sets search

    private static let sets = [
        SetInfo(code: "MH3", name: "Modern Horizons 3"),
        SetInfo(code: "LTR", name: "The Lord of the Rings"),
        SetInfo(code: "FDN", name: "Foundations"),
        SetInfo(code: "EOE", name: "Édition Éternelle")
    ]

    @Test func keepsEverySetWhenTheQueryIsBlank() {
        #expect(SetSearch.filter(Self.sets, matching: "").count == 4)
        #expect(SetSearch.filter(Self.sets, matching: "   ").count == 4)
    }

    @Test func matchesTheSetNameOrItsCode() {
        #expect(SetSearch.filter(Self.sets, matching: "horizons").map(\.code) == ["MH3"])
        #expect(SetSearch.filter(Self.sets, matching: "ltr").map(\.code) == ["LTR"])
        #expect(SetSearch.filter(Self.sets, matching: "fou").map(\.code) == ["FDN"])
    }

    @Test func ignoresCaseAndAccents() {
        #expect(SetSearch.filter(Self.sets, matching: "MODERN").map(\.code) == ["MH3"])
        #expect(SetSearch.filter(Self.sets, matching: "edition eternelle").map(\.code) == ["EOE"])
    }

    @Test func returnsNothingWhenNoSetMatches() {
        #expect(SetSearch.filter(Self.sets, matching: "zzz").isEmpty)
    }

    @Test func pluralizesTheCardCount() {
        #expect(CollectionCopy.cardCount(0) == "0 carte")
        #expect(CollectionCopy.cardCount(1) == "1 carte")
        #expect(CollectionCopy.cardCount(8) == "8 cartes")
    }

    @Test func pluralizesTheOffersHeaders() {
        #expect(CollectionCopy.offerCount(1) == "1 offre")
        #expect(CollectionCopy.offerCount(3) == "3 offres")
        #expect(CollectionCopy.offerAvailability(available: 1, reserved: 0) == "1 disponible")
        #expect(CollectionCopy.offerAvailability(available: 2, reserved: 1) == "2 disponibles · 1 réservée")
        #expect(CollectionCopy.offerAvailability(available: 0, reserved: 2) == "0 disponible · 2 réservées")
    }
}
