import Testing

@testable import ArcaneExchangeCore

struct OwnedCopiesFiguresTests {
    @Test func showsNeitherAPurchasePriceNorASpreadWhenTheCopiesHaveNone() {
        let figures = OwnedCopiesFigures(entries: [detail("a", quantity: 2, price: nil)], foil: false, trendCents: 1240)
        #expect(figures?.purchaseCents == nil)
        #expect(figures?.spread == nil)
    }

    private func detail(_ id: String, foil: Bool = false, quantity: Int32, price: Int32?) -> CollectionEntryDetail {
        CollectionEntryDetail(
            added_at: "2026-01-05T10:00:00Z",
            foil: foil,
            id: id,
            language_code: "FR",
            purchase_price: price,
            quantity: quantity
        )
    }

    @Test func derivesTheQuantityAndTheAveragePriceFromTheEntriesOfTheFinish() {
        let entries = [
            detail("a", quantity: 2, price: 1000),
            detail("b", quantity: 1, price: 400),
            detail("c", quantity: 3, price: nil),
            detail("d", foil: true, quantity: 5, price: 9999),
        ]

        let figures = OwnedCopiesFigures(entries: entries, foil: false, trendCents: 1240)

        #expect(figures?.quantity == 6)
        // (2 × 1000 + 1 × 400) / 3: the copies without a price stay out of the average.
        #expect(figures?.purchaseCents == 800)
        #expect(figures?.spread?.kind == .gain)
    }

    @Test func hasNoFiguresWhenNoEntryIsOfTheFinish() {
        let entries = [detail("d", foil: true, quantity: 5, price: 9999)]

        #expect(OwnedCopiesFigures(entries: entries, foil: false, trendCents: 1240) == nil)
        #expect(OwnedCopiesFigures(entries: [], foil: false, trendCents: 1240) == nil)
    }
}

struct OwnedEntryLabelTests {
    private func detail(price: Int32?) -> CollectionEntryDetail {
        CollectionEntryDetail(
            added_at: "2026-01-05T10:00:00Z",
            foil: false,
            id: "a",
            language_code: "FR",
            purchase_price: price,
            quantity: 2
        )
    }

    @Test func labelsAnEntryByItsBinderLanguageAndFinish() {
        let inBinder = CollectionEntryDetail(
            added_at: "2026-01-05T10:00:00Z",
            binder: .init(id: "b-Trade", name: "Trade"),
            foil: false,
            id: "e",
            language_code: "FR",
            purchase_price: nil,
            quantity: 2
        )
        let foilOutOfBinder = CollectionEntryDetail(
            added_at: "2026-01-05T10:00:00Z",
            foil: true,
            id: "e",
            language_code: "JA",
            purchase_price: nil,
            quantity: 2
        )

        #expect(OwnedEntryLabel.text(for: inBinder) == "Trade · FR")
        #expect(OwnedEntryLabel.text(for: foilOutOfBinder) == "Sans binder · JA · Foil")
    }

    @Test func showsThePurchasePriceOfTheEntry() {
        #expect(OwnedEntryLabel.price(for: detail(price: 980)) == Price.euros(cents: 980))
    }

    @Test func showsNothingWhenTheEntryHasNoPurchasePrice() {
        #expect(OwnedEntryLabel.price(for: detail(price: nil)) == nil)
    }
}
