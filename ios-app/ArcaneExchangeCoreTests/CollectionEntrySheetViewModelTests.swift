import APIClient
import Foundation
import Testing

@testable import ArcaneExchangeCore

private let added = Operations.add_collection_entry.Output.created(.init(body: .json(.init(
    entries: [],
    reserved_quantity: .init(foil: 0, normal: 0)
))))

private let answered = Components.Schemas.CardEntriesResponse(
    entries: [],
    reserved_quantity: .init(foil: 0, normal: 0)
)

private func binder(_ id: String, _ name: String, isOpen: Bool = false) -> Binder {
    Binder(copies: 0, id: id, is_open: isOpen, name: name)
}

private func entry(
    _ id: String = "e-1",
    foil: Bool = false,
    quantity: Int32 = 4,
    binder: String? = nil,
    purchase: Int32? = nil
) -> CollectionEntryDetail {
    CollectionEntryDetail(
        added_at: "2026-01-05T10:00:00Z",
        binder: binder.map { .init(id: "b-\($0)", name: $0) },
        foil: foil,
        id: id,
        language_code: "FR",
        purchase_price: purchase,
        quantity: quantity
    )
}

@MainActor
private func stubBinders(_ api: FakeAPI, _ binders: [Binder]) {
    api.onListBinders = { _ in .ok(.init(body: .json(.init(binders: binders)))) }
}

@MainActor
private func stubReceivingBinder(_ api: FakeAPI, id: String?) {
    api.onGetReceivingBinder = { _ in
        .ok(.init(body: .json(.init(binder: id.map { ReceivingBinder(id: $0, name: $0) }))))
    }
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

/// Holds the `add_collection_entry` call until the test releases it, to keep a write in flight.
private final class WriteGate: @unchecked Sendable {
    private let lock = NSLock()
    private var waiting: CheckedContinuation<Void, Never>?

    func hold() async {
        await withCheckedContinuation { continuation in
            lock.withLock { waiting = continuation }
        }
    }

    func release() {
        lock.withLock { waiting }?.resume()
    }

    func waitForRequest() async {
        while lock.withLock({ waiting == nil }) {
            await Task.yield()
        }
    }
}

@MainActor
struct CollectionEntrySheetViewModelTests {
    private func adding(
        foil: Bool = false,
        trend: Int32? = nil,
        api: FakeAPI = FakeAPI()
    ) -> CollectionEntrySheetViewModel {
        CollectionEntrySheetViewModel(card: testCard(foil: foil), trend: trend, api: api)
    }

    private func editing(
        _ entry: CollectionEntryDetail = entry(),
        api: FakeAPI = FakeAPI()
    ) -> CollectionEntrySheetViewModel {
        CollectionEntrySheetViewModel(entry: entry, api: api)
    }

    @Test func addingOpensOnOneCopyOfTheFinishAndTheLanguageOfTheCard() {
        let sheet = adding(foil: true)

        #expect(sheet.action == .add)
        #expect(sheet.quantity == 1)
        #expect(sheet.foil)
        #expect(sheet.language == .french)
        #expect(sheet.binderID == nil)
        #expect(sheet.priceText.isEmpty)
    }

    @Test func addingFallsBackOnTheDefaultLanguageWhenTheCodeIsUnknown() {
        let unknown = CollectionEntrySheetViewModel(
            card: CardBaseInfo(
                setCode: "FIN",
                collectorNumber: "1",
                languageCode: "xx",
                foil: false,
                name: "X",
                rarityCode: "C"
            ),
            trend: nil,
            api: FakeAPI()
        )

        #expect(unknown.language == .default)
    }

    @Test func theQuantityStaysFromOneTo255() {
        let sheet = adding()

        sheet.quantity = 0
        #expect(sheet.quantity == 1)
        sheet.quantity = 300
        #expect(sheet.quantity == 255)
        sheet.quantity = 4
        #expect(sheet.quantity == 4)
    }

    @Test func addingSendsTheChoicesWithoutSealedProduct() async {
        let api = FakeAPI()
        nonisolated(unsafe) var sent: Components.Schemas.AddCollectionEntryRequest?
        api.onAddCollectionEntry = { input in
            if case let .json(body) = input.body { sent = body }
            return added
        }
        stubBinders(api, [binder("b-1", "Trade")])
        let sheet = adding(api: api)
        await sheet.loadBinders()
        sheet.language = .japanese
        sheet.foil = true
        sheet.quantity = 4
        sheet.binderID = "b-1"
        sheet.priceText = "2,50"

        let accepted = await sheet.submit()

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

    @Test func addingPrefillsThePriceWithTheTrendOfTheCardFinish() {
        #expect(adding(trend: 880).priceText == "8,80")
        #expect(adding(trend: nil).priceText.isEmpty)
    }

    @Test func thePriceFollowsTheFinishOnceTheOtherTrendIsRead() async {
        let api = FakeAPI()
        stubHistory(api, foil: true, trend: 2500)
        let sheet = adding(foil: false, trend: 880, api: api)

        await sheet.loadMissingTrends()
        sheet.foil = true

        #expect(sheet.priceText == "25,00")
        sheet.foil = false
        #expect(sheet.priceText == "8,80")
        #expect(api.calls == ["get_card_price_history"])
    }

    @Test func theTrendOfTheCardFinishIsReadWhenTheCardScreenHadNone() async {
        let api = FakeAPI()
        api.onGetCardPriceHistory = { input in
            .ok(.init(body: .json([
                PriceHistoryEntry(avg: 1, date: "2026-08-02", low: 1, trend: input.query.foil == true ? 2500 : 880),
            ])))
        }
        let sheet = adding(foil: false, trend: nil, api: api)
        #expect(sheet.priceText.isEmpty)

        await sheet.loadMissingTrends()

        #expect(sheet.priceText == "8,80")
        sheet.foil = true
        #expect(sheet.priceText == "25,00")
    }

    @Test func aTrendReadLateNeverOverwritesAPriceThePlayerTyped() async {
        let api = FakeAPI()
        api.onGetCardPriceHistory = { _ in
            .ok(.init(body: .json([PriceHistoryEntry(avg: 1, date: "2026-08-02", low: 1, trend: 880)])))
        }
        let sheet = adding(foil: false, trend: nil, api: api)
        sheet.priceText = "3"

        await sheet.loadMissingTrends()

        #expect(sheet.priceText == "3")
    }

    @Test func thePriceStaysEmptyWhenTheOtherTrendIsUnknown() async {
        let api = FakeAPI()
        api.onGetCardPriceHistory = { _ in .ok(.init(body: .json([]))) }
        let sheet = adding(foil: false, trend: 880, api: api)

        await sheet.loadMissingTrends()
        sheet.foil = true

        #expect(sheet.priceText.isEmpty)
    }

    @Test func thePriceStaysEmptyWhenReadingTheOtherTrendFails() async {
        let api = FakeAPI()
        api.onGetCardPriceHistory = { _ in throw URLError(.notConnectedToInternet) }
        let sheet = adding(foil: false, trend: 880, api: api)

        await sheet.loadMissingTrends()
        sheet.foil = true

        #expect(sheet.priceText.isEmpty)
    }

    @Test func addingSendsThePrefilledPriceOfTheChosenFinish() async {
        let api = FakeAPI()
        stubHistory(api, foil: true, trend: 2500)
        nonisolated(unsafe) var sent: Components.Schemas.AddCollectionEntryRequest?
        api.onAddCollectionEntry = { input in
            if case let .json(body) = input.body { sent = body }
            return added
        }
        let sheet = adding(foil: false, trend: 880, api: api)
        await sheet.loadMissingTrends()
        sheet.foil = true

        let accepted = await sheet.submit()

        #expect(accepted)
        #expect(sent?.foil == true)
        #expect(sent?.purchase_price == 2500)
    }

    @Test func aTypedPriceIsNeverOverwrittenEvenWhenCleared() async {
        let api = FakeAPI()
        stubHistory(api, foil: true, trend: 2500)
        let sheet = adding(foil: false, trend: 880, api: api)
        await sheet.loadMissingTrends()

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
        let sheet = adding(trend: 880, api: api)
        sheet.priceText = "  "

        let accepted = await sheet.submit()

        #expect(accepted)
        #expect(sent?.purchase_price == nil)
    }

    @Test func aPriceThatIsNotPositiveBlocksTheAdditionWithoutACall() async {
        let api = FakeAPI()
        let sheet = adding(api: api)
        #expect(sheet.canSubmit)

        for text in ["0", "-1", "abc", "2,999"] {
            sheet.priceText = text
            #expect(!sheet.canSubmit)
            #expect(await !sheet.submit())
        }

        #expect(api.calls.isEmpty)
    }

    @Test func aRefusedAdditionShowsTheTranslatedError() async {
        let api = FakeAPI()
        api.onAddCollectionEntry = { _ in throw APIError(code: "card_not_in_catalog", status: 404) }
        let sheet = adding(api: api)

        let accepted = await sheet.submit()

        #expect(!accepted)
        #expect(sheet.writeError == "Cette carte n'existe pas dans le catalogue.")
    }

    @Test func aCancelledAdditionShowsNoError() async {
        let api = FakeAPI()
        api.onAddCollectionEntry = { _ in throw CancellationError() }
        let sheet = adding(api: api)

        let accepted = await sheet.submit()

        #expect(!accepted)
        #expect(sheet.writeError == nil)
    }

    @Test func anAdditionOpensOnTheReceivingBinder() async {
        let api = FakeAPI()
        stubBinders(api, [binder("b-1", "Trade"), binder("b-2", "Réserve")])
        stubReceivingBinder(api, id: "b-2")
        let sheet = adding(api: api)

        await sheet.loadBinders()

        #expect(sheet.binders.map(\.name) == ["Trade", "Réserve"])
        #expect(sheet.binderID == "b-2")
    }

    @Test func anAdditionOpensOnNoBinderWithoutReceivingBinder() async {
        let api = FakeAPI()
        stubBinders(api, [binder("b-1", "Trade")])
        stubReceivingBinder(api, id: nil)
        let sheet = adding(api: api)

        await sheet.loadBinders()

        #expect(sheet.binderID == nil)
    }

    @Test func aReceivingBinderMissingFromTheListFallsBackOnNoBinder() async {
        let api = FakeAPI()
        stubBinders(api, [binder("b-1", "Trade")])
        stubReceivingBinder(api, id: "b-gone")
        let sheet = adding(api: api)

        await sheet.loadBinders()

        #expect(sheet.binderID == nil)
    }

    @Test func aFailedReadOfTheReceivingBinderKeepsTheBindersAndNoBinder() async {
        let api = FakeAPI()
        stubBinders(api, [binder("b-1", "Trade")])
        api.onGetReceivingBinder = { _ in throw APIError(code: nil, status: nil, isNetworkFailure: true) }
        let sheet = adding(api: api)

        await sheet.loadBinders()

        #expect(sheet.binders.map(\.name) == ["Trade"])
        #expect(sheet.binderID == nil)
    }

    @Test func aBinderChosenBeforeTheReadsIsNotOverwritten() async {
        let api = FakeAPI()
        stubBinders(api, [binder("b-1", "Trade"), binder("b-2", "Réserve")])
        stubReceivingBinder(api, id: "b-2")
        let sheet = adding(api: api)

        sheet.binderID = "b-1"
        await sheet.loadBinders()

        #expect(sheet.binderID == "b-1")
    }

    @Test func editingKeepsTheBinderOfTheEntryWhateverTheReceivingBinder() async {
        let api = FakeAPI()
        stubBinders(api, [binder("b-Réserve", "Réserve"), binder("b-2", "Trade")])
        stubReceivingBinder(api, id: "b-2")
        let sheet = editing(entry(binder: "Réserve"), api: api)

        await sheet.loadBinders()

        #expect(sheet.binderID == "b-Réserve")
    }

    @Test func aFailedReadOfTheBindersLeavesNoBinder() async {
        let api = FakeAPI()
        api.onListBinders = { _ in throw APIError(code: nil, status: nil, isNetworkFailure: true) }
        let sheet = adding(api: api)

        await sheet.loadBinders()

        #expect(sheet.binders.isEmpty)
        #expect(sheet.binderID == nil)
    }

    @Test func theMenuAlwaysOffersTheBinderOfTheEntry() async {
        let api = FakeAPI()
        let sheet = editing(entry(binder: "Réserve"), api: api)
        #expect(sheet.binderChoices.map(\.id) == ["b-Réserve"])
        #expect(sheet.binderChoices.map(\.name) == ["Réserve"])

        stubBinders(api, [binder("b-1", "Trade")])
        await sheet.loadBinders()
        #expect(sheet.binderChoices.map(\.id) == ["b-Réserve", "b-1"])

        stubBinders(api, [binder("b-Réserve", "Réserve"), binder("b-1", "Trade")])
        await sheet.loadBinders()
        #expect(sheet.binderChoices.map(\.id) == ["b-Réserve", "b-1"])
    }

    @Test func theMenuKeepsTheBinderOfTheEntryWhenReadingTheBindersFails() async {
        let api = FakeAPI()
        api.onListBinders = { _ in throw APIError(code: nil, status: nil, isNetworkFailure: true) }
        let sheet = editing(entry(binder: "Réserve"), api: api)

        await sheet.loadBinders()

        #expect(sheet.binderChoices.map(\.id) == ["b-Réserve"])
    }

    @Test func theTitleAndTheButtonFollowTheAction() async {
        let addition = adding()
        #expect(addition.title == "Ajouter")
        #expect(addition.buttonTitle == "Ajouter")

        let api = FakeAPI()
        stubBinders(api, [binder("b-2", "Trade")])
        let edit = editing(entry(binder: "Réserve"), api: api)
        #expect(edit.title == "Exemplaire")
        #expect(edit.buttonTitle == "Enregistrer")

        edit.binderID = "b-2"
        #expect(edit.title == "Exemplaire")
        #expect(edit.buttonTitle == "Déplacer")
    }

    @Test func theNoteFollowsTheOpennessOfTheChosenBinder() async {
        let api = FakeAPI()
        stubBinders(api, [binder("b-1", "Trade", isOpen: true), binder("b-2", "Réserve")])
        let sheet = adding(api: api)
        await sheet.loadBinders()
        let closed = "Binder fermé à l'échange : la carte compte dans ta valeur mais n'est pas proposée."
        let open = "Ouvert à l'échange : la carte peut être proposée, selon tes réglages."
        let none = "Sans binder : la carte compte dans ta valeur mais n'est pas proposée."

        #expect(sheet.note == none)
        sheet.binderID = "b-1"
        #expect(sheet.note == open)
        sheet.binderID = "b-2"
        #expect(sheet.note == closed)
    }

    @Test func thereIsNoNoteWhileTheOpennessOfTheChosenBinderIsUnknown() async {
        let api = FakeAPI()
        api.onListBinders = { _ in throw APIError(code: nil, status: nil, isNetworkFailure: true) }
        let sheet = editing(entry(binder: "Réserve"), api: api)
        #expect(sheet.note == nil)

        await sheet.loadBinders()

        #expect(sheet.note == nil)
    }

    @Test func editingOpensOnTheValuesOfTheEntryWithoutPrefillingAMissingPrice() {
        let priced = editing(entry(foil: true, quantity: 3, binder: "Réserve", purchase: 1250))
        let unpriced = editing(entry())

        #expect(priced.action == .edit)
        #expect(priced.quantity == 3)
        #expect(priced.foil)
        #expect(priced.priceText == "12,50")
        #expect(priced.binderID == "b-Réserve")
        #expect(unpriced.priceText.isEmpty)
        #expect(unpriced.binderID == nil)
    }

    @Test func editingCannotBeSavedUntilSomethingChanged() {
        let sheet = editing(entry(purchase: 800))
        #expect(!sheet.canSubmit)

        sheet.quantity = 5
        #expect(sheet.canSubmit)

        sheet.quantity = 4
        #expect(!sheet.canSubmit)
        sheet.foil = true
        #expect(sheet.canSubmit)
    }

    @Test func editingSendsOnlyWhatChanged() async {
        let api = FakeAPI()
        nonisolated(unsafe) var sent: Components.Schemas.UpdateCollectionEntryRequest?
        nonisolated(unsafe) var updated: String?
        api.onUpdateCollectionEntry = { input in
            updated = input.path.id
            if case let .json(body) = input.body { sent = body }
            return .ok(.init(body: .json(answered)))
        }
        let sheet = editing(entry("e-9", purchase: 800), api: api)
        sheet.quantity = 5

        let accepted = await sheet.submit()

        #expect(accepted)
        #expect(updated == "e-9")
        #expect(sent == .init(foil: nil, purchase_price: nil, quantity: 5))
        #expect(api.calls == ["update_collection_entry"])
    }

    @Test func editingCanChangeTheFinishAndThePriceInOneCall() async {
        let api = FakeAPI()
        nonisolated(unsafe) var sent: Components.Schemas.UpdateCollectionEntryRequest?
        api.onUpdateCollectionEntry = { input in
            if case let .json(body) = input.body { sent = body }
            return .ok(.init(body: .json(answered)))
        }
        let sheet = editing(entry(purchase: 800), api: api)
        sheet.foil = true
        sheet.priceText = "2,50"

        _ = await sheet.submit()

        #expect(sent == .init(foil: true, purchase_price: 250, quantity: nil))
    }

    @Test(arguments: ["abc", "0", "-3", "1,234"])
    func aPriceThatIsNotAnAmountBlocksTheEditWithoutACall(text: String) async {
        let api = FakeAPI()
        let sheet = editing(entry(purchase: 800), api: api)
        sheet.quantity = 5
        sheet.priceText = text

        #expect(!sheet.canSubmit)
        #expect(await !sheet.submit())
        #expect(api.calls.isEmpty)
    }

    @Test func clearingAnExistingPriceEnablesTheSave() {
        let sheet = editing(entry(purchase: 800))
        #expect(!sheet.canSubmit)

        sheet.priceText = " "

        #expect(sheet.canSubmit)
    }

    @Test func clearingThePriceAloneSendsOnlyTheClearing() async {
        let api = FakeAPI()
        nonisolated(unsafe) var cleared: String?
        api.onClearPurchasePrice = { input in
            cleared = input.path.id
            return .ok(.init(body: .json(answered)))
        }
        let sheet = editing(entry("e-3", purchase: 800), api: api)
        sheet.priceText = ""

        let accepted = await sheet.submit()

        #expect(accepted)
        #expect(cleared == "e-3")
        #expect(api.calls == ["clear_purchase_price"])
        #expect(!sheet.entriesChangedDespiteError)
    }

    @Test func clearingThePriceWithAnotherChangeClearsFirstThenUpdatesWithoutPrice() async {
        let api = FakeAPI()
        nonisolated(unsafe) var sent: Components.Schemas.UpdateCollectionEntryRequest?
        api.onClearPurchasePrice = { _ in .ok(.init(body: .json(answered))) }
        api.onUpdateCollectionEntry = { input in
            if case let .json(body) = input.body { sent = body }
            return .ok(.init(body: .json(answered)))
        }
        let sheet = editing(entry(purchase: 800), api: api)
        sheet.priceText = ""
        sheet.foil = true

        let accepted = await sheet.submit()

        #expect(accepted)
        #expect(api.calls == ["clear_purchase_price", "update_collection_entry"])
        #expect(sent == .init(foil: true, purchase_price: nil, quantity: nil))
    }

    @Test func aFailedClearingSendsNoUpdate() async {
        let api = FakeAPI()
        api.onClearPurchasePrice = { _ in throw APIError(code: "collection_entry_not_found", status: 404) }
        let sheet = editing(entry(purchase: 800), api: api)
        sheet.priceText = ""
        sheet.quantity = 2

        let accepted = await sheet.submit()

        #expect(!accepted)
        #expect(api.calls == ["clear_purchase_price"])
        #expect(sheet.writeError == "Cet exemplaire n'existe plus dans ta collection.")
        #expect(!sheet.entriesChangedDespiteError)
    }

    @Test func anUpdateRefusedAfterTheClearingReportsTheChangeAndAnotherTryStillWorks() async {
        let api = FakeAPI()
        nonisolated(unsafe) var refuses = true
        api.onClearPurchasePrice = { _ in .ok(.init(body: .json(answered))) }
        api.onUpdateCollectionEntry = { _ in
            if refuses { throw APIError(code: "reserved_quantity_exceeded", status: 409) }
            return .ok(.init(body: .json(answered)))
        }
        let sheet = editing(entry(quantity: 3, purchase: 800), api: api)
        sheet.priceText = ""
        sheet.quantity = 1

        let first = await sheet.submit()

        #expect(!first)
        #expect(sheet.writeError?.contains("réservées") == true)
        #expect(sheet.entriesChangedDespiteError)

        sheet.writeError = nil
        refuses = false
        let second = await sheet.submit()

        #expect(second)
        #expect(!sheet.entriesChangedDespiteError)
        #expect(api.calls == ["clear_purchase_price", "update_collection_entry", "update_collection_entry"])
    }

    @Test func afterAClearingTheEntryHasNoPriceLeftToCompareWith() async {
        let api = FakeAPI()
        nonisolated(unsafe) var refuses = true
        nonisolated(unsafe) var sent: Components.Schemas.UpdateCollectionEntryRequest?
        api.onClearPurchasePrice = { _ in .ok(.init(body: .json(answered))) }
        api.onUpdateCollectionEntry = { input in
            if refuses { throw APIError(code: "reserved_quantity_exceeded", status: 409) }
            if case let .json(body) = input.body { sent = body }
            return .ok(.init(body: .json(answered)))
        }
        let sheet = editing(entry(quantity: 3, purchase: 800), api: api)
        sheet.priceText = ""
        sheet.quantity = 1
        _ = await sheet.submit()

        sheet.quantity = 3
        #expect(!sheet.canSubmit)

        sheet.priceText = "8"
        #expect(sheet.canSubmit)
        refuses = false
        let accepted = await sheet.submit()

        #expect(accepted)
        #expect(sent == .init(foil: nil, purchase_price: 800, quantity: nil))
        #expect(api.calls == ["clear_purchase_price", "update_collection_entry", "update_collection_entry"])
    }

    @Test func aSecondSubmitDuringAWriteSendsNothing() async {
        let api = FakeAPI()
        let gate = WriteGate()
        api.onAddCollectionEntry = { _ in
            await gate.hold()
            return added
        }
        let sheet = adding(api: api)
        let first = Task { await sheet.submit() }
        await gate.waitForRequest()

        #expect(sheet.isWriting)
        #expect(await !sheet.submit())
        #expect(api.calls == ["add_collection_entry"])

        gate.release()
        #expect(await first.value)
    }

    @Test func movingAfterEmptyingThePriceClearsNothing() async {
        let api = FakeAPI()
        api.onMoveCollectionEntry = { _ in .ok(.init(body: .json(answered))) }
        let sheet = editing(entry(binder: "Réserve", purchase: 800), api: api)
        sheet.priceText = ""
        sheet.binderID = "b-Trade"

        let accepted = await sheet.submit()

        #expect(accepted)
        #expect(api.calls == ["move_collection_entry"])
    }

    @Test func anEmptyPriceStaysAcceptableWhenTheEntryHasNone() {
        let sheet = editing(entry())
        sheet.quantity = 2

        #expect(sheet.canSubmit)
    }

    @Test func aRefusedEditShowsTheTranslatedError() async {
        let api = FakeAPI()
        api.onUpdateCollectionEntry = { _ in throw APIError(code: "reserved_quantity_exceeded", status: 409) }
        let sheet = editing(entry(quantity: 3), api: api)
        sheet.quantity = 1

        let accepted = await sheet.submit()

        #expect(!accepted)
        #expect(sheet.writeError?.contains("réservées") == true)
    }

    @Test func savingAnEditKeepsTheBinderOfTheEntry() async {
        let api = FakeAPI()
        api.onUpdateCollectionEntry = { _ in .ok(.init(body: .json(answered))) }
        let sheet = editing(entry(binder: "Réserve"), api: api)
        sheet.quantity = 2

        _ = await sheet.submit()

        #expect(sheet.binderID == "b-Réserve")
        #expect(api.calls == ["update_collection_entry"])
    }

    @Test func choosingAnotherBinderSwitchesToAMoveOfAllTheCopies() {
        let sheet = editing(entry(foil: false, quantity: 4, binder: "Réserve", purchase: 800))
        sheet.quantity = 2
        sheet.foil = true
        sheet.priceText = "3"

        sheet.binderID = "b-Trade"

        #expect(sheet.action == .move)
        #expect(sheet.fieldsAreLocked)
        #expect(sheet.quantity == 4)
        #expect(!sheet.foil)
        #expect(sheet.priceText == "8,00")
        #expect(sheet.movedQuantity == 4)
        #expect(sheet.movedQuantityLabel == "À déplacer : 4 sur 4")
    }

    @Test func theLockedFieldsIgnoreChanges() {
        let sheet = editing(entry(quantity: 4, purchase: 800))
        sheet.binderID = "b-Trade"

        sheet.quantity = 2
        sheet.foil = true
        sheet.priceText = "1"

        #expect(sheet.quantity == 4)
        #expect(!sheet.foil)
        #expect(sheet.priceText == "8,00")
    }

    @Test func goingBackToTheOriginalBinderUnlocksTheFields() {
        let sheet = editing(entry(quantity: 4, binder: "Réserve"))
        sheet.binderID = "b-Trade"
        sheet.binderID = "b-Réserve"

        #expect(sheet.action == .edit)
        #expect(!sheet.fieldsAreLocked)
        sheet.quantity = 2
        #expect(sheet.quantity == 2)
    }

    @Test func theMovedQuantityStaysFromOneToTheCopiesOfTheEntry() {
        let sheet = editing(entry(quantity: 4))
        sheet.binderID = "b-Trade"

        sheet.movedQuantity = 0
        #expect(sheet.movedQuantity == 1)
        sheet.movedQuantity = 9
        #expect(sheet.movedQuantity == 4)
        sheet.movedQuantity = 2
        #expect(sheet.movedQuantityLabel == "À déplacer : 2 sur 4")
    }

    @Test func movingSomeCopiesSendsTheBinderAndTheQuantityInOneCall() async {
        let api = FakeAPI()
        nonisolated(unsafe) var sent: Components.Schemas.MoveCollectionEntryRequest?
        nonisolated(unsafe) var moved: String?
        api.onMoveCollectionEntry = { input in
            moved = input.path.id
            if case let .json(body) = input.body { sent = body }
            return .ok(.init(body: .json(answered)))
        }
        let sheet = editing(entry("e-3", quantity: 4), api: api)
        sheet.binderID = "b-Trade"
        sheet.movedQuantity = 2

        let accepted = await sheet.submit()

        #expect(accepted)
        #expect(moved == "e-3")
        #expect(sent == .init(binder_id: "b-Trade", quantity: 2))
        #expect(api.calls == ["move_collection_entry"])
    }

    @Test func movingAllTheCopiesOutOfAnyBinderSendsNoBinder() async {
        let api = FakeAPI()
        nonisolated(unsafe) var sent: Components.Schemas.MoveCollectionEntryRequest?
        api.onMoveCollectionEntry = { input in
            if case let .json(body) = input.body { sent = body }
            return .ok(.init(body: .json(answered)))
        }
        let sheet = editing(entry(quantity: 4, binder: "Réserve"), api: api)
        sheet.binderID = nil

        let accepted = await sheet.submit()

        #expect(accepted)
        #expect(sheet.action == .move)
        #expect(sent == .init(binder_id: nil, quantity: 4))
    }

    @Test func aMoveRefusedBecauseTheBinderIsGoneShowsTheTranslatedError() async {
        let api = FakeAPI()
        api.onMoveCollectionEntry = { _ in throw APIError(code: "binder_not_found", status: 404) }
        let sheet = editing(api: api)
        sheet.binderID = "b-1"

        let accepted = await sheet.submit()

        #expect(!accepted)
        #expect(sheet.writeError == "Ce binder n'existe plus dans ta collection.")
    }

    @Test func removingTheEntryAsksTheServerOnce() async {
        let api = FakeAPI()
        nonisolated(unsafe) var removed: String?
        api.onRemoveCollectionEntry = { input in
            removed = input.path.id
            return .noContent(.init())
        }
        let sheet = editing(entry("e-5"), api: api)

        let accepted = await sheet.remove()

        #expect(accepted)
        #expect(removed == "e-5")
        #expect(api.calls == ["remove_collection_entry"])
    }

    @Test func aRefusedRemovalShowsTheTranslatedError() async {
        let api = FakeAPI()
        api.onRemoveCollectionEntry = { _ in throw APIError(code: "collection_entry_not_found", status: 404) }
        let sheet = editing(api: api)

        let accepted = await sheet.remove()

        #expect(!accepted)
        #expect(sheet.writeError == "Cet exemplaire n'existe plus dans ta collection.")
    }

    @Test func theNoteOfAnEditFollowsTheBinderChosen() async {
        let api = FakeAPI()
        stubBinders(api, [binder("b-1", "Trade", isOpen: true)])
        let sheet = editing(entry(binder: "Réserve"), api: api)
        await sheet.loadBinders()

        sheet.binderID = "b-1"

        #expect(sheet.note == "Ouvert à l'échange : la carte peut être proposée, selon tes réglages.")
    }
}
