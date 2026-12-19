import APIClient
import Testing

@testable import ArcaneExchangeCore

private let card = CardBaseInfo(
    setCode: "TST",
    collectorNumber: "1",
    languageCode: "FR",
    foil: false,
    name: "Test",
    rarityCode: "C"
)

private func entry(_ id: String, language: String = "FR") -> CollectionEntryDetail {
    CollectionEntryDetail(
        added_at: "2026-01-05T10:00:00Z",
        binder: .init(id: "b-A", name: "A"),
        foil: false,
        id: id,
        language_code: language,
        purchase_price: nil,
        quantity: 2
    )
}

private func entries(_ list: [CollectionEntryDetail], reservedNormal: Int32 = 0, reservedFoil: Int32 = 0)
    -> Components.Schemas.CardEntriesResponse
{
    .init(entries: list, reserved_quantity: .init(foil: reservedFoil, normal: reservedNormal))
}

@MainActor
struct CollectionEntriesViewModelTests {
    @Test func loadsTheEntriesOfTheImpressionInEveryLanguageWithTheirReservedQuantity() async {
        let api = FakeAPI()
        nonisolated(unsafe) var asked: Operations.get_impression_collection_entries.Input.Path?
        api.onGetImpressionCollectionEntries = { input in
            asked = input.path
            return .ok(.init(body: .json(entries([entry("e-1"), entry("e-2", language: "JA")], reservedNormal: 1))))
        }
        let model = CollectionEntriesViewModel(card: card, api: api)

        await model.load()

        #expect(model.isLoaded)
        #expect(model.entries.map(\.id) == ["e-1", "e-2"])
        #expect(model.entries.map(\.language_code) == ["FR", "JA"])
        #expect(model.reserved(foil: false) == 1)
        #expect(model.reserved(foil: true) == 0)
        #expect(asked?.set_code == "TST")
        #expect(asked?.collector_number == "1")
    }

    @Test func aFailedReadLeavesNoEntryAndIsNotLoaded() async {
        let api = FakeAPI()
        api.onGetImpressionCollectionEntries = { _ in throw APIError(code: nil, status: nil, isNetworkFailure: true) }
        let model = CollectionEntriesViewModel(card: card, api: api)

        await model.load()

        #expect(!model.isLoaded)
        #expect(model.entries.isEmpty)
    }
}
