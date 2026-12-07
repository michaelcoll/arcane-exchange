import APIClient
import Foundation
import Testing

@testable import ArcaneExchangeCore

private let added = Operations.add_collection_entry.Output.created(.init(body: .json(.init(
    entries: [],
    reserved_quantity: .init(foil: 0, normal: 0)
))))

private func binder(_ id: String, _ name: String, isOpen: Bool = false) -> Binder {
    Binder(copies: 0, id: id, is_open: isOpen, name: name)
}

@MainActor
private func stubBinders(_ api: FakeAPI, _ binders: [Binder]) {
    api.onListBinders = { _ in .ok(.init(body: .json(.init(binders: binders)))) }
}

@MainActor
private func stubHistory(_ api: FakeAPI, foil expected: Bool, trend: Int) {
    api.onGetCardPriceHistory = { input in
        #expect(input.query.foil == expected)
        return .ok(.init(body: .json([
            PriceHistoryEntry(avg: 1, date: "2026-08-02", low: 1, trend: Int64(trend)),
            PriceHistoryEntry(avg: 1, date: "2026-08-01", low: 1, trend: 1),
        ])))
    }
}

@MainActor
struct AddCardSheetViewModelTests {
    private func model(
        foil: Bool = false,
        trend: Int32? = nil,
        api: FakeAPI = FakeAPI(),
        defaults: UserDefaults = isolatedDefaults()
    ) -> AddCardSheetViewModel {
        AddCardSheetViewModel(card: testCard(foil: foil), trend: trend, api: api, defaults: defaults)
    }

    @Test func opensOnOneCopyOfTheFinishAndTheLanguageOfTheCard() {
        let sheet = model(foil: true)

        #expect(sheet.quantity == 1)
        #expect(sheet.foil)
        #expect(sheet.language == .french)
        #expect(sheet.binderID == nil)
        #expect(sheet.priceText.isEmpty)
    }

    @Test func fallsBackOnTheDefaultLanguageWhenTheCodeIsUnknown() {
        let sheet = AddCardSheetViewModel(
            card: CardBaseInfo(
                setCode: "FIN",
                collectorNumber: "1",
                languageCode: "xx",
                foil: false,
                name: "X",
                rarityCode: "C"
            ),
            trend: nil,
            api: FakeAPI(),
            defaults: isolatedDefaults()
        )
        let german = AddCardSheetViewModel(
            card: CardBaseInfo(
                setCode: "FIN",
                collectorNumber: "1",
                languageCode: "de",
                foil: false,
                name: "X",
                rarityCode: "C"
            ),
            trend: nil,
            api: FakeAPI(),
            defaults: isolatedDefaults()
        )

        #expect(sheet.language == .default)
        #expect(german.language == .german)
    }

    @Test func boundsTheQuantityFromOneTo255() {
        let sheet = model()

        sheet.quantity = 0
        #expect(sheet.quantity == 1)
        sheet.quantity = 300
        #expect(sheet.quantity == 255)
        sheet.quantity = 4
        #expect(sheet.quantity == 4)
    }

    @Test func sendsTheChoicesWithoutSealedProduct() async {
        let api = FakeAPI()
        nonisolated(unsafe) var sent: Components.Schemas.AddCollectionEntryRequest?
        api.onAddCollectionEntry = { input in
            if case let .json(body) = input.body { sent = body }
            return added
        }
        stubBinders(api, [binder("b-1", "Trade")])
        let sheet = model(api: api)
        await sheet.loadBinders()
        sheet.language = .japanese
        sheet.foil = true
        sheet.quantity = 4
        sheet.binderID = "b-1"
        sheet.priceText = "2,50"

        let accepted = await sheet.add()

        #expect(accepted)
        #expect(sent == .init(
            binder_id: "b-1",
            collector_number: "243",
            foil: true,
            language_code: "JA",
            purchase_price: 250,
            quantity: 4,
            set_code: "FIN"
        ))
    }

    @Test func prefillsThePriceWithTheTrendOfTheCardFinish() {
        #expect(model(trend: 880).priceText == "8,80")
        #expect(model(trend: nil).priceText.isEmpty)
    }

    @Test func thePriceFollowsTheFinishOnceTheOtherTrendIsRead() async {
        let api = FakeAPI()
        stubHistory(api, foil: true, trend: 2500)
        let sheet = model(foil: false, trend: 880, api: api)

        await sheet.loadOtherFinishTrend()
        sheet.foil = true

        #expect(sheet.priceText == "25,00")
        sheet.foil = false
        #expect(sheet.priceText == "8,80")
    }

    @Test func thePriceStaysEmptyWhenTheOtherTrendIsUnknown() async {
        let api = FakeAPI()
        api.onGetCardPriceHistory = { _ in .ok(.init(body: .json([]))) }
        let sheet = model(foil: false, trend: 880, api: api)

        await sheet.loadOtherFinishTrend()
        sheet.foil = true

        #expect(sheet.priceText.isEmpty)
    }

    @Test func thePriceStaysEmptyWhenReadingTheOtherTrendFails() async {
        let api = FakeAPI()
        api.onGetCardPriceHistory = { _ in throw URLError(.notConnectedToInternet) }
        let sheet = model(foil: false, trend: 880, api: api)

        await sheet.loadOtherFinishTrend()
        sheet.foil = true

        #expect(sheet.priceText.isEmpty)
    }

    @Test func sendsThePrefilledPriceOfTheChosenFinish() async {
        let api = FakeAPI()
        stubHistory(api, foil: true, trend: 2500)
        nonisolated(unsafe) var sent: Components.Schemas.AddCollectionEntryRequest?
        api.onAddCollectionEntry = { input in
            if case let .json(body) = input.body { sent = body }
            return added
        }
        let sheet = model(foil: false, trend: 880, api: api)
        await sheet.loadOtherFinishTrend()
        sheet.foil = true

        let accepted = await sheet.add()

        #expect(accepted)
        #expect(sent?.foil == true)
        #expect(sent?.purchase_price == 2500)
    }

    @Test func aTypedPriceIsNeverOverwrittenEvenWhenCleared() async {
        let api = FakeAPI()
        stubHistory(api, foil: true, trend: 2500)
        let sheet = model(foil: false, trend: 880, api: api)
        await sheet.loadOtherFinishTrend()

        sheet.priceText = "3"
        sheet.foil = true
        #expect(sheet.priceText == "3")

        sheet.priceText = ""
        sheet.foil = false
        #expect(sheet.priceText.isEmpty)
    }

    @Test func anEmptyPriceSendsNoPrice() async {
        let api = FakeAPI()
        nonisolated(unsafe) var sent: Components.Schemas.AddCollectionEntryRequest?
        api.onAddCollectionEntry = { input in
            if case let .json(body) = input.body { sent = body }
            return added
        }
        let sheet = model(trend: 880, api: api)
        sheet.priceText = "  "

        let accepted = await sheet.add()

        #expect(accepted)
        #expect(sent?.purchase_price == nil)
    }

    @Test func aPriceThatIsNotPositiveBlocksTheAdditionWithoutACall() async {
        let api = FakeAPI()
        let sheet = model(api: api)
        #expect(sheet.canSubmit)

        for text in ["0", "-1", "abc", "2,999"] {
            sheet.priceText = text
            #expect(!sheet.canSubmit)
            #expect(await !sheet.add())
        }

        #expect(api.calls.isEmpty)
    }

    @Test func offersTheNoBinderChoiceFirstWhenNothingWasUsed() async {
        let api = FakeAPI()
        stubBinders(api, [binder("b-1", "Trade")])
        let sheet = model(api: api)

        await sheet.loadBinders()

        #expect(sheet.binders.map(\.name) == ["Trade"])
        #expect(sheet.binderID == nil)
    }

    @Test func theLastBinderUsedIsTheNextDefault() async {
        let defaults = isolatedDefaults()
        let api = FakeAPI()
        api.onAddCollectionEntry = { _ in added }
        stubBinders(api, [binder("b-1", "Trade"), binder("b-2", "Réserve")])
        let first = model(api: api, defaults: defaults)
        await first.loadBinders()
        first.binderID = "b-2"
        _ = await first.add()

        let second = model(api: api, defaults: defaults)
        await second.loadBinders()

        #expect(second.binderID == "b-2")
    }

    @Test func aDeletedBinderFallsBackOnNoBinder() async {
        let defaults = isolatedDefaults()
        let api = FakeAPI()
        api.onAddCollectionEntry = { _ in added }
        stubBinders(api, [binder("b-1", "Trade")])
        let first = model(api: api, defaults: defaults)
        await first.loadBinders()
        first.binderID = "b-1"
        _ = await first.add()
        stubBinders(api, [])

        let second = model(api: api, defaults: defaults)
        await second.loadBinders()

        #expect(second.binderID == nil)
    }

    @Test func addingWithoutBinderForgetsTheLastBinder() async {
        let defaults = isolatedDefaults()
        let api = FakeAPI()
        api.onAddCollectionEntry = { _ in added }
        stubBinders(api, [binder("b-1", "Trade")])
        let first = model(api: api, defaults: defaults)
        await first.loadBinders()
        first.binderID = "b-1"
        _ = await first.add()
        let second = model(api: api, defaults: defaults)
        await second.loadBinders()
        second.binderID = nil
        _ = await second.add()

        let third = model(api: api, defaults: defaults)
        await third.loadBinders()

        #expect(third.binderID == nil)
    }

    @Test func aRefusedAdditionRemembersNothingAndShowsTheTranslatedError() async {
        let defaults = isolatedDefaults()
        let api = FakeAPI()
        api.onAddCollectionEntry = { _ in throw APIError(code: "card_not_in_catalog", status: 404) }
        stubBinders(api, [binder("b-1", "Trade")])
        let sheet = model(api: api, defaults: defaults)
        await sheet.loadBinders()
        sheet.binderID = "b-1"

        let accepted = await sheet.add()

        #expect(!accepted)
        #expect(sheet.writeError == "Cette carte n'existe pas dans le catalogue.")
        let next = model(api: api, defaults: defaults)
        await next.loadBinders()
        #expect(next.binderID == nil)
    }

    @Test func aCancelledAdditionShowsNoError() async {
        let api = FakeAPI()
        api.onAddCollectionEntry = { _ in throw CancellationError() }
        let sheet = model(api: api)

        let accepted = await sheet.add()

        #expect(!accepted)
        #expect(sheet.writeError == nil)
    }

    @Test func aFailedReadOfTheBindersLeavesNoBinder() async {
        let api = FakeAPI()
        api.onListBinders = { _ in throw APIError(code: nil, status: nil, isNetworkFailure: true) }
        let sheet = model(api: api)

        await sheet.loadBinders()

        #expect(sheet.binders.isEmpty)
        #expect(sheet.binderID == nil)
        #expect(sheet.binderName == "Sans binder")
    }

    @Test func theNoteFollowsTheVisibilityOfTheChosenBinder() async {
        let api = FakeAPI()
        stubBinders(api, [binder("b-1", "Trade", isOpen: true), binder("b-2", "Réserve")])
        let sheet = model(api: api)
        await sheet.loadBinders()

        #expect(!sheet.isTradable)

        sheet.binderID = "b-1"
        #expect(sheet.isTradable)

        sheet.binderID = "b-2"
        #expect(!sheet.isTradable)
    }

    @Test func theButtonTitleNamesTheCopiesAndTheBinder() async {
        let api = FakeAPI()
        stubBinders(api, [binder("b-1", "Trade")])
        let sheet = model(api: api)
        await sheet.loadBinders()
        sheet.quantity = 3
        #expect(sheet.buttonTitle == "Ajouter ×3 · Sans binder")

        sheet.binderID = "b-1"
        #expect(sheet.buttonTitle == "Ajouter ×3 · Trade")
    }
}
