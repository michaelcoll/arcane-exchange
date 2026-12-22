import APIClient
import Foundation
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

    /// One point per trend, a day apart, each with `low` 10 cents under it and `avg` 10 cents over.
    private func history(_ trends: [Int64]) -> [PriceHistoryEntry] {
        trends.enumerated().map { day, trend in
            PriceHistoryEntry(avg: trend + 10, date: "2026-08-0\(day + 1)", low: trend - 10, trend: trend)
        }
    }

    /// Answers the history of each finish from its trends; `nil` fails that read.
    private func answerHistories(_ api: FakeAPI, normal: [Int64]?, foil: [Int64]?) {
        api.onGetCardPriceHistory = { input in
            guard let trends = input.query.foil ? foil : normal else { throw APIError(code: nil, status: 500) }
            return .ok(.init(body: .json(history(trends))))
        }
    }

    @Test func showsTheNormalFinishThenTheFoilOne() async {
        let api = FakeAPI()
        answerHistories(api, normal: [880, 900], foil: [2000, 2100])
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadHistory()

        #expect(model.finishPrices.map(\.foil) == [false, true])
        #expect(model.finishPrices.map(\.guide) == [
            PriceGuide(avg: 910, low: 890, trend: 900),
            PriceGuide(avg: 2110, low: 2090, trend: 2100),
        ])
        for price in model.finishPrices {
            guard case let .ready(points) = price.chart else {
                Issue.record("expected a chart, got \(price.chart)")
                continue
            }
            #expect(points.count == 2)
        }
    }

    @Test func readsBothHistoriesInParallelAndShowsNothingUntilBothAnswered() async {
        let api = FakeAPI()
        let normal = AsyncStream<Void>.makeStream()
        let foil = AsyncStream<Void>.makeStream()
        api.onGetCardPriceHistory = { input in
            for await _ in input.query.foil ? foil.stream : normal.stream {}
            return .ok(.init(body: .json(history([900, 900]))))
        }
        let model = CardDetailViewModel(card: testCard(), api: api)

        async let load: Void = model.loadHistory()
        for _ in 0 ..< 1000 where api.calls.count < 2 {
            await Task.yield()
        }
        #expect(api.calls.count == 2)
        normal.continuation.finish()
        for _ in 0 ..< 100 {
            await Task.yield()
        }
        #expect(model.finishPrices.isEmpty)
        foil.continuation.finish()
        await load

        #expect(model.finishPrices.count == 2)
    }

    @Test func asksForTheHistoriesOfTheImpression() async {
        let api = FakeAPI()
        nonisolated(unsafe) var paths: [String] = []
        api.onGetCardPriceHistory = { input in
            paths.append("\(input.path.set_code)/\(input.path.collector_number)")
            return .ok(.init(body: .json([])))
        }
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadHistory()

        #expect(paths == ["FIN/243", "FIN/243"])
    }

    @Test(arguments: [false, true])
    func opensOnTheFinishOfTheCardAndGivesItsTrendToTheAdditionSheet(foil: Bool) async {
        let api = FakeAPI()
        answerHistories(api, normal: [900], foil: [2100])
        let model = CardDetailViewModel(card: testCard(foil: foil), api: api)

        await model.loadHistory()

        #expect(model.initialFoil == foil)
        #expect(model.priceGuide?.trend == (foil ? 2100 : 900))
    }

    @Test(arguments: [false, true])
    func hidesTheFinishWithoutAnyPointAndOpensOnTheOtherOne(foil: Bool) async {
        let api = FakeAPI()
        answerHistories(api, normal: foil ? [900, 900] : [], foil: foil ? [] : [2100, 2100])
        let model = CardDetailViewModel(card: testCard(foil: foil), api: api)

        await model.loadHistory()

        #expect(model.finishPrices.map(\.foil) == [!foil])
        #expect(model.initialFoil == !foil)
        #expect(model.priceGuide == nil)
    }

    @Test func showsASingleEmptyPriceOfTheCardsFinishWhenNeitherHasAnyPoint() async {
        let api = FakeAPI()
        answerHistories(api, normal: [], foil: [])
        let model = CardDetailViewModel(card: testCard(foil: true), api: api)

        await model.loadHistory()

        #expect(model.finishPrices == [FinishPrice(foil: true, guide: nil, chart: .notEnoughData)])
        #expect(model.priceGuide == nil)
    }

    @Test func takesAnUnknownCardForACardWithoutAnyPrice() async {
        let api = FakeAPI()
        api.onGetCardPriceHistory = { _ in throw APIError(code: "card_not_found", status: 404) }
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadHistory()

        #expect(model.finishPrices == [FinishPrice(foil: false, guide: nil, chart: .notEnoughData)])
    }

    @Test func showsThePriceOfASinglePointWithoutChartNorVariation() async {
        let api = FakeAPI()
        answerHistories(api, normal: [880], foil: [])
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadHistory()

        #expect(model.finishPrices == [
            FinishPrice(foil: false, guide: PriceGuide(avg: 890, low: 870, trend: 880), chart: .notEnoughData),
        ])
        #expect(model.finishPrices.first?.variation == nil)
    }

    @Test(arguments: [false, true])
    func keepsTheFinishWhoseReadFails(failingFoil: Bool) async {
        let api = FakeAPI()
        answerHistories(api, normal: failingFoil ? [900, 900] : nil, foil: failingFoil ? nil : [900, 900])
        let model = CardDetailViewModel(card: testCard(foil: failingFoil), api: api)

        await model.loadHistory()

        #expect(model.finishPrices.map(\.foil) == [false, true])
        #expect(model.initialFoil == failingFoil)
        #expect(model.finishPrices[failingFoil ? 1 : 0].chart == .failed)
        #expect(model.finishPrices[failingFoil ? 1 : 0].guide == nil)
        #expect(model.priceGuide == nil)
    }

    @Test func keepsWaitingWhenAReadIsCancelled() async {
        let api = FakeAPI()
        api.onGetCardPriceHistory = { input in
            if input.query.foil { throw CancellationError() }
            return .ok(.init(body: .json(history([900, 900]))))
        }
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadHistory()

        #expect(model.finishPrices.isEmpty)
    }

    @Test func keepsThePricesShownWhenAReloadIsCancelled() async {
        let api = FakeAPI()
        answerHistories(api, normal: [900, 900], foil: [2000, 2100])
        let model = CardDetailViewModel(card: testCard(), api: api)
        await model.loadHistory()
        let shown = model.finishPrices
        api.onGetCardPriceHistory = { _ in throw URLError(.cancelled) }

        await model.loadHistory()

        #expect(model.finishPrices == shown)
    }

    @Test func keepsThePricesShownOfTheFinishWhoseReloadFails() async {
        let api = FakeAPI()
        answerHistories(api, normal: [900, 900], foil: [2000, 2100])
        let model = CardDetailViewModel(card: testCard(), api: api)
        await model.loadHistory()
        let foilShown = model.finishPrices[1]
        answerHistories(api, normal: [950, 950], foil: nil)

        await model.loadHistory()

        #expect(model.finishPrices.map { $0.guide?.trend } == [950, 2100])
        #expect(model.finishPrices[1] == foilShown)
    }

    @Test func comparesTheFirstAndTheLastTrendOfEachFinish() async {
        let api = FakeAPI()
        answerHistories(api, normal: [1000, 5000, 1200], foil: [1000, 800])
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadHistory()

        #expect(model.finishPrices.map { $0.variation?.percentLabel } == ["▴ +20,0 %", "▾ −20,0 %"])
        #expect(model.finishPrices.map { $0.variation?.isRising } == [true, false])
    }

    @Test func namesEachFinishAndItsPrice() {
        let normal = FinishPrice(foil: false, guide: PriceGuide(avg: 910, low: 890, trend: 900), chart: .notEnoughData)
        let foil = FinishPrice(foil: true, guide: nil, chart: .failed)

        #expect(normal.title == "tendance normale")
        #expect(foil.title == "tendance foil")
        #expect(normal.accessibilityLabel == "Prix normal, tendance \(Price.euros(cents: 900))")
        #expect(foil.accessibilityLabel == "Prix foil, tendance indisponible")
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

        await model.collection.load()

        #expect(!model.showsCollection)
        #expect(model.ownedRows.isEmpty)
    }

    @Test func proposesTheAdditionWhenTheDisplayedFinishHasNoEntry() async {
        let api = FakeAPI()
        answer(api, [entry("f", foil: true)])
        let model = CardDetailViewModel(card: testCard(foil: false), api: api)
        #expect(!model.proposesAddition)

        await model.collection.load()

        #expect(model.proposesAddition)
        #expect(!model.showsNotInCollection)
        #expect(model.showsCollection)
    }

    @Test func stillProposesTheAdditionWhenTheDisplayedFinishHasAnEntry() async {
        let api = FakeAPI()
        answer(api, [entry("n")])
        let model = CardDetailViewModel(card: testCard(foil: false), api: api)

        await model.collection.load()

        #expect(model.proposesAddition)
        #expect(!model.showsNotInCollection)
    }

    @Test func showsTheEntryOfAnotherLanguageThanTheCardWithoutSayingItIsMissing() async {
        let api = FakeAPI()
        answer(api, [entry("ja", language: "JA")])
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.collection.load()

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

        await model.collection.load()

        #expect(model.isReserved)
    }

    @Test func showsNotInCollectionOnlyWithoutAnyEntryOnceRead() async {
        let api = FakeAPI()
        answer(api, [])
        let model = CardDetailViewModel(card: testCard(), api: api)
        #expect(!model.showsNotInCollection)

        await model.collection.load()

        #expect(model.showsNotInCollection)
        #expect(model.proposesAddition)
        #expect(!model.showsCollection)
    }

    @Test func proposesNothingWhenTheEntriesCouldNotBeRead() async {
        let api = FakeAPI()
        api.onGetImpressionCollectionEntries = { _ in throw APIError(code: nil, status: nil, isNetworkFailure: true) }
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.collection.load()

        #expect(!model.proposesAddition)
        #expect(!model.showsNotInCollection)
    }

    @Test func showsTheCollectionAfterAnAdditionAndAReload() async {
        let api = FakeAPI()
        answer(api, [])
        let model = CardDetailViewModel(card: testCard(foil: false), api: api)
        await model.collection.load()
        #expect(model.showsNotInCollection)

        answer(api, [entry("n")])
        await model.collection.load()

        #expect(model.showsCollection)
        #expect(model.proposesAddition)
        #expect(!model.showsNotInCollection)
    }

    @Test func showsNotInCollectionAfterTheLastEntryIsRemovedAndAReload() async {
        let api = FakeAPI()
        answer(api, [entry("n")])
        let model = CardDetailViewModel(card: testCard(foil: false), api: api)
        await model.collection.load()
        #expect(model.showsCollection)

        answer(api, [])
        await model.collection.load()

        #expect(!model.showsCollection)
        #expect(model.showsNotInCollection)
        #expect(model.proposesAddition)
    }

    @Test func showsTheCollectionForAnEntryOfTheOtherFinishOnly() async {
        let api = FakeAPI()
        answer(api, [entry("f", foil: true, quantity: 4, purchase: 900)])
        let model = CardDetailViewModel(card: testCard(foil: false), api: api)

        await model.collection.load()

        #expect(model.showsCollection)
        #expect(model.collection.entries.map(\.id) == ["f"])
    }

    @Test func listsOneRowPerEntryInTheOrderRead() async {
        let api = FakeAPI()
        answer(api, [entry("n", quantity: 2, purchase: 500), entry("f", foil: true, quantity: 4, purchase: 900)])
        let model = CardDetailViewModel(card: testCard(foil: true), api: api)

        await model.collection.load()

        #expect(model.ownedRows.map(\.id) == ["n", "f"])
    }

    @Test func eachRowTakesTheTrendOfItsOwnFinishFromTheHistoriesAlone() async {
        let api = FakeAPI()
        answer(api, [entry("n", purchase: 500), entry("f", foil: true, purchase: 500)])
        answerHistories(api, normal: [1000], foil: [3000])
        let model = CardDetailViewModel(card: testCard(foil: false), api: api)

        await model.loadHistory()
        await model.collection.load()

        #expect(model.ownedRows.map(\.trend) == [Price.euros(cents: 1000), Price.euros(cents: 3000)])
        #expect(model.ownedRows.map { $0.spread?.kind } == [.gain, .gain])
        #expect(api.calls.count(where: { $0 == "get_card_price_history" }) == 2)
    }

    @Test func rowsReadBeforeTheHistoriesTakeTheirTrendOnceTheyAnswer() async {
        let api = FakeAPI()
        answer(api, [entry("n"), entry("f", foil: true)])
        answerHistories(api, normal: [1000], foil: [3000])
        let model = CardDetailViewModel(card: testCard(foil: false), api: api)

        await model.collection.load()
        #expect(model.ownedRows.map(\.trend) == [nil, nil])
        await model.loadHistory()

        #expect(model.ownedRows.map(\.trend) == [Price.euros(cents: 1000), Price.euros(cents: 3000)])
    }

    @Test func leavesTheRowsOfAFinishWithoutTrendWhenItsReadFails() async {
        let api = FakeAPI()
        answer(api, [entry("n", purchase: 500), entry("f", foil: true, purchase: 500)])
        answerHistories(api, normal: [1000], foil: nil)
        let model = CardDetailViewModel(card: testCard(foil: false), api: api)

        await model.loadHistory()
        await model.collection.load()

        #expect(model.collection.isLoaded)
        #expect(model.ownedRows.map(\.trend) == [Price.euros(cents: 1000), nil])
        #expect(model.ownedRows[1].spread == nil)
        #expect(model.ownedRows[1].paid != nil)
    }

    @Test func isReservedWhenTheDisplayedFinishHasReservedCopies() async {
        let api = FakeAPI()
        answer(api, [entry("n"), entry("f", foil: true)], reservedNormal: 0, reservedFoil: 1)
        let normal = CardDetailViewModel(card: testCard(foil: false), api: api)
        let foil = CardDetailViewModel(card: testCard(foil: true), api: api)

        await normal.collection.load()
        await foil.collection.load()

        #expect(!normal.isReserved)
        #expect(foil.isReserved)
    }

    @Test func hidesTheCollectionWhenTheReadFails() async {
        let api = FakeAPI()
        api.onGetImpressionCollectionEntries = { _ in throw APIError(code: nil, status: nil, isNetworkFailure: true) }
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.collection.load()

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

        await model.collection.load()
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
