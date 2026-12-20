import APIClient
import Testing

@testable import ArcaneExchangeCore

@MainActor
struct CardDetailViewModelTests {
    @Test func loadsOnePageOfTwentyOffersAndTheTotal() async {
        let api = FakeAPI()
        var query: Operations.get_card_offers.Input.Query?
        api.onGetCardOffers = { input in
            query = input.query
            return offersPage([offer("a"), offer("b"), offer("c")], total: 32)
        }
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadOffers()

        #expect(model.offers == .loaded(offers: [offer("a"), offer("b"), offer("c")], total: 32))
        #expect(query?.page == 0)
        #expect(query?.page_size == 20)
        #expect(query?.language_code == nil)
        #expect(query?.foil == nil)
    }

    @Test func placesReservedOffersLastKeepingThePriceOrderInEachGroup() async {
        let api = FakeAPI()
        api.onGetCardOffers = { _ in
            offersPage([offer("a", reserved: true), offer("b"), offer("c", reserved: true), offer("d")], total: 4)
        }
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadOffers()

        #expect(model.offers == .loaded(
            offers: [offer("b"), offer("d"), offer("a", reserved: true), offer("c", reserved: true)],
            total: 4
        ))
        #expect(model.hasReservedOffer)
    }

    @Test func explainsNothingWhenNoOfferIsReserved() async {
        let api = FakeAPI()
        api.onGetCardOffers = { _ in offersPage([offer("a")], total: 1) }
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadOffers()

        #expect(!model.hasReservedOffer)
    }

    @Test func hidesTheOffersWhileLoadingAndWithoutAnyOffer() async {
        let api = FakeAPI()
        api.onGetCardOffers = { _ in offersPage([], total: 0) }
        let model = CardDetailViewModel(card: testCard(), api: api)
        #expect(model.offers == .loading)

        await model.loadOffers()

        #expect(model.offers == .loaded(offers: [], total: 0))
    }

    @Test func showsTheOffersOnceLoaded() async {
        let api = FakeAPI()
        api.onGetCardOffers = { _ in offersPage([offer("a")], total: 1) }
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadOffers()

        guard case let .loaded(offers, total) = model.offers else {
            Issue.record("the offers did not load")
            return
        }
        #expect(offers.count == 1)
        #expect(total == 1)
    }

    @Test func failsTheOffersWhenTheServerIsUnreachable() async {
        let api = FakeAPI()
        api.onGetCardOffers = { _ in throw APIError(code: nil, status: nil, isNetworkFailure: true) }
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadOffers()

        #expect(model.offers == .failed)
        #expect(!model.hasReservedOffer)
    }

    @Test func resolvesTheSetName() async {
        let api = FakeAPI()
        api.onGetSet = { _ in .ok(.init(body: .json(.init(code: "FIN", name: "Final Fantasy")))) }
        let model = CardDetailViewModel(card: testCard(), api: api)
        #expect(model.setName == "FIN")

        await model.loadSetName()

        #expect(model.setName == "Final Fantasy")
        #expect(model.isSetKnown)
    }

    @Test func keepsTheSetCodeWhenTheLookupFails() async {
        let api = FakeAPI()
        api.onGetSet = { _ in throw APIError(code: "set_not_found", status: 404) }
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadSetName()

        #expect(model.setName == "FIN")
        #expect(!model.isSetKnown)
    }

    @Test func saysThereIsNotEnoughDataWhenTheCardIsUnknown() async {
        let api = FakeAPI()
        api.onGetCardPriceHistory = { _ in throw APIError(code: "card_not_found", status: 404) }
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadHistory()

        #expect(model.history == .notEnoughData)
    }

    @Test func loadsAChartWhenThereIsEnoughHistory() async {
        let api = FakeAPI()
        api.onGetCardPriceHistory = { _ in
            .ok(.init(body: .json([
                PriceHistoryEntry(avg: 850, date: "2026-08-01", low: 800, trend: 880),
                PriceHistoryEntry(avg: 870, date: "2026-08-02", low: 830, trend: 900),
            ])))
        }
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadHistory()

        guard case let .ready(points) = model.history else {
            Issue.record("expected a chart, got \(model.history)")
            return
        }
        #expect(points.count == 2)
    }

    @Test func asksForTheHistoryOfTheImpressionInTheDisplayedFinish() async {
        let api = FakeAPI()
        var input: Operations.get_card_price_history.Input?
        api.onGetCardPriceHistory = {
            input = $0
            return .ok(.init(body: .json([])))
        }
        let model = CardDetailViewModel(card: testCard(foil: true), api: api)

        await model.loadHistory()

        #expect(input?.path.set_code == "FIN")
        #expect(input?.path.collector_number == "243")
        #expect(input?.query.foil == true)
    }

    @Test func takesThePriceGuideFromTheLastPointOfTheHistory() async {
        let api = FakeAPI()
        api.onGetCardPriceHistory = { _ in
            .ok(.init(body: .json([
                PriceHistoryEntry(avg: 850, date: "2026-08-01", low: 800, trend: 880),
                PriceHistoryEntry(avg: 870, date: "2026-08-02", low: 830, trend: 900),
            ])))
        }
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadHistory()

        #expect(model.priceGuide == PriceGuide(avg: 870, low: 830, trend: 900))
    }

    @Test func hasNoPriceGuideWithoutAnyPoint() async {
        let api = FakeAPI()
        api.onGetCardPriceHistory = { _ in .ok(.init(body: .json([]))) }
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadHistory()

        #expect(model.priceGuide == nil)
        #expect(model.history == .notEnoughData)
    }

    @Test func hasNoPriceGuideWhenTheHistoryFails() async {
        let api = FakeAPI()
        api.onGetCardPriceHistory = { _ in throw APIError(code: nil, status: nil, isNetworkFailure: true) }
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadHistory()

        #expect(model.priceGuide == nil)
    }

    @Test func saysThereIsNotEnoughDataForASinglePoint() async {
        let api = FakeAPI()
        api.onGetCardPriceHistory = { _ in
            .ok(.init(body: .json([PriceHistoryEntry(avg: 850, date: "2026-08-01", low: 800, trend: 880)])))
        }
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadHistory()

        #expect(model.history == .notEnoughData)
        #expect(model.priceGuide == PriceGuide(avg: 850, low: 800, trend: 880))
    }

    @Test func failsTheHistoryWhenTheServerIsUnreachable() async {
        let api = FakeAPI()
        api.onGetCardPriceHistory = { _ in throw APIError(code: nil, status: nil, isNetworkFailure: true) }
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadHistory()

        #expect(model.history == .failed)
    }

    private func entry(
        _ id: String,
        foil: Bool = false,
        quantity: Int32 = 2,
        purchase: Int32? = nil,
        language: String = "FR"
    ) -> CollectionEntryDetail {
        CollectionEntryDetail(
            added_at: "2026-01-05T10:00:00Z",
            foil: foil,
            id: id,
            language_code: language,
            purchase_price: purchase,
            quantity: quantity
        )
    }

    private func answer(
        _ api: FakeAPI,
        _ entries: [CollectionEntryDetail],
        reservedNormal: Int32 = 0,
        reservedFoil: Int32 = 0
    ) {
        api.onGetImpressionCollectionEntries = { _ in
            .ok(.init(body: .json(.init(
                entries: entries,
                reserved_quantity: .init(foil: reservedFoil, normal: reservedNormal)
            ))))
        }
    }

    @Test func hidesTheCollectionBeforeItLoadsAndWithoutAnyEntry() async {
        let api = FakeAPI()
        answer(api, [])
        let model = CardDetailViewModel(card: testCard(), api: api)
        #expect(!model.showsCollection)

        await model.loadCollection()

        #expect(!model.showsCollection)
        #expect(model.ownedRows.isEmpty)
    }

    @Test func proposesTheAdditionWhenTheDisplayedFinishHasNoEntry() async {
        let api = FakeAPI()
        answer(api, [entry("f", foil: true)])
        let model = CardDetailViewModel(card: testCard(foil: false), api: api)
        #expect(!model.proposesAddition)

        await model.loadCollection()

        #expect(model.proposesAddition)
        #expect(!model.showsNotInCollection)
        #expect(model.showsCollection)
    }

    @Test func stillProposesTheAdditionWhenTheDisplayedFinishHasAnEntry() async {
        let api = FakeAPI()
        answer(api, [entry("n")])
        let model = CardDetailViewModel(card: testCard(foil: false), api: api)

        await model.loadCollection()

        #expect(model.proposesAddition)
        #expect(!model.showsNotInCollection)
    }

    @Test func showsTheEntryOfAnotherLanguageThanTheCardWithoutSayingItIsMissing() async {
        let api = FakeAPI()
        answer(api, [entry("ja", language: "JA")])
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadCollection()

        #expect(model.showsCollection)
        #expect(!model.showsNotInCollection)
        #expect(model.collection.entries.map(\.language_code) == ["JA"])
    }

    @Test func reservationCoversEveryLanguageOfTheDisplayedFinish() async {
        let api = FakeAPI()
        answer(
            api,
            [entry("fr", language: "FR"), entry("en", language: "EN"), entry("ja-foil", foil: true, language: "JA")],
            reservedNormal: 2
        )
        let model = CardDetailViewModel(card: testCard(foil: false), api: api)

        await model.loadCollection()

        #expect(model.isReserved)
    }

    @Test func showsNotInCollectionOnlyWithoutAnyEntryOnceRead() async {
        let api = FakeAPI()
        answer(api, [])
        let model = CardDetailViewModel(card: testCard(), api: api)
        #expect(!model.showsNotInCollection)

        await model.loadCollection()

        #expect(model.showsNotInCollection)
        #expect(model.proposesAddition)
        #expect(!model.showsCollection)
    }

    @Test func proposesNothingWhenTheEntriesCouldNotBeRead() async {
        let api = FakeAPI()
        api.onGetImpressionCollectionEntries = { _ in throw APIError(code: nil, status: nil, isNetworkFailure: true) }
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadCollection()

        #expect(!model.proposesAddition)
        #expect(!model.showsNotInCollection)
    }

    @Test func showsTheCollectionAfterAnAdditionAndAReload() async {
        let api = FakeAPI()
        answer(api, [])
        let model = CardDetailViewModel(card: testCard(foil: false), api: api)
        await model.loadCollection()
        #expect(model.showsNotInCollection)

        answer(api, [entry("n")])
        await model.loadCollection()

        #expect(model.showsCollection)
        #expect(model.proposesAddition)
        #expect(!model.showsNotInCollection)
    }

    @Test func showsNotInCollectionAfterTheLastEntryIsRemovedAndAReload() async {
        let api = FakeAPI()
        answer(api, [entry("n")])
        let model = CardDetailViewModel(card: testCard(foil: false), api: api)
        await model.loadCollection()
        #expect(model.showsCollection)

        answer(api, [])
        await model.loadCollection()

        #expect(!model.showsCollection)
        #expect(model.showsNotInCollection)
        #expect(model.proposesAddition)
    }

    @Test func showsTheCollectionForAnEntryOfTheOtherFinishOnly() async {
        let api = FakeAPI()
        answer(api, [entry("f", foil: true, quantity: 4, purchase: 900)])
        let model = CardDetailViewModel(card: testCard(foil: false), api: api)

        await model.loadCollection()

        #expect(model.showsCollection)
        #expect(model.collection.entries.map(\.id) == ["f"])
    }

    @Test func listsOneRowPerEntryInTheOrderRead() async {
        let api = FakeAPI()
        answer(api, [entry("n", quantity: 2, purchase: 500), entry("f", foil: true, quantity: 4, purchase: 900)])
        let model = CardDetailViewModel(card: testCard(foil: true), api: api)

        await model.loadCollection()

        #expect(model.ownedRows.map(\.id) == ["n", "f"])
    }

    private func answerTrends(_ api: FakeAPI, normal: Int64?, foil: Int64?, reads: ((Bool) -> Void)? = nil) {
        api.onGetCardPriceHistory = { input in
            reads?(input.query.foil)
            guard let trend = input.query.foil == true ? foil : normal else { throw APIError(code: nil, status: 500) }
            return .ok(.init(body: .json([PriceHistoryEntry(avg: trend, date: "2026-08-01", low: trend, trend: trend)])))
        }
    }

    @Test func eachRowTakesTheTrendOfItsOwnFinish() async {
        let api = FakeAPI()
        answer(api, [entry("n", purchase: 500), entry("f", foil: true, purchase: 500)])
        answerTrends(api, normal: 1000, foil: 3000)
        let model = CardDetailViewModel(card: testCard(foil: false), api: api)

        await model.loadHistory()
        await model.loadCollection()

        #expect(model.ownedRows.map(\.trend) == [Price.euros(cents: 1000), Price.euros(cents: 3000)])
        #expect(model.ownedRows.map { $0.spread?.kind } == [.gain, .gain])
    }

    @Test func eachRowKeepsItsTrendWhateverTheOrderOfTheReads() async {
        let api = FakeAPI()
        answer(api, [entry("n", purchase: 500), entry("f", foil: true, purchase: 500)])
        answerTrends(api, normal: 1000, foil: 3000)
        let model = CardDetailViewModel(card: testCard(foil: false), api: api)

        await model.loadCollection()
        #expect(model.ownedRows.map(\.trend) == [nil, Price.euros(cents: 3000)])
        await model.loadHistory()

        #expect(model.ownedRows.map(\.trend) == [Price.euros(cents: 1000), Price.euros(cents: 3000)])
    }

    @Test func doesNotReadTheOtherFinishWhenThePlayerOnlyHasTheDisplayedOne() async {
        let api = FakeAPI()
        answer(api, [entry("n")])
        var reads: [Bool] = []
        answerTrends(api, normal: 1000, foil: 3000) { reads.append($0) }
        let model = CardDetailViewModel(card: testCard(foil: false), api: api)

        await model.loadCollection()

        #expect(reads.isEmpty)
    }

    @Test func leavesTheRowsOfTheOtherFinishWithoutTrendWhenItsReadFails() async {
        let api = FakeAPI()
        answer(api, [entry("n", purchase: 500), entry("f", foil: true, purchase: 500)])
        answerTrends(api, normal: 1000, foil: nil)
        let model = CardDetailViewModel(card: testCard(foil: false), api: api)

        await model.loadHistory()
        await model.loadCollection()

        #expect(model.collection.isLoaded)
        #expect(model.ownedRows.map(\.trend) == [Price.euros(cents: 1000), nil])
        #expect(model.ownedRows[1].spread == nil)
        #expect(model.ownedRows[1].paid != nil)
    }

    @Test func leavesRowsWithoutTrendOrSpreadWhenTheLastPointOfTheirFinishIsZero() async {
        let api = FakeAPI()
        answer(api, [entry("n", purchase: 500), entry("f", foil: true, purchase: 500)])
        answerTrends(api, normal: 0, foil: 0)
        let model = CardDetailViewModel(card: testCard(foil: false), api: api)

        await model.loadHistory()
        await model.loadCollection()

        #expect(model.ownedRows.map(\.trend) == [nil, nil])
        #expect(model.ownedRows.map(\.spread) == [nil, nil])
        #expect(model.ownedRows.allSatisfy { $0.paid != nil })
        #expect(model.priceGuide?.trend == 0)
    }

    @Test func aLateFailedReadDoesNotEraseTheTrendOfTheOtherFinish() async {
        let api = FakeAPI()
        answer(api, [entry("n", purchase: 500), entry("f", foil: true, purchase: 500)])
        nonisolated(unsafe) var reads = 0
        api.onGetCardPriceHistory = { _ in
            reads += 1
            let isFirst = reads == 1
            await Task.yield()
            guard isFirst else { throw APIError(code: nil, status: 500) }
            return .ok(.init(body: .json([PriceHistoryEntry(avg: 3000, date: "2026-08-01", low: 3000, trend: 3000)])))
        }
        let model = CardDetailViewModel(card: testCard(foil: false), api: api)

        async let first: Void = model.loadCollection()
        async let second: Void = model.loadCollection()
        _ = await (first, second)

        #expect(reads == 2)
        #expect(model.ownedRows.last?.trend == Price.euros(cents: 3000))
    }

    @Test func readsTheTrendOfTheOtherFinishAfterAnAdditionBringsItIn() async {
        let api = FakeAPI()
        answer(api, [entry("n")])
        var reads: [Bool] = []
        answerTrends(api, normal: 1000, foil: 3000) { reads.append($0) }
        let model = CardDetailViewModel(card: testCard(foil: false), api: api)
        await model.loadCollection()
        #expect(reads.isEmpty)

        answer(api, [entry("n"), entry("f", foil: true, purchase: 1000)])
        await model.loadCollection()

        #expect(reads == [true])
        #expect(model.ownedRows.last?.trend == Price.euros(cents: 3000))
    }

    @Test func isReservedWhenTheDisplayedFinishHasReservedCopies() async {
        let api = FakeAPI()
        answer(api, [entry("n"), entry("f", foil: true)], reservedNormal: 0, reservedFoil: 1)
        let normal = CardDetailViewModel(card: testCard(foil: false), api: api)
        let foil = CardDetailViewModel(card: testCard(foil: true), api: api)

        await normal.loadCollection()
        await foil.loadCollection()

        #expect(!normal.isReserved)
        #expect(foil.isReserved)
    }

    @Test func hidesTheCollectionWhenTheReadFails() async {
        let api = FakeAPI()
        api.onGetImpressionCollectionEntries = { _ in throw APIError(code: nil, status: nil, isNetworkFailure: true) }
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadCollection()

        #expect(!model.showsCollection)
        #expect(!model.isReserved)
    }

    @Test func listsTheSealedProductsTheCardWasOpenedIn() async {
        let api = FakeAPI()
        nonisolated(unsafe) var query: Operations.list_purchases.Input.Query?
        api.onListPurchases = { input in
            query = input.query
            return .ok(.init(body: .json(.init(
                items: [purchase("2", name: "Mon booster"), purchase("1")],
                page: 0,
                page_size: 100,
                total: 2
            ))))
        }
        let model = CardDetailViewModel(card: testCard(), api: api)

        #expect(!model.showsOpenedIn)
        await model.loadOpenedIn()

        #expect(model.showsOpenedIn)
        #expect(model.openedIn.map(\.id) == ["2", "1"])
        #expect(query?.kind == .sealed_product)
        #expect(query?.set_code == "FIN")
        #expect(query?.collector_number == "243")
        #expect(query?.language_code == nil)
    }

    @Test func hidesOpenedInWithoutAnyProductOrWhenTheReadFails() async {
        let api = FakeAPI()
        api.onListPurchases = { _ in .ok(.init(body: .json(.init(items: [], page: 0, page_size: 100, total: 0)))) }
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadOpenedIn()
        #expect(!model.showsOpenedIn)

        api.onListPurchases = { _ in throw APIError(code: "internal", status: 500) }
        await model.loadOpenedIn()
        #expect(!model.showsOpenedIn)
    }

    @Test func aFailingSectionLeavesTheOthersIntact() async {
        let api = FakeAPI()
        api.onGetImpressionCollectionEntries = { _ in throw APIError(code: "internal", status: 500) }
        api.onGetCardOffers = { _ in offersPage([offer("a")], total: 1) }
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadCollection()
        await model.loadOffers()

        #expect(model.offers == .loaded(offers: [offer("a")], total: 1))
    }

    @Test func startsATradeThroughTheSharedOpeningModule() async {
        let api = FakeAPI()
        api.onCreateTrade = { _ in .created(.init(body: .json(.init(id: "t9")))) }
        api.onAddTradeCard = { _ in .noContent(.init()) }
        let model = CardDetailViewModel(card: testCard(), api: api)

        let route = await model.tradeOpener.start(with: offer("mizzix_42"))

        #expect(route == TradeDetailRoute(id: "t9", partnerUsername: "mizzix_42"))
        #expect(api.calls == ["create_trade", "add_trade_card"])
    }
}
