import APIClient
import Testing

@testable import ArcaneExchangeCore

func purchase(
    _ id: String,
    type: SealedProductType = .BOOSTER,
    name: String? = nil,
    set: (String, String) = ("FDN", "Foundations"),
    cents: Int32 = 499,
    on day: String = "2026-11-13",
    cards: Int32? = nil,
    profitability: Int64? = nil,
    percent: Double? = nil
) -> Purchase {
    Purchase(
        amount_cents: cents,
        cards_count: cards,
        id: id,
        kind: .sealed_product,
        name: name,
        product_type: type,
        profitability_cents: profitability,
        profitability_percent: percent,
        purchased_on: day,
        set: .init(code: set.0, name: set.1)
    )
}

func singleCardPurchase(
    _ id: String,
    card: String = "Gobelin",
    cents: Int32 = 800,
    on day: String = "2026-11-13"
) -> Purchase {
    Purchase(
        amount_cents: cents,
        card: .init(
            collector_number: "87",
            language_code: "FR",
            name: card,
            set: .init(code: "FDN", name: "Foundations")
        ),
        foil: false,
        id: id,
        kind: .single_card,
        purchased_on: day,
        quantity: 4
    )
}

private func page(_ items: [Purchase], total: Int64? = nil) -> Operations.list_purchases.Output {
    .ok(.init(body: .json(.init(items: items, page: 0, page_size: 20, total: total ?? Int64(items.count)))))
}

@MainActor
struct PurchasesViewModelTests {
    @Test func readsEveryPageOfTheSealedProductsBeforeShowingThem() async {
        let api = FakeAPI()
        nonisolated(unsafe) var asked: [Int32?] = []
        api.onListPurchases = { input in
            asked.append(input.query.page)
            switch input.query.page {
            case 0: return page([purchase("3"), purchase("2")], total: 3)
            default: return page([purchase("1")], total: 3)
            }
        }
        let model = PurchasesViewModel(api: api)

        await model.reload()

        #expect(asked == [0, 1])
        #expect(model.paginator.items.map(\.id) == ["3", "2", "1"])
        #expect(!model.paginator.hasMore)
        #expect(model.paginator.phase == .content)
    }

    @Test func asksOnlyForTheSealedProducts() async {
        let api = FakeAPI()
        nonisolated(unsafe) var kinds: [Components.Schemas.PurchaseKindFilterParam?] = []
        api.onListPurchases = { input in
            kinds.append(input.query.kind)
            return page([purchase("1")])
        }
        let model = PurchasesViewModel(api: api)

        await model.reload()

        #expect(kinds == [.sealed_product])
    }

    @Test func showsTheTranslatedMessageWhenALaterPageFails() async {
        let api = FakeAPI()
        api.onListPurchases = { input in
            if input.query.page == 0 {
                return page([purchase("2")], total: 2)
            }
            throw APIError(code: "internal", status: 500)
        }
        let model = PurchasesViewModel(api: api)

        await model.reload()

        #expect(model.paginator.phase == .failed("Erreur technique, réessaie plus tard."))
    }

    @Test func loadsThePurchasesInTheOrderOfTheAPI() async {
        let api = FakeAPI()
        api.onListPurchases = { _ in page([purchase("2", on: "2026-11-13"), purchase("1", on: "2026-11-01")]) }
        let model = PurchasesViewModel(api: api)

        await model.reload()

        #expect(model.paginator.items.map(\.id) == ["2", "1"])
        #expect(model.paginator.total == 2)
        #expect(model.paginator.phase == .content)
    }

    @Test func asksTheFirstPageWithTheLargestPageSize() async {
        let api = FakeAPI()
        nonisolated(unsafe) var asked: (Int32?, Int32?)?
        api.onListPurchases = { input in
            asked = (input.query.page, input.query.page_size)
            return page([])
        }
        let model = PurchasesViewModel(api: api)

        await model.reload()

        #expect(asked?.0 == 0)
        #expect(asked?.1 == 100)
        #expect(model.paginator.phase == .empty)
    }

    @Test func showsTheTranslatedMessageOfAFailedLoad() async {
        let api = FakeAPI()
        api.onListPurchases = { _ in throw APIError(code: "internal", status: 500) }
        let model = PurchasesViewModel(api: api)

        await model.reload()

        #expect(model.paginator.phase == .failed("Erreur technique, réessaie plus tard."))
    }

    @Test func separatesTheClosedProductsFromTheOpenedOnes() async {
        let api = FakeAPI()
        api.onListPurchases = { _ in
            page([
                purchase("closed", cards: 0, profitability: 100, percent: 20),
                purchase("unknown"),
                purchase("opened", cards: 3, profitability: -50, percent: -10)
            ])
        }
        let model = PurchasesViewModel(api: api)

        await model.reload()

        #expect(model.closedProducts.map(\.id) == ["closed", "unknown"])
        #expect(model.months.flatMap(\.purchases).map(\.id) == ["opened"])
    }

    @Test func groupsTheOpenedProductsByMonthMostRecentFirstWithTheirNetGain() async {
        let api = FakeAPI()
        api.onListPurchases = { _ in
            page([
                purchase("a", on: "2026-11-20", cards: 5, profitability: 1000),
                purchase("b", on: "2026-11-02", cards: 2, profitability: -300),
                purchase("c", on: "2026-10-30", cards: 1, profitability: -200),
                purchase("d", on: "2026-11-01", cards: 1)
            ])
        }
        let model = PurchasesViewModel(api: api)

        await model.reload()

        #expect(model.months.map(\.id) == ["2026-11", "2026-10"])
        #expect(model.months.map(\.title) == ["novembre 2026", "octobre 2026"])
        #expect(model.months.map(\.netCents) == [700, -200])
        #expect(model.months[0].purchases.map(\.id) == ["a", "b", "d"])
    }

    @Test func aProductOfUnknownValueWeighsNothingOnItsMonth() async {
        let api = FakeAPI()
        api.onListPurchases = { _ in
            page([purchase("known", cards: 1, profitability: -300), purchase("unknown", cards: 4)])
        }
        let model = PurchasesViewModel(api: api)

        await model.reload()

        #expect(model.months.map(\.netCents) == [-300])
    }

    @Test func theWholeValueOfAnOfferedProductCountsInItsMonth() async {
        let api = FakeAPI()
        api.onListPurchases = { _ in
            page([
                purchase("offered", cents: 0, cards: 14, profitability: 1230),
                purchase("paid", cards: 1, profitability: -300)
            ])
        }
        let model = PurchasesViewModel(api: api)

        await model.reload()

        #expect(model.months.map(\.netCents) == [930])
    }

    @Test func totalsTheMonthsOverEveryPageRead() async {
        let api = FakeAPI()
        api.onListPurchases = { input in
            if input.query.page == 0 {
                return page([purchase("a", cards: 1, profitability: 500)], total: 2)
            }
            return page([purchase("b", cards: 1, profitability: 250)], total: 2)
        }
        let model = PurchasesViewModel(api: api)

        await model.reload()

        #expect(model.months.map(\.netCents) == [750])
    }

    @Test func deletesAPurchaseThenReloadsTheList() async {
        let api = FakeAPI()
        nonisolated(unsafe) var remaining = [purchase("2"), purchase("1")]
        api.onListPurchases = { _ in page(remaining) }
        nonisolated(unsafe) var deletedID: String?
        api.onDeletePurchase = { input in
            deletedID = input.path.id
            remaining.removeAll { $0.id == input.path.id }
            return .noContent(.init())
        }
        let model = PurchasesViewModel(api: api)
        await model.reload()

        await model.delete(purchase("2"))

        #expect(deletedID == "2")
        #expect(model.paginator.items.map(\.id) == ["1"])
        #expect(model.writeError == nil)
    }

    @Test func keepsTheListAndTranslatesARefusedDeletion() async {
        let api = FakeAPI()
        api.onListPurchases = { _ in page([purchase("1")]) }
        api.onDeletePurchase = { _ in throw APIError(code: "purchase_not_found", status: 404) }
        let model = PurchasesViewModel(api: api)
        await model.reload()

        await model.delete(purchase("1"))

        #expect(model.writeError == "Cet achat n'existe plus.")
        #expect(model.paginator.items.map(\.id) == ["1"])
        #expect(!model.isWriting)
    }
}
