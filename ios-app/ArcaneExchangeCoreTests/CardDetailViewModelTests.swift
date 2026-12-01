import APIClient
import Testing

@testable import ArcaneExchangeCore

@MainActor
struct CardDetailViewModelTests {
    @Test func loadsThePreviewAndTheTotalOfOffers() async {
        let api = FakeAPI()
        var query: Operations.get_card_offers.Input.Query?
        api.onGetCardOffers = { input in
            query = input.query
            return offersPage([offer("a"), offer("b"), offer("c")], total: 12, pageSize: 3)
        }
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadOffers()

        #expect(model.offers == .loaded(preview: [offer("a"), offer("b"), offer("c")], total: 12))
        #expect(query?.page == 0)
        #expect(query?.page_size == 3)
    }

    @Test func failsTheOffersWhenTheServerIsUnreachable() async {
        let api = FakeAPI()
        api.onGetCardOffers = { _ in throw APIError(code: nil, status: nil, isNetworkFailure: true) }
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadOffers()

        #expect(model.offers == .failed)
    }

    @Test func showsNoOffersWhenTheCardIsUnknown() async {
        let api = FakeAPI()
        api.onGetCardOffers = { _ in throw APIError(code: "card_not_found", status: 404) }
        let model = CardDetailViewModel(card: testCard(), api: api)

        await model.loadOffers()

        #expect(model.offers == .loaded(preview: [], total: 0))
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
        var foilCard = testCard()
        foilCard.foil = true
        let model = CardDetailViewModel(card: foilCard, api: api)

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
