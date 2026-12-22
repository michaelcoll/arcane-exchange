import Testing

@testable import ArcaneExchangeCore

struct PriceTests {
    @Test(arguments: [
        (2410, "24,10\u{a0}€"),
        (35, "0,35\u{a0}€"),
        (4567, "45,67\u{a0}€"),
        (1200, "12\u{a0}€"),
        (0, "0\u{a0}€"),
        (-2410, "-24,10\u{a0}€"),
        (-1200, "-12\u{a0}€")
    ])
    func dropsDecimalsOnlyWhenThereAreNone(cents: Int, text: String) {
        #expect(Price.euros(cents: cents) == text)
    }

    @Test(arguments: [(0.29, 29), (8.20, 820)])
    func roundsAnAmountInEurosToCents(euros: Double, cents: Int) {
        #expect(Price.cents(euros: euros) == cents)
    }

    @Test func showsADashWhenThePriceIsUnknown() {
        #expect(Price.eurosOrDash(cents: nil) == "—")
        #expect(Price.eurosOrDash(cents: 3150) == Price.euros(cents: 3150))
    }

}

struct PurchaseSpreadTests {
    @Test func needsBothAPurchasePriceAndATrendPrice() {
        #expect(PurchaseSpread(purchaseCents: nil, trendCents: 3100) == nil)
        #expect(PurchaseSpread(purchaseCents: 2700, trendCents: nil) == nil)
        // A free card would make the percentage meaningless.
        #expect(PurchaseSpread(purchaseCents: 0, trendCents: 3100) == nil)
    }

    @Test func treatsSwingsUnderThreePercentAsNoise() {
        #expect(PurchaseSpread(purchaseCents: 10000, trendCents: 10200)?.kind == .par)
        #expect(PurchaseSpread(purchaseCents: 10000, trendCents: 9800)?.kind == .par)
    }

    @Test func flagsRealGainsAndLosses() {
        let gain = PurchaseSpread(purchaseCents: 2700, trendCents: 3100)
        #expect(gain?.kind == .gain)
        #expect(gain?.percent == 15)
        #expect(gain?.label == "+15%")

        let loss = PurchaseSpread(purchaseCents: 3100, trendCents: 2700)
        #expect(loss?.kind == .loss)
        #expect(loss?.label == "−13%")
    }
}
