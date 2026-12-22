import APIClient
import Foundation
import Testing

@testable import ArcaneExchangeCore

private func sets(_ pairs: (String, String)...) -> Operations.list_sets.Output {
    .ok(.init(body: .json(pairs.map { .init(code: $0.0, name: $0.1) })))
}

private func references(_ items: (String, String, SealedProductType)...) -> Operations.list_product_references.Output {
    .ok(.init(body: .json(items.map { .init(id: $0.0, name: $0.1, product_type: $0.2) })))
}

/// A fake whose set has no product reference, so a new purchase is typed in.
private func apiWithoutReferences() -> FakeAPI {
    let api = FakeAPI()
    api.onListProductReferences = { _ in references() }
    return api
}

@MainActor
struct PurchaseFormViewModelTests {
    @Test func loadsTheSetsToPickFrom() async {
        let api = FakeAPI()
        api.onListSets = { _ in sets(("FDN", "Foundations"), ("ECL", "Lorwyn Eclipsed")) }
        let model = PurchaseFormViewModel(api: api)

        await model.loadSets()

        #expect(model.sets.map(\.code) == ["FDN", "ECL"])
        #expect(model.loadError == nil)
    }

    @Test func showsTheTranslatedMessageOfAFailedSetsLoad() async {
        let api = FakeAPI()
        api.onListSets = { _ in throw APIError(code: "internal", status: 500) }
        let model = PurchaseFormViewModel(api: api)

        await model.loadSets()

        #expect(model.loadError == "Erreur technique, réessaie plus tard.")
    }

    @Test func startsOnToday() {
        let model = PurchaseFormViewModel(api: FakeAPI())

        #expect(PurchaseDate.string(from: model.date) == PurchaseDate.string(from: Date()))
    }

    @Test func cannotBeSubmittedWithoutASetAndAProduct() async {
        let model = PurchaseFormViewModel(api: apiWithoutReferences())
        #expect(!model.canSubmit)

        model.setCode = "FDN"
        await model.loadReferences()
        #expect(!model.canSubmit)

        model.priceText = "4,99"
        #expect(!model.canSubmit)

        model.chooseType(.BOOSTER)
        #expect(model.canSubmit)
    }

    @Test func createsASealedProductWithItsAmountInCents() async {
        let api = apiWithoutReferences()
        nonisolated(unsafe) var sent: Components.Schemas.CreateSealedProductRequest?
        api.onCreatePurchase = { input in
            if case let .json(body) = input.body { sent = body }
            return .created(.init(body: .json(purchase("1"))))
        }
        let model = PurchaseFormViewModel(api: api)
        model.setCode = "FDN"
        await model.loadReferences()
        model.chooseType(.PRECONSTRUCTED_DECK)
        model.name = "Deck Bleu"
        model.priceText = "49,99"
        model.date = PurchaseDate.date(from: "2026-11-10")!

        let saved = await model.submit()

        #expect(saved)
        #expect(sent?.product_type == .PRECONSTRUCTED_DECK)
        #expect(sent?.set_code == "FDN")
        #expect(sent?.name == "Deck Bleu")
        #expect(sent?.amount_cents == 4999)
        #expect(sent?.purchased_on == "2026-11-10")
    }

    @Test func leavesTheNameOutWhenItIsEmpty() async {
        let api = apiWithoutReferences()
        nonisolated(unsafe) var sent: Components.Schemas.CreateSealedProductRequest?
        api.onCreatePurchase = { input in
            if case let .json(body) = input.body { sent = body }
            return .created(.init(body: .json(purchase("1"))))
        }
        let model = PurchaseFormViewModel(api: api)
        model.setCode = "FDN"
        await model.loadReferences()
        model.chooseType(.BOOSTER)
        model.priceText = "5"

        _ = await model.submit()

        #expect(sent?.name == nil)
        #expect(sent?.amount_cents == 500)
    }

    @Test func translatesARefusedCreation() async {
        let api = apiWithoutReferences()
        api.onCreatePurchase = { _ in throw APIError(code: "set_not_found", status: 404) }
        let model = PurchaseFormViewModel(api: api)
        model.setCode = "ZZZ"
        await model.loadReferences()
        model.chooseType(.BOOSTER)
        model.priceText = "5"

        let saved = await model.submit()

        #expect(!saved)
        #expect(model.writeError == "Ce set est introuvable.")
        #expect(!model.isSaving)
    }

    @Test func doesNotCallTheAPIWithoutAValidForm() async {
        let api = FakeAPI()
        let model = PurchaseFormViewModel(api: api)

        let saved = await model.submit()

        #expect(!saved)
        #expect(api.calls.isEmpty)
    }

    @Test func loadsTheReferencesOfTheChosenSetGroupedByTypeInTheOrderOfTheTypes() async {
        let api = FakeAPI()
        nonisolated(unsafe) var requestedSet: String?
        api.onListProductReferences = { input in
            requestedSet = input.path.set_code
            return references(
                ("d1", "Play Display", .DISPLAY),
                ("b1", "Play Booster", .BOOSTER),
                ("b2", "Collector Booster", .BOOSTER)
            )
        }
        let model = PurchaseFormViewModel(api: api)
        model.setCode = "FDN"

        await model.loadReferences()

        #expect(requestedSet == "FDN")
        #expect(model.references.map(\.name) == ["Play Display", "Play Booster", "Collector Booster"])
        #expect(!model.isManualEntry)
    }

    @Test func aSetWithReferencesRequiresOneOfThemOrTheWayOut() async {
        let api = FakeAPI()
        api.onListProductReferences = { _ in references(("b1", "Play Booster", .BOOSTER)) }
        let model = PurchaseFormViewModel(api: api)
        model.setCode = "FDN"
        model.priceText = "5"
        await model.loadReferences()
        #expect(!model.canSubmit)

        model.selectedReference = model.references.first
        #expect(model.canSubmit)

        model.chooseType(.BOOSTER)
        model.enterManually()
        #expect(model.isManualEntry)
        #expect(model.canSubmit)
    }

    @Test func aSetWithoutReferenceIsTypedIn() async {
        let model = PurchaseFormViewModel(api: apiWithoutReferences())
        model.setCode = "FDN"
        model.priceText = "5"

        await model.loadReferences()

        #expect(model.isManualEntry)
        #expect(!model.canSubmit)
        model.chooseType(.BOOSTER)
        #expect(model.canSubmit)
    }

    @Test func aFailedReferencesLoadFallsBackToTheTypedInEntry() async {
        let api = FakeAPI()
        api.onListProductReferences = { _ in throw APIError(code: "internal", status: 500) }
        let model = PurchaseFormViewModel(api: api)
        model.setCode = "FDN"

        await model.loadReferences()

        #expect(model.isManualEntry)
    }

    @Test func changingTheSetForgetsTheChosenReference() async {
        let api = FakeAPI()
        api.onListProductReferences = { _ in references(("b1", "Play Booster", .BOOSTER)) }
        let model = PurchaseFormViewModel(api: api)
        model.setCode = "FDN"
        await model.loadReferences()
        model.selectedReference = model.references.first
        model.enterManually()

        model.setCode = "DSK"
        await model.loadReferences()

        #expect(model.selectedReference == nil)
        #expect(!model.isManualEntry)
    }

    @Test func goingBackToTheListForgetsTheTypedInEntry() async {
        let api = FakeAPI()
        api.onListProductReferences = { _ in references(("b1", "Play Booster", .BOOSTER)) }
        let model = PurchaseFormViewModel(api: api)
        model.setCode = "FDN"
        await model.loadReferences()
        model.chooseType(.BOOSTER)
        model.enterManually()

        model.changeProduct()

        #expect(!model.isManualEntry)
        #expect(!model.canSubmit)
        #expect(model.step == .product)
    }

    @Test func createsALinkedPurchaseFromTheReferenceOnly() async {
        let api = FakeAPI()
        api.onListProductReferences = { _ in references(("b1", "Play Booster", .BOOSTER)) }
        nonisolated(unsafe) var sent: Components.Schemas.CreateSealedProductRequest?
        api.onCreatePurchase = { input in
            if case let .json(body) = input.body { sent = body }
            return .created(.init(body: .json(purchase("1"))))
        }
        let model = PurchaseFormViewModel(api: api)
        model.setCode = "FDN"
        model.priceText = "120"
        model.name = "ignored"
        model.date = PurchaseDate.date(from: "2026-11-10")!
        await model.loadReferences()
        model.selectedReference = model.references.first

        let saved = await model.submit()

        #expect(saved)
        #expect(sent?.product_reference_id == "b1")
        #expect(sent?.product_type == nil)
        #expect(sent?.set_code == nil)
        #expect(sent?.name == nil)
        #expect(sent?.amount_cents == 12000)
        #expect(sent?.purchased_on == "2026-11-10")
    }

    @Test func theWayOutSendsTheTypedInEntryWithoutReference() async {
        let api = FakeAPI()
        api.onListProductReferences = { _ in references(("b1", "Play Booster", .BOOSTER)) }
        nonisolated(unsafe) var sent: Components.Schemas.CreateSealedProductRequest?
        api.onCreatePurchase = { input in
            if case let .json(body) = input.body { sent = body }
            return .created(.init(body: .json(purchase("1"))))
        }
        let model = PurchaseFormViewModel(api: api)
        model.setCode = "FDN"
        model.priceText = "5"
        model.name = "Mon bundle"
        await model.loadReferences()
        model.chooseType(.BUNDLE)
        model.enterManually()

        _ = await model.submit()

        #expect(sent?.product_reference_id == nil)
        #expect(sent?.product_type == .BUNDLE)
        #expect(sent?.set_code == "FDN")
        #expect(sent?.name == "Mon bundle")
    }

    @Test func translatesARefusedReference() async {
        let api = FakeAPI()
        api.onListProductReferences = { _ in references(("b1", "Play Booster", .BOOSTER)) }
        api.onCreatePurchase = { _ in throw APIError(code: "product_reference_not_found", status: 404) }
        let model = PurchaseFormViewModel(api: api)
        model.setCode = "FDN"
        model.priceText = "5"
        await model.loadReferences()
        model.selectedReference = model.references.first

        let saved = await model.submit()

        #expect(!saved)
        #expect(model.writeError == "Ce produit n'est plus disponible.")
    }

    private func modelOnFoundations() async -> (PurchaseFormViewModel, FakeAPI) {
        let api = FakeAPI()
        api.onListProductReferences = { _ in
            references(("b1", "Play Booster", .BOOSTER), ("b2", "Collector Booster", .BOOSTER), ("d1", "Play Display", .DISPLAY))
        }
        let model = PurchaseFormViewModel(api: api)
        model.setCode = "FDN"
        await model.loadReferences()
        return (model, api)
    }

    @Test func aCreationGoesFromTheSetToThePriceAndBack() async {
        let (model, _) = await modelOnFoundations()
        #expect(model.step == .type)

        model.chooseType(.BOOSTER)
        #expect(model.step == .product)
        #expect(model.referencesOfSelectedType.map(\.id) == ["b1", "b2"])

        model.selectedReference = model.references.first
        #expect(model.step == .purchase)

        model.changeProduct()
        #expect(model.step == .product)

        model.changeType()
        #expect(model.step == .type)

        model.setCode = nil
        #expect(model.step == .set)
    }

    @Test func eachTypeCountsItsReferences() async {
        let (model, _) = await modelOnFoundations()

        #expect(model.referenceCount(of: .BOOSTER) == 2)
        #expect(model.referenceCount(of: .DISPLAY) == 1)
        #expect(model.referenceCount(of: .BUNDLE) == 0)
    }

    @Test func aTypeWithoutReferenceLeadsStraightToTheTypedInEntry() async {
        let (model, _) = await modelOnFoundations()

        model.chooseType(.BUNDLE)

        #expect(model.step == .purchase)
        #expect(model.isManualEntry)
        #expect(model.productType == .BUNDLE)
        model.changeProduct()
        #expect(model.step == .type)
    }

    @Test func onlyTheTypesOfTheSetAreTiles() async {
        let (model, _) = await modelOnFoundations()

        #expect(model.tileTypes == [.BOOSTER, .DISPLAY])
        #expect(model.canShowAllTypes)
        #expect(model.canChangeType)
    }

    @Test func theWayOutUnderTheTilesShowsEveryTypeUntilTheTypeIsChangedBack() async {
        let (model, _) = await modelOnFoundations()

        model.showAllTypes()
        #expect(model.tileTypes == SealedProductType.allCases)
        #expect(!model.canShowAllTypes)

        model.chooseType(.BUNDLE)
        model.changeProduct()
        #expect(model.step == .type)
        #expect(model.tileTypes == [.BOOSTER, .DISPLAY])
    }

    @Test func aSetWithoutReferenceShowsEveryTile() async {
        let model = PurchaseFormViewModel(api: apiWithoutReferences())
        model.setCode = "FDN"

        await model.loadReferences()

        #expect(model.step == .type)
        #expect(model.tileTypes == SealedProductType.allCases)
        #expect(!model.canShowAllTypes)
    }

    @Test func aSetOfPreconstructedDecksOnlySkipsTheTiles() async {
        let api = FakeAPI()
        api.onListProductReferences = { _ in
            references(("p1", "Deck A", .PRECONSTRUCTED_DECK), ("p2", "Deck B", .PRECONSTRUCTED_DECK))
        }
        let model = PurchaseFormViewModel(api: api)
        model.setCode = "FDC"

        await model.loadReferences()

        #expect(model.step == .product)
        #expect(model.selectedType == .PRECONSTRUCTED_DECK)
        #expect(model.referencesOfSelectedType.map(\.id) == ["p1", "p2"])
        #expect(!model.canChangeType)
        model.enterManually()
        #expect(model.productType == .PRECONSTRUCTED_DECK)
    }

    @Test func aLinkedPurchaseHasNoWayOutUnderTheTiles() async {
        let api = FakeAPI()
        api.onListProductReferences = { _ in
            references(("b1", "Play Booster", .BOOSTER), ("d1", "Play Display", .DISPLAY))
        }
        var linked = purchase("1")
        linked.product_reference_id = "b1"
        let model = PurchaseFormViewModel(api: api, editing: linked)
        await model.loadReferences()

        model.changeType()

        #expect(model.step == .type)
        #expect(model.tileTypes == [.BOOSTER, .DISPLAY])
        #expect(!model.canShowAllTypes)
    }

    @Test func thePriceIsValidatedOnceTheProductIsChosen() async {
        let (model, _) = await modelOnFoundations()
        model.chooseType(.BUNDLE)

        for invalid in ["-5", "4,999", "abc", "1 000"] {
            model.priceText = invalid
            #expect(!model.canSubmit, "\(invalid)")
        }
        for valid in ["", " ", "0", "0,00", "4,99", "4.99", "12"] {
            model.priceText = valid
            #expect(model.canSubmit, "\(valid)")
        }
    }

    @Test(arguments: ["", "0", "0,00"])
    func anEmptyOrZeroPriceRecordsAnOfferedProduct(price: String) async {
        let (model, api) = await modelOnFoundations()
        nonisolated(unsafe) var sent: Components.Schemas.CreateSealedProductRequest?
        api.onCreatePurchase = { input in
            if case let .json(body) = input.body { sent = body }
            return .created(.init(body: .json(purchase("1", cents: 0))))
        }
        model.chooseType(.BUNDLE)
        model.priceText = price

        #expect(await model.submit())

        #expect(sent?.amount_cents == 0)
    }

    @Test func aMistypedPriceSendsNothing() async {
        let (model, _) = await modelOnFoundations()
        model.chooseType(.BUNDLE)
        model.priceText = "4,9x"

        #expect(await !(model.submit()))

        #expect(model.writeError == nil)
    }

    @Test func anOfferedProductIsEditedWithAnEmptyPriceAndCanBeGivenOne() async {
        let api = apiWithoutReferences()
        nonisolated(unsafe) var sent: Components.Schemas.UpdatePurchaseRequest?
        api.onUpdatePurchase = { input in
            if case let .json(body) = input.body { sent = body }
            return .ok(.init(body: .json(purchase("1"))))
        }
        let model = PurchaseFormViewModel(api: api, editing: purchase("1", cents: 0))
        await model.loadReferences()
        #expect(model.priceText.isEmpty)
        model.priceText = "6,50"

        #expect(await model.submit())

        #expect(sent?.amount_cents == 650)
    }

    @Test func clearingThePriceOfAPurchaseDeclaresItOffered() async {
        let api = apiWithoutReferences()
        nonisolated(unsafe) var sent: Components.Schemas.UpdatePurchaseRequest?
        api.onUpdatePurchase = { input in
            if case let .json(body) = input.body { sent = body }
            return .ok(.init(body: .json(purchase("1", cents: 0))))
        }
        let model = PurchaseFormViewModel(api: api, editing: purchase("1"))
        await model.loadReferences()
        model.priceText = ""

        #expect(await model.submit())

        #expect(sent?.amount_cents == 0)
    }

    @Test func aCreationHandsTheCreatedPurchaseBack() async {
        let (model, api) = await modelOnFoundations()
        api.onCreatePurchase = { _ in .created(.init(body: .json(purchase("new-1")))) }
        model.chooseType(.BUNDLE)
        model.priceText = "5"

        let saved = await model.submit()

        #expect(saved)
        #expect(model.createdPurchase?.id == "new-1")
    }

    @Test func aRefusedCreationHandsNothingBack() async {
        let (model, api) = await modelOnFoundations()
        api.onCreatePurchase = { _ in throw APIError(code: "internal", status: 500) }
        model.chooseType(.BUNDLE)
        model.priceText = "5"

        let saved = await model.submit()

        #expect(!saved)
        #expect(model.createdPurchase == nil)
        #expect(model.writeError != nil)
    }

    @Test func aPurchaseEnteredByHandIsEditedTypedInEvenWhenItsSetHasReferences() async {
        let api = FakeAPI()
        api.onListProductReferences = { _ in references(("b1", "Play Booster", .BOOSTER)) }
        let model = PurchaseFormViewModel(api: api, editing: purchase("1"))

        await model.loadReferences()

        #expect(model.isManualEntry)
        #expect(model.canSubmit)
    }

    @Test func aPurchaseEnteredByHandCanBeLinkedToAReference() async {
        let api = FakeAPI()
        api.onListProductReferences = { _ in references(("b1", "Play Booster", .BOOSTER)) }
        nonisolated(unsafe) var sent: Components.Schemas.UpdatePurchaseRequest?
        api.onUpdatePurchase = { input in
            if case let .json(body) = input.body { sent = body }
            return .ok(.init(body: .json(purchase("1"))))
        }
        let model = PurchaseFormViewModel(api: api, editing: purchase("1"))
        await model.loadReferences()
        #expect(model.step == .purchase)
        model.changeProduct()
        #expect(model.step == .product)
        #expect(!model.canSubmit)
        model.selectedReference = model.references.first
        model.priceText = "6,50"

        let saved = await model.submit()

        #expect(saved)
        #expect(sent == .init(amount_cents: 650, product_reference_id: "b1", purchased_on: "2026-11-13"))
    }

    @Test func aLinkedPurchaseStartsOnItsReferenceAndChangesItWithinTheSet() async {
        let api = FakeAPI()
        api.onListProductReferences = { _ in
            references(("b1", "Play Booster", .BOOSTER), ("b2", "Collector Booster", .BOOSTER))
        }
        nonisolated(unsafe) var sent: Components.Schemas.UpdatePurchaseRequest?
        api.onUpdatePurchase = { input in
            if case let .json(body) = input.body { sent = body }
            return .ok(.init(body: .json(purchase("1"))))
        }
        var linked = purchase("1", cents: 499)
        linked.product_reference_id = "b1"
        let model = PurchaseFormViewModel(api: api, editing: linked)
        await model.loadReferences()
        #expect(model.selectedReference?.id == "b1")
        #expect(!model.isManualEntry)
        #expect(model.selectedReference?.id == "b1")

        model.selectedReference = model.references.last
        _ = await model.submit()

        #expect(sent == .init(amount_cents: 499, product_reference_id: "b2", purchased_on: "2026-11-13"))
    }

    @Test func aLinkedPurchaseCanChangeSetButNeedsAReferenceThere() async {
        let api = FakeAPI()
        api.onListProductReferences = { _ in references(("b1", "Play Booster", .BOOSTER)) }
        var linked = purchase("1")
        linked.product_reference_id = "b1"
        let model = PurchaseFormViewModel(api: api, editing: linked)
        await model.loadReferences()
        #expect(model.canSubmit)

        model.setCode = "ECL"
        await model.loadReferences()

        #expect(model.selectedReference == nil)
        #expect(!model.canSubmit)
    }

    @Test func deletesTheEditedPurchase() async {
        let api = FakeAPI()
        nonisolated(unsafe) var deletedID: String?
        api.onDeletePurchase = { input in
            deletedID = input.path.id
            return .noContent(.init())
        }
        let model = PurchaseFormViewModel(api: api, editing: purchase("1"))

        let deleted = await model.delete()

        #expect(deleted)
        #expect(deletedID == "1")
        #expect(api.calls == ["delete_purchase"])
    }

    @Test func aRefusedDeletionShowsTheTranslatedMessage() async {
        let api = FakeAPI()
        api.onDeletePurchase = { _ in throw APIError(code: "purchase_not_found", status: 404) }
        let model = PurchaseFormViewModel(api: api, editing: purchase("1"))

        let deleted = await model.delete()

        #expect(!deleted)
        #expect(model.writeError == "Cet achat n'existe plus.")
    }

    @Test func aNewPurchaseHasNothingToDelete() async {
        let api = FakeAPI()

        #expect(!(await PurchaseFormViewModel(api: api).delete()))
        #expect(api.calls.isEmpty)
    }

    @Test func editingStartsFromThePurchase() {
        let model = PurchaseFormViewModel(
            api: FakeAPI(),
            editing: purchase("1", type: .DISPLAY, name: "Boîte", set: ("ECL", "Lorwyn Eclipsed"), cents: 12000, on: "2026-10-02")
        )

        #expect(model.isEditing)
        #expect(model.productType == .DISPLAY)
        #expect(model.setCode == "ECL")
        #expect(model.selectedSet?.name == "Lorwyn Eclipsed")
        #expect(model.name == "Boîte")
        #expect(model.priceText == "120,00")
        #expect(PurchaseDate.string(from: model.date) == "2026-10-02")
    }

    @Test func editingSendsTheFormToThePurchase() async {
        let api = FakeAPI()
        nonisolated(unsafe) var sentID: String?
        nonisolated(unsafe) var sent: Components.Schemas.UpdatePurchaseRequest?
        api.onUpdatePurchase = { input in
            sentID = input.path.id
            if case let .json(body) = input.body { sent = body }
            return .ok(.init(body: .json(purchase("1"))))
        }
        let model = PurchaseFormViewModel(api: api, editing: purchase("1", name: "Ancien nom"))
        await model.loadReferences()
        model.name = ""
        model.priceText = "6,50"

        let saved = await model.submit()

        #expect(saved)
        #expect(sentID == "1")
        #expect(sent?.name == nil)
        #expect(sent?.amount_cents == 650)
        #expect(sent?.set_code == "FDN")
        #expect(api.calls.last == "update_purchase")
    }

    @Test func editingALinkedPurchaseNeedsOnlyAPriceAndSendsOnlyThePriceAndTheDay() async {
        let api = FakeAPI()
        api.onListProductReferences = { _ in references(("b1", "Play Booster", .BOOSTER)) }
        nonisolated(unsafe) var sent: Components.Schemas.UpdatePurchaseRequest?
        api.onUpdatePurchase = { input in
            if case let .json(body) = input.body { sent = body }
            return .ok(.init(body: .json(purchase("1"))))
        }
        var linked = purchase("1", name: "Foundations Play Booster", cents: 499)
        linked.product_reference_id = "b1"
        let model = PurchaseFormViewModel(api: api, editing: linked)
        await model.loadReferences()

        #expect(model.isLinked)
        #expect(model.canSubmit)
        model.priceText = "6,50"
        let saved = await model.submit()

        #expect(saved)
        #expect(sent == .init(amount_cents: 650, purchased_on: "2026-11-13"))
    }

    @Test func aCancelledReferencesLoadIsNotTakenForASetWithoutReference() async {
        let api = FakeAPI()
        api.onListProductReferences = { _ in throw CancellationError() }
        let model = PurchaseFormViewModel(api: api)
        model.setCode = "FDN"

        await model.loadReferences()

        #expect(!model.referencesLoaded)
        #expect(!model.isManualEntry)
    }

    @Test func translatesARefusedEdit() async {
        let api = FakeAPI()
        api.onUpdatePurchase = { _ in throw APIError(code: "purchase_not_found", status: 404) }
        let model = PurchaseFormViewModel(api: api, editing: purchase("1"))
        await model.loadReferences()

        let saved = await model.submit()

        #expect(!saved)
        #expect(model.writeError == "Cet achat n'existe plus.")
    }

    @Test func aLinkedPurchaseStartsOnThePurchaseStepAndGoesBackToTheTilesAndTheList() async {
        let api = FakeAPI()
        api.onListProductReferences = { _ in
            references(("b1", "Play Booster", .BOOSTER), ("b2", "Collector Booster", .BOOSTER))
        }
        var linked = purchase("1")
        linked.product_reference_id = "b1"
        let model = PurchaseFormViewModel(api: api, editing: linked)
        await model.loadReferences()

        #expect(model.step == .purchase)
        #expect(model.selectedReference?.id == "b1")

        model.changeProduct()
        #expect(model.step == .product)
        #expect(model.isLinked)

        model.changeType()
        #expect(model.step == .type)
    }

    @Test func aLinkedPurchaseGoesBackToTheTilesWhenItsSetChanges() async {
        let api = FakeAPI()
        api.onListProductReferences = { _ in
            references(("b1", "Play Booster", .BOOSTER), ("d1", "Play Display", .DISPLAY))
        }
        var linked = purchase("1")
        linked.product_reference_id = "b1"
        let model = PurchaseFormViewModel(api: api, editing: linked)
        await model.loadReferences()

        model.setCode = "DSK"
        await model.loadReferences()

        #expect(model.step == .type)
        #expect(!model.canSubmit)
    }

    @Test func aPurchaseEnteredByHandStartsOnItsTypedInEntry() async {
        let api = FakeAPI()
        api.onListProductReferences = { _ in references(("b1", "Play Booster", .BOOSTER)) }
        let model = PurchaseFormViewModel(api: api, editing: purchase("1", type: .BUNDLE, name: "Mon bundle"))
        await model.loadReferences()

        #expect(model.step == .purchase)
        #expect(model.isManualEntry)
        #expect(model.productType == .BUNDLE)
        #expect(model.name == "Mon bundle")

        model.changeType()
        #expect(model.step == .type)
    }

    @Test func aLinkedPurchaseCanOnlyPickTheTypesItsSetHasReferencesFor() async {
        let api = FakeAPI()
        api.onListProductReferences = { _ in references(("b1", "Play Booster", .BOOSTER)) }
        var linked = purchase("1")
        linked.product_reference_id = "b1"
        let model = PurchaseFormViewModel(api: api, editing: linked)
        await model.loadReferences()

        #expect(model.isTypeEnabled(.BOOSTER))
        #expect(!model.isTypeEnabled(.DISPLAY))
    }

    @Test func aNewPurchaseCanPickAnyType() async {
        let model = PurchaseFormViewModel(api: apiWithoutReferences())
        model.setCode = "FDN"
        await model.loadReferences()

        #expect(model.isTypeEnabled(.DISPLAY))
    }

    @Test func aLinkedPurchaseKeepsItsReferenceWhenTheReferencesFailToLoad() async {
        let api = FakeAPI()
        api.onListProductReferences = { _ in throw APIError(code: "internal", status: 500) }
        nonisolated(unsafe) var sent: Components.Schemas.UpdatePurchaseRequest?
        api.onUpdatePurchase = { input in
            if case let .json(body) = input.body { sent = body }
            return .ok(.init(body: .json(purchase("1"))))
        }
        var linked = purchase("1", cents: 499)
        linked.product_reference_id = "b1"
        let model = PurchaseFormViewModel(api: api, editing: linked)

        await model.loadReferences()

        #expect(model.step == .purchase)
        #expect(model.canSubmit)
        model.priceText = "6,50"
        #expect(await model.submit())
        #expect(sent == .init(amount_cents: 650, purchased_on: "2026-11-13"))
    }

    @Test func aLinkedPurchaseThatChangesItsProductMustPickAnotherOne() async {
        let api = FakeAPI()
        api.onListProductReferences = { _ in throw APIError(code: "internal", status: 500) }
        var linked = purchase("1")
        linked.product_reference_id = "b1"
        let model = PurchaseFormViewModel(api: api, editing: linked)
        await model.loadReferences()

        model.changeProduct()

        #expect(!model.canSubmit)
    }
}
