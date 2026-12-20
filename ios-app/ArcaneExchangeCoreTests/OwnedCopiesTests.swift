import Testing

@testable import ArcaneExchangeCore

struct OwnedEntryRowTests {
    private func detail(
        foil: Bool = false,
        quantity: Int32 = 2,
        price: Int32?,
        binder: String? = nil,
        language: String = "fr"
    ) -> CollectionEntryDetail {
        CollectionEntryDetail(
            added_at: "2026-01-05T10:00:00Z",
            binder: binder.map { .init(id: "b-\($0)", name: $0) },
            foil: foil,
            id: "e",
            language_code: language,
            purchase_price: price,
            quantity: quantity
        )
    }

    @Test func readsTheEntryAndItsAmountsForOneCopy() {
        let row = OwnedEntryRow(
            entry: detail(foil: true, quantity: 2, price: 2410, binder: "Trade"),
            trendCents: 2800
        )

        #expect(row.quantity == "×2")
        #expect(row.binder == "Trade")
        #expect(row.isFoil)
        #expect(row.language == "FR")
        #expect(row.paid == "payé \(Price.euros(cents: 2410))")
        #expect(row.trend == Price.euros(cents: 2800))
        #expect(row.spread?.text == "+\(Price.euros(cents: 390))")
        #expect(row.spread?.kind == .gain)
    }

    @Test func saysThereIsNoBinderWhenTheEntryHasNone() {
        #expect(OwnedEntryRow(entry: detail(price: nil), trendCents: nil).binder == "Sans binder")
    }

    @Test func signsALossWithAMinusAndKeepsANegligibleSwingNeutral() {
        let loss = OwnedEntryRow(entry: detail(price: 2000), trendCents: 1500)
        let par = OwnedEntryRow(entry: detail(price: 2000), trendCents: 2010)

        #expect(loss.spread?.text == "−\(Price.euros(cents: 500))")
        #expect(loss.spread?.kind == .loss)
        #expect(par.spread?.text == "+\(Price.euros(cents: 10))")
        #expect(par.spread?.kind == .par)
    }

    @Test func showsTheTrendAloneWithoutAPurchasePrice() {
        let row = OwnedEntryRow(entry: detail(price: nil), trendCents: 1240)

        #expect(row.paid == nil)
        #expect(row.trend == Price.euros(cents: 1240))
        #expect(row.spread == nil)
    }

    @Test func showsWhatWasPaidAloneWithoutATrend() {
        let row = OwnedEntryRow(entry: detail(price: 980), trendCents: nil)

        #expect(row.paid == "payé \(Price.euros(cents: 980))")
        #expect(row.trend == nil)
        #expect(row.spread == nil)
    }

    @Test func treatsATrendOfZeroAsUnknown() {
        let row = OwnedEntryRow(entry: detail(price: 980), trendCents: 0)

        #expect(row.trend == nil)
        #expect(row.spread == nil)
        #expect(row.paid == "payé \(Price.euros(cents: 980))")
    }

    @Test func readsEveryFigureForVoiceOver() {
        let row = OwnedEntryRow(
            entry: detail(foil: true, quantity: 2, price: 2000, binder: "Trade"),
            trendCents: 2500
        )

        #expect(row.accessibilityLabel
            == "2 exemplaires, Trade, Foil, langue FR, payé \(Price.euros(cents: 2000)), "
            + "tendance \(Price.euros(cents: 2500)), gain de \(Price.euros(cents: 500))")
    }
}
