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
    withoutTrend: Int32 = 0
) -> Operations.get_purchase.Output {
    .ok(.init(body: .json(.init(
        content: lines,
        content_value_cents: value,
        lines_without_trend: withoutTrend,
        profitability_basis: basis,
        profitability_cents: profitability,
        profitability_percent: percent,
        purchase: purchase("p-1"),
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

    // MARK: Linking to a product reference

    private func linkedPurchase(_ id: String, reference: String?) -> Purchase {
        var linked = purchase(id)
        linked.product_reference_id = reference
        return linked
    }

    private func apiWithReferences() -> FakeAPI {
        let api = FakeAPI()
        api.onListProductReferences = { _ in
            .ok(.init(body: .json([
                .init(id: "r-collector", name: "Collector Booster", product_type: .BOOSTER),
                .init(id: "r-play", name: "Play Booster", product_type: .BOOSTER),
                .init(id: "r-bundle", name: "Bundle", product_type: .BUNDLE),
            ])))
        }
        api.onGetPurchase = { _ in detail() }
        return api
    }

    @Test func offersToLinkAPurchaseWithoutReferenceAndToChangeALinkedOne() {
        let unlinked = PurchaseDetailViewModel(purchase: purchase("p-1"), api: FakeAPI())
        let linked = PurchaseDetailViewModel(purchase: linkedPurchase("p-1", reference: "r-play"), api: FakeAPI())
        let singleCard = PurchaseDetailViewModel(purchase: singleCardPurchase("p-2"), api: FakeAPI())

        #expect(unlinked.linkActionLabel == "Relier à un produit")
        #expect(linked.linkActionLabel == "Changer de produit")
        #expect(singleCard.linkActionLabel == nil)
    }

    @Test func listsTheReferencesOfThePurchaseSetByType() async {
        let api = apiWithReferences()
        nonisolated(unsafe) var askedSet: String?
        let base = api.onListProductReferences
        api.onListProductReferences = { input in
            askedSet = input.path.set_code
            return try await base(input)
        }
        let model = PurchaseDetailViewModel(purchase: purchase("p-1"), api: api)

        model.startLinking()

        await model.choice.loadReferences()

        #expect(askedSet == "FDN")
        #expect(model.choice.referenceGroups.map(\.type) == [.BOOSTER, .BUNDLE])
        #expect(model.choice.referenceGroups.first?.references.map(\.name) == ["Collector Booster", "Play Booster"])
    }

    @Test func theSetOfThePickerCanChangeBeforeThePurchaseIsLinked() async {
        let api = apiWithReferences()
        nonisolated(unsafe) var askedSets: [String] = []
        let base = api.onListProductReferences
        api.onListProductReferences = { input in
            askedSets.append(input.path.set_code)
            return try await base(input)
        }
        let model = PurchaseDetailViewModel(purchase: purchase("p-1"), api: api)
        model.startLinking()
        await model.choice.loadReferences()
        model.choice.selectedReference = model.choice.references.first

        model.choice.setCode = "ECL"
        await model.choice.loadReferences()

        #expect(askedSets == ["FDN", "ECL"])
        #expect(model.choice.selectedReference == nil)
    }

    @Test func aFailedReferencesLoadShowsTheTranslatedMessage() async {
        let api = FakeAPI()
        api.onListProductReferences = { _ in throw APIError(code: "internal", status: 500) }
        let model = PurchaseDetailViewModel(purchase: purchase("p-1"), api: api)
        model.startLinking()

        await model.choice.loadReferences()

        #expect(model.pickerError == "Erreur technique, réessaie plus tard.")
    }

    @Test func aCancelledReferencesLoadShowsNoMessage() async {
        let api = FakeAPI()
        api.onListProductReferences = { _ in throw CancellationError() }
        let model = PurchaseDetailViewModel(purchase: purchase("p-1"), api: api)
        model.startLinking()

        await model.choice.loadReferences()

        #expect(model.pickerError == nil)
        #expect(!model.choice.referencesLoaded)
    }

    @Test func linksThePurchaseToTheChosenReferenceAndReloadsItsContent() async {
        let api = apiWithReferences()
        nonisolated(unsafe) var sentID: String?
        nonisolated(unsafe) var sent: Components.Schemas.UpdatePurchaseRequest?
        api.onUpdatePurchase = { input in
            sentID = input.path.id
            if case let .json(body) = input.body { sent = body }
            return .ok(.init(body: .json(linkedPurchase("p-1", reference: "r-play"))))
        }
        let model = PurchaseDetailViewModel(purchase: purchase("p-1"), api: api)
        model.startLinking()
        await model.choice.loadReferences()
        model.choice.selectedReference = model.choice.references.first { $0.id == "r-play" }

        let linked = await model.linkSelectedReference()

        #expect(linked)
        #expect(sentID == "p-1")
        #expect(sent?.product_reference_id == "r-play")
        #expect(sent?.amount_cents == nil)
        #expect(sent?.name == nil)
        #expect(model.purchase.product_reference_id == "r-play")
        #expect(model.linkActionLabel == "Changer de produit")
        #expect(model.hasLoaded)
        #expect(model.linkError == nil)
    }

    @Test func changesTheReferenceOfALinkedPurchase() async {
        let api = apiWithReferences()
        nonisolated(unsafe) var sent: Components.Schemas.UpdatePurchaseRequest?
        api.onUpdatePurchase = { input in
            if case let .json(body) = input.body { sent = body }
            return .ok(.init(body: .json(linkedPurchase("p-1", reference: "r-collector"))))
        }
        let model = PurchaseDetailViewModel(purchase: linkedPurchase("p-1", reference: "r-play"), api: api)
        model.startLinking()
        await model.choice.loadReferences()
        model.choice.selectedReference = model.choice.references.first { $0.id == "r-collector" }

        #expect(await model.linkSelectedReference())

        #expect(sent?.product_reference_id == "r-collector")
        #expect(model.purchase.product_reference_id == "r-collector")
    }

    @Test func linkingNeedsAChosenReference() async {
        let model = PurchaseDetailViewModel(purchase: purchase("p-1"), api: apiWithReferences())

        #expect(!(await model.linkSelectedReference()))
    }

    @Test func aRefusedLinkShowsTheTranslatedMessageAndKeepsThePurchase() async {
        let api = apiWithReferences()
        api.onUpdatePurchase = { _ in throw APIError(code: "product_reference_not_found", status: 404) }
        let model = PurchaseDetailViewModel(purchase: purchase("p-1"), api: api)
        model.startLinking()
        await model.choice.loadReferences()
        model.choice.selectedReference = model.choice.references.first

        let linked = await model.linkSelectedReference()

        #expect(!linked)
        #expect(model.linkError != nil)
        #expect(model.purchase.product_reference_id == nil)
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
        api.onGetPurchase = { _ in detail() }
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
        api.onGetPurchase = { _ in detail(lines, value: value) }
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
