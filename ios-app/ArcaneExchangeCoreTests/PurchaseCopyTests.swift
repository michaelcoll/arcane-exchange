import Testing

import UIKit

@testable import ArcaneExchangeCore

struct PurchaseCopyTests {
    @Test(arguments: SealedProductType.allCases)
    func everyTypeHasItsOwnExistingPictogram(type: SealedProductType) {
        let name = SealedProductPictogram.symbolName(for: type)

        #expect(UIImage(systemName: name) != nil)
        let others = SealedProductType.allCases.filter { $0 != type }
        #expect(others.allSatisfy { SealedProductPictogram.symbolName(for: $0) != name })
    }

    @Test(arguments: [
        (SealedProductType.BOOSTER, "Booster"),
        (.DISPLAY, "Display"),
        (.BUNDLE, "Bundle"),
        (.PRERELEASE_PACK, "Pack d'avant-première"),
        (.PRECONSTRUCTED_DECK, "Deck préconstruit")
    ])
    func labelsEachType(type: SealedProductType, label: String) {
        #expect(PurchaseCopy.label(for: type) == label)
    }

    @Test func anUnnamedProductIsCalledByItsTypeAndSet() {
        let product = purchase("1", type: .DISPLAY, set: ("ECL", "Lorwyn Eclipsed"))

        #expect(PurchaseCopy.title(of: product) == "Display · Lorwyn Eclipsed")
    }

    @Test(arguments: [
        (SealedProductType.BOOSTER, "Booster"),
        (.DISPLAY, "Display"),
        (.BUNDLE, "Bundle"),
        (.PRERELEASE_PACK, "Pack d'avant-première"),
        (.PRECONSTRUCTED_DECK, "Deck préconstruit")
    ])
    func aListRowIsCalledByTheTypeOfItsProduct(type: SealedProductType, label: String) {
        let product = purchase("1", type: type, set: ("ECL", "Lorwyn Eclipsed"))

        #expect(PurchaseCopy.listTitle(of: product) == label)
    }

    @Test func aListRowOfANamedDeckIsCalledByItsName() {
        let deck = purchase("1", type: .PRECONSTRUCTED_DECK, name: "Deck Bleu")

        #expect(PurchaseCopy.listTitle(of: deck) == "Deck Bleu")
    }

    @Test func aListRowKeepsTheTypeOfAnyOtherNamedProduct() {
        let booster = purchase("1", type: .BOOSTER, name: "Mon booster")

        #expect(PurchaseCopy.listTitle(of: booster) == "Booster")
    }

    @Test func titleOfIsLeftAloneByTheListLabel() {
        let booster = purchase("1", type: .BOOSTER, name: "Mon booster")

        #expect(PurchaseCopy.title(of: booster) == "Mon booster")
    }

    @Test func aChoiceShowsTheNameOfAProductThatHasOneOrItsTypeAndSetWithItsDate() {
        let unnamed = purchase("1", type: .DISPLAY, set: ("ECL", "Lorwyn Eclipsed"), on: "2026-11-13")
        let named = purchase("2", type: .PRECONSTRUCTED_DECK, name: "Deck Bleu", on: "2026-11-01")

        #expect(PurchaseCopy.choice(of: unnamed) == "Display · Lorwyn Eclipsed · 13 nov. 2026")
        #expect(PurchaseCopy.choice(of: named) == "Deck Bleu · 1 nov. 2026")
    }

    @Test func countsTheLinesLeftOutOfTheValue() {
        #expect(PurchaseCopy.withoutTrend(0) == nil)
        #expect(PurchaseCopy.withoutTrend(1) == "1 carte sans prix de tendance, exclue de la valeur")
        #expect(PurchaseCopy.withoutTrend(3) == "3 cartes sans prix de tendance, exclues de la valeur")
    }

    @Test func countsTheCopiesOfACard() {
        #expect(PurchaseCopy.copies(1) == "1 exemplaire")
        #expect(PurchaseCopy.copies(3) == "3 exemplaires")
    }

    @Test func countsTheReferencesOfAType() {
        #expect(PurchaseCopy.references(0) == "Aucune référence")
        #expect(PurchaseCopy.references(1) == "1 référence")
        #expect(PurchaseCopy.references(4) == "4 références")
    }

    @Test func aClosedProductSaysWhatWasPaidOrThatItWasOffered() {
        #expect(PurchaseCopy.closedSubtitle(of: purchase("p-1", cents: 1550)) == "Encore scellé · 15,50\u{a0}€")
        #expect(PurchaseCopy.closedSubtitle(of: purchase("p-2", cents: 0)) == "Encore scellé · offert")
    }

    @Test func theHeaderOfAnOfferedProductSaysSoWithItsDay() {
        #expect(PurchaseCopy.paid(purchase("p-1", cents: 0)) == "offert · 13 nov. 2026")
    }

    @Test func anOpenedProductSaysItsDayItsCardsAndThePricePaid() {
        let booster = purchase("p-1", cents: 590, on: "2026-10-27", cards: 14)
        let single = purchase("p-2", cents: 500, cards: 1)

        #expect(PurchaseCopy.openedSubtitle(of: booster) == "27 oct. • 14 cartes • payé 5,90\u{a0}€")
        #expect(PurchaseCopy.openedSubtitle(of: single) == "13 nov. • 1 carte • payé 5\u{a0}€")
    }

    @Test(arguments: [(Int64(640), "12,30\u{a0}€"), (-250, "3,40\u{a0}€"), (-590, "0\u{a0}€")])
    func theValueOfAnOpenedProductIsThePricePaidPlusItsProfitability(profitability: Int64, value: String) {
        let product = purchase("p-1", cents: 590, cards: 14, profitability: profitability)

        #expect(PurchaseCopy.openedValue(of: product) == value)
    }

    @Test func theValueOfAProductWithoutProfitabilityIsADash() {
        #expect(PurchaseCopy.openedValue(of: purchase("p-1", cards: 14)) == "—")
    }

    @Test(arguments: [
        (Int64(640), 108.5, "rentabilité +109 %, valeur 12,30\u{a0}€"),
        (-250, -42.4, "rentabilité −42 %, valeur 3,40\u{a0}€")
    ])
    func voiceOverSaysThePricePaidTheProfitabilityAndTheValue(cents: Int64, percent: Double, end: String) {
        let product = purchase("p-1", cents: 590, on: "2026-10-27", cards: 14, profitability: cents, percent: percent)

        #expect(
            PurchaseCopy.openedAccessibilityLabel(of: product)
                == "Booster, 27 oct., 14 cartes, payé 5,90\u{a0}€, \(end)"
        )
    }

    @Test func voiceOverSaysTheValueIsUnknownWithoutProfitability() {
        let product = purchase("p-1", cents: 590, on: "2026-10-27", cards: 14)

        #expect(
            PurchaseCopy.openedAccessibilityLabel(of: product)
                == "Booster, 27 oct., 14 cartes, payé 5,90\u{a0}€, valeur inconnue"
        )
    }

    @Test func anOfferedOpenedProductStopsAtItsCards() {
        let booster = purchase("p-1", cents: 0, on: "2026-10-27", cards: 14, profitability: 1230)

        #expect(PurchaseCopy.openedSubtitle(of: booster) == "27 oct. • 14 cartes")
        #expect(PurchaseCopy.openedValue(of: booster) == "12,30\u{a0}€")
    }

    @Test(arguments: [
        (Int64?(1230), "gain de 12,30\u{a0}€"),
        (nil, "valeur inconnue")
    ])
    func voiceOverSaysAProductWasOfferedWithItsGain(profitability: Int64?, end: String) {
        let product = purchase("p-1", cents: 0, on: "2026-10-27", cards: 14, profitability: profitability)

        #expect(PurchaseCopy.openedAccessibilityLabel(of: product) == "Booster, 27 oct., 14 cartes, offert, \(end)")
    }

    @Test(arguments: [
        (Int32(590), Int64?(640), Double?(108.5), OpenedPill?.some(.profitability(label: "+109 %", isLoss: false))),
        (590, -250, -42.4, .profitability(label: "−42 %", isLoss: true)),
        (0, 1230, nil, .offered),
        (590, nil, nil, nil),
        (0, nil, nil, .offered)
    ])
    func theRowOfAnOpenedProductPicksItsPill(cents: Int32, profitability: Int64?, percent: Double?, pill: OpenedPill?) {
        let product = purchase("p-1", cents: cents, cards: 14, profitability: profitability, percent: percent)

        #expect(PurchaseCopy.openedPill(of: product) == pill)
    }

    @Test func aSingleCardPurchaseIsCalledByItsCard() {
        let purchase = singleCardPurchase("1", card: "Gobelin")

        #expect(PurchaseCopy.title(of: purchase) == "Gobelin")
    }

    @Test(arguments: [
        ("49,99", 4999),
        ("49.99", 4999),
        ("50", 5000),
        (" 0,5 ", 50),
        ("1234", 123_400)
    ])
    func readsAnAmountInEurosAsCents(text: String, cents: Int) {
        #expect(EuroInput.cents(from: text) == cents)
    }

    @Test(arguments: ["", "0", "0,00", "-5", "abc", "4,999", "4,9x", "1 000"])
    func refusesWhatIsNotAPositiveAmount(text: String) {
        #expect(EuroInput.cents(from: text) == nil)
    }

    @Test func writesCentsBackAsTheFieldShowsThem() {
        #expect(EuroInput.text(cents: 4999) == "49,99")
        #expect(EuroInput.text(cents: 5000) == "50")
        #expect(EuroInput.text(cents: 120_000) == "1200")
    }

    @Test func canAlwaysWriteTwoDecimals() {
        #expect(EuroInput.text(cents: 880, fixedDecimals: true) == "8,80")
        #expect(EuroInput.text(cents: 5000, fixedDecimals: true) == "50,00")
        #expect(EuroInput.text(cents: 120_000, fixedDecimals: true) == "1200,00")
    }

    @Test func aDayRoundTripsThroughItsWireForm() {
        let date = PurchaseDate.date(from: "2026-11-13")

        #expect(date.map(PurchaseDate.string(from:)) == "2026-11-13")
        #expect(PurchaseDate.display("not a date") == "not a date")
    }
}
