import APIClient
import Testing

@testable import ArcaneExchangeCore

private func line(
    _ name: String,
    foil: Bool = false,
    quantity: Int32 = 1,
    trend: Int32? = nil
) -> Components.Schemas.PurchaseContentLineResponse {
    .init(
        collector_number: "1",
        foil: foil,
        image_url: nil,
        language_code: "FR",
        name: name,
        quantity: quantity,
        set_code: "FDN",
        trend_cents: trend
    )
}

private func detail(
    _ lines: [Components.Schemas.PurchaseContentLineResponse] = [],
    value: Int64 = 0,
    profitability: Int64? = -499,
    percent: Double? = -100,
    basis: Components.Schemas.ProfitabilityBasisResponse? = .content,
    sealedValue: Int32? = nil,
    withoutTrend: Int32 = 0,
    of detailed: Purchase = purchase("p-1")
) -> Operations.get_purchase.Output {
    .ok(.init(body: .json(.init(
        content: lines,
        content_value_cents: value,
        lines_without_trend: withoutTrend,
        profitability_basis: basis,
        profitability_cents: profitability,
        profitability_percent: percent,
        purchase: detailed,
        sealed_value_cents: sealedValue
    ))))
}

@MainActor
struct PurchaseDetailViewModelTests {
    @Test func showsThePurchaseItWasOpenedOnUntilTheContentIsLoaded() {
        let model = PurchaseDetailViewModel(purchase: purchase("p-1"), api: FakeAPI())

        #expect(model.purchase.id == "p-1")
        #expect(model.detail == nil)
        #expect(!model.hasLoaded)
    }

    @Test func loadsTheContentTheValueAndTheProfitabilityOfThePurchase() async {
        let api = FakeAPI()
        nonisolated(unsafe) var asked: String?
        api.onGetPurchase = { input in
            asked = input.path.id
            return detail(
                [line("Lightning Bolt", quantity: 2, trend: 150), line("Sol Ring", foil: true)],
                value: 300,
                profitability: -199,
                percent: -39.9,
                withoutTrend: 1
            )
        }
        let model = PurchaseDetailViewModel(purchase: purchase("p-1"), api: api)

        await model.load()

        #expect(asked == "p-1")
        #expect(model.hasLoaded)
        #expect(model.detail?.content.map(\.name) == ["Lightning Bolt", "Sol Ring"])
        #expect(model.valueLabel == "3\u{00A0}€")
        #expect(model.profitabilityLabel == "−1,99\u{00A0}€ (−40 %)")
        #expect(model.withoutTrendLabel == "1 carte sans prix de tendance, exclue de la valeur")
    }

    @Test func aClosedProductShowsItsSealedValueAndReadsItsProfitabilityOnIt() async {
        let api = FakeAPI()
        api.onGetPurchase = { _ in
            detail(profitability: 1_000, percent: 25, basis: .sealed, sealedValue: 5_000)
        }
        let model = PurchaseDetailViewModel(purchase: purchase("p-1"), api: api)

        await model.load()

        #expect(model.sealedValueLabel == "50\u{00A0}€")
        #expect(model.profitabilityLabel == "+10\u{00A0}€ (+25 %)")
        #expect(model.profitabilityBasisLabel == "Calculée sur la valeur du scellé")
        #expect(model.valueLabel == nil)
    }

    @Test func anOpenedProductReadsItsProfitabilityOnItsContent() async {
        let api = FakeAPI()
        api.onGetPurchase = { _ in
            detail([line("Sol Ring", trend: 150)], value: 150, sealedValue: 5_000)
        }
        let model = PurchaseDetailViewModel(purchase: purchase("p-1"), api: api)

        await model.load()

        #expect(model.valueLabel == "1,5\u{00A0}€")
        #expect(model.profitabilityBasisLabel == "Calculée sur la valeur du contenu")
        #expect(model.sealedValueLabel == "50\u{00A0}€")
    }

    @Test func aClosedProductWithoutSealedValueShowsNoProfitability() async {
        let api = FakeAPI()
        api.onGetPurchase = { _ in detail(profitability: nil, percent: nil, basis: nil) }
        let model = PurchaseDetailViewModel(purchase: purchase("p-1"), api: api)

        await model.load()

        #expect(model.sealedValueLabel == nil)
        #expect(model.profitabilityLabel == nil)
        #expect(model.profitabilityBasisLabel == nil)
    }

    @Test func aContentWhoseEveryCardHasATrendSaysNothingAboutMissingOnes() async {
        let api = FakeAPI()
        api.onGetPurchase = { _ in detail([line("Lightning Bolt", trend: 150)], value: 150) }
        let model = PurchaseDetailViewModel(purchase: purchase("p-1"), api: api)

        await model.load()

        #expect(model.withoutTrendLabel == nil)
    }

    @Test func aFailedLoadShowsTheTranslatedMessageAndNoContent() async {
        let api = FakeAPI()
        api.onGetPurchase = { _ in throw APIError(code: "purchase_not_found", status: 404) }
        let model = PurchaseDetailViewModel(purchase: purchase("p-1"), api: api)

        await model.load()

        #expect(model.loadError == "Cet achat n'existe plus.")
        #expect(model.detail == nil)
        #expect(!model.hasLoaded)
    }

    @Test func aReloadAfterAFailureClearsTheMessage() async {
        let api = FakeAPI()
        api.onGetPurchase = { _ in throw APIError(code: "purchase_not_found", status: 404) }
        let model = PurchaseDetailViewModel(purchase: purchase("p-1"), api: api)
        await model.load()
        api.onGetPurchase = { _ in detail() }

        await model.load()

        #expect(model.loadError == nil)
        #expect(model.hasLoaded)
    }

    @Test func aCancelledReloadAfterAFailureKeepsTheError() async {
        let api = FakeAPI()
        api.onGetPurchase = { _ in throw APIError(code: "purchase_not_found", status: 404) }
        let model = PurchaseDetailViewModel(purchase: purchase("p-1"), api: api)
        await model.load()
        api.onGetPurchase = { _ in throw CancellationError() }

        await model.load()

        #expect(model.loadError == "Cet achat n'existe plus.")
    }

    @Test func aCancelledReloadKeepsTheContentAndShowsNoError() async {
        let api = FakeAPI()
        api.onGetPurchase = { _ in detail() }
        let model = PurchaseDetailViewModel(purchase: purchase("p-1"), api: api)
        await model.load()
        api.onGetPurchase = { _ in throw CancellationError() }

        await model.load()

        #expect(model.loadError == nil)
        #expect(model.hasLoaded)
    }

    // MARK: After an edit

    private func linkedPurchase(_ id: String, reference: String?, cents: Int32 = 499) -> Purchase {
        var linked = purchase(id, cents: cents)
        linked.product_reference_id = reference
        return linked
    }

    @Test func reloadingAfterAnEditShowsTheEditedPurchase() async {
        let api = FakeAPI()
        api.onGetPurchase = { _ in detail() }
        let model = PurchaseDetailViewModel(purchase: purchase("p-1"), api: api)
        await model.load()
        #expect(model.purchase.product_reference_id == nil)

        api.onGetPurchase = { _ in
            .ok(.init(body: .json(.init(
                content: [],
                content_value_cents: 0,
                lines_without_trend: 0,
                profitability_basis: nil,
                profitability_cents: nil,
                profitability_percent: nil,
                purchase: linkedPurchase("p-1", reference: "r-play", cents: 650),
                sealed_value_cents: nil
            ))))
        }
        await model.load()

        #expect(model.purchase.product_reference_id == "r-play")
        #expect(model.purchase.amount_cents == 650)
    }

    @Test func offersToScanTheCardsOfTheProductOnceLoaded() async {
        let api = FakeAPI()
        api.onGetPurchase = { _ in detail() }
        let model = PurchaseDetailViewModel(purchase: purchase("p-1"), api: api)
        #expect(model.scanActionLabel == nil)

        await model.load()
        #expect(model.scanActionLabel == "Ouvrir et scanner")

        api.onGetPurchase = { _ in detail([line("Sol Ring")]) }
        await model.load()
        #expect(model.scanActionLabel == "Scanner d'autres cartes")
    }

    @Test func aSingleCardPurchaseOffersNoScan() async {
        let api = FakeAPI()
        api.onGetPurchase = { _ in detail(of: singleCardPurchase("p-2")) }
        let model = PurchaseDetailViewModel(purchase: singleCardPurchase("p-2"), api: api)

        await model.load()

        #expect(model.scanActionLabel == nil)
    }

    // MARK: Sections of the content

    private func loadedModel(
        _ lines: [Components.Schemas.PurchaseContentLineResponse],
        value: Int64 = 0,
        cents: Int32 = 499
    ) async -> PurchaseDetailViewModel {
        let api = FakeAPI()
        api.onGetPurchase = { _ in detail(lines, value: value, of: purchase("p-1", cents: cents)) }
        let model = PurchaseDetailViewModel(purchase: purchase("p-1", cents: cents), api: api)
        await model.load()
        return model
    }

    @Test func aCardAtOneEuroOrMoreIsToProtectAndOneUnderItIsInTheRest() async {
        let model = await loadedModel([
            line("Exactly", trend: 100), line("Under", trend: 99), line("Over", trend: 250)
        ])

        #expect(model.protectedLines.map(\.name) == ["Over", "Exactly"])
        #expect(model.restLines.map(\.name) == ["Under"])
    }

    @Test func aCardWithoutTrendIsInTheRestAfterThePricedOnes() async {
        let model = await loadedModel([line("Unknown"), line("Cheap", trend: 20)])

        #expect(model.protectedLines.isEmpty)
        #expect(model.restLines.map(\.name) == ["Cheap", "Unknown"])
    }

    @Test func eachSectionIsSortedByTrendTimesQuantityDescending() async {
        let model = await loadedModel([
            line("Single", trend: 300),
            line("Pair", quantity: 2, trend: 200),
            line("Small", trend: 10),
            line("Many", quantity: 5, trend: 20)
        ])

        #expect(model.protectedLines.map(\.name) == ["Pair", "Single"])
        #expect(model.restLines.map(\.name) == ["Many", "Small"])
    }

    @Test func eachSectionCountsItsCardsAndTheirValue() async {
        let model = await loadedModel([
            line("A", quantity: 2, trend: 300),
            line("B", trend: 150),
            line("C", quantity: 3, trend: 20),
            line("D")
        ])

        #expect(model.protectedQuantity == 3)
        #expect(model.protectedValueLabel == "7,5\u{00A0}€")
        #expect(model.restQuantity == 4)
        #expect(model.restValueLabel == "0,6\u{00A0}€")
    }

    @Test func theRestShowsTwentyLinesAndTheMoreButtonCountsTheCardsLeft() async {
        let others = (2 ... 25).map { (index: Int32) in line("C\(index)", trend: 10 + index) }
        let lines = [line("C1", quantity: 3, trend: 1)] + others
        let model = await loadedModel(lines)

        #expect(model.visibleRestLines.count == 20)
        #expect(model.remainingRestQuantity == 7)
        #expect(model.showMoreLabel == "Afficher plus · 7 cartes restantes")

        model.showMoreRestLines()

        #expect(model.visibleRestLines.count == 25)
        #expect(model.remainingRestQuantity == 0)
        #expect(model.showMoreLabel == nil)
    }

    @Test func theMoreButtonSaysCarteInTheSingular() async {
        let lines = (1 ... 21).map { line("C\($0)", trend: Int32(10 + $0)) }
        let model = await loadedModel(lines)

        #expect(model.showMoreLabel == "Afficher plus · 1 carte restante")
    }

    @Test func theRecoveredShareIsTheContentValueOverThePricePaid() async {
        let model = await loadedModel([line("Sol Ring", trend: 300)], value: 300, cents: 400)

        #expect(model.recoveredRatio == 0.75)
        #expect(model.recoveredPercentLabel == "75 %")
        #expect(model.recoveredGainLabel == "−1\u{00A0}€")
    }

    @Test func aGainReadsWithAPlusSign() async {
        let model = await loadedModel([line("Sol Ring", trend: 900)], value: 900, cents: 400)

        #expect(model.recoveredRatio == 2.25)
        #expect(model.recoveredGainLabel == "+5\u{00A0}€")
    }

    @Test func aClosedProductHasNoRecoveredShare() async {
        let model = await loadedModel([], value: 0)

        #expect(!model.isOpened)
        #expect(model.recoveredRatio == nil)
        #expect(model.recoveredGainLabel == nil)
    }

    @Test func theHeaderSaysWhatWasPaidAndWhen() {
        let model = PurchaseDetailViewModel(purchase: purchase("p-1", cents: 1550), api: FakeAPI())

        #expect(model.paidLabel == "acheté 15,5\u{00A0}€ · 13 nov. 2026")
    }

    @Test func thePriceHeatStartsAtOneEuroAndTopsOutAtFifty() {
        #expect(PriceHeat.heat(cents: 99) == 0)
        #expect(PriceHeat.heat(cents: 100) == 0)
        #expect(PriceHeat.heat(cents: 5_000) == 1)
        #expect(PriceHeat.heat(cents: 80_000) == 1)
        #expect(PriceHeat.heat(cents: 700) > 0.4 && PriceHeat.heat(cents: 700) < 0.6)
    }

    @Test func thePriceWeightGrowsWithItsHeatAndIsMediumWhenDull() {
        #expect(PriceHeat.weight(cents: nil) == .medium)
        #expect(PriceHeat.weight(cents: 99) == .medium)
        #expect(PriceHeat.weight(cents: 100) == .semibold)
        #expect(PriceHeat.weight(cents: 700) == .bold)
        #expect(PriceHeat.weight(cents: 5_000) == .heavy)
    }
}
