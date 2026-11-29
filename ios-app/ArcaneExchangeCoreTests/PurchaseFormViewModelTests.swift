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

    @Test func cannotBeSubmittedWithoutASetOrAPositivePrice() async {
        let model = PurchaseFormViewModel(api: apiWithoutReferences())
        #expect(!model.canSubmit)

        model.setCode = "FDN"
        await model.loadReferences()
        #expect(!model.canSubmit)

        model.priceText = "0"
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
        #expect(model.referenceGroups.map(\.type) == [.BOOSTER, .DISPLAY])
        #expect(model.referenceGroups.first?.references.map(\.name) == ["Play Booster", "Collector Booster"])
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

    @Test func thePriceIsValidatedOnceTheProductIsChosen() async {
        let (model, _) = await modelOnFoundations()
        model.chooseType(.BUNDLE)

        for invalid in ["", "0", "-5", "4,999", "abc"] {
            model.priceText = invalid
            #expect(!model.canSubmit, "\(invalid)")
        }
        for valid in ["4,99", "4.99", "12"] {
            model.priceText = valid
            #expect(model.canSubmit, "\(valid)")
        }
    }

    @Test func createAndScanHandsTheCreatedPurchaseToTheScanner() async {
        let (model, api) = await modelOnFoundations()
        api.onCreatePurchase = { _ in .created(.init(body: .json(purchase("new-1")))) }
        model.chooseType(.BOOSTER)
        model.selectedReference = model.references.first
        model.priceText = "5"
        let router = AppRouter()

        let done = await model.createAndScan(router: router)

        #expect(done)
        #expect(router.tab == .scanner)
        #expect(router.pendingSealedProductID == "new-1")
    }

    @Test func aRefusedCreationDoesNotOpenTheScanner() async {
        let (model, api) = await modelOnFoundations()
        api.onCreatePurchase = { _ in throw APIError(code: "internal", status: 500) }
        model.chooseType(.BUNDLE)
        model.priceText = "5"
        let router = AppRouter()

        let done = await model.createAndScan(router: router)

        #expect(!done)
        #expect(router.tab == .collection)
        #expect(router.pendingSealedProductID == nil)
    }

    @Test func createWithoutOpeningLeavesTheScannerAlone() async {
        let (model, api) = await modelOnFoundations()
        api.onCreatePurchase = { _ in .created(.init(body: .json(purchase("new-1")))) }
        model.chooseType(.BUNDLE)
        model.priceText = "5"

        let saved = await model.submit()

        #expect(saved)
        #expect(model.createdPurchase?.id == "new-1")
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
        model.chooseFromList()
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
        #expect(!model.canEnterManually)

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
        #expect(model.priceText == "120")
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
        model.name = ""
        model.priceText = "6,50"

        let saved = await model.submit()

        #expect(saved)
        #expect(sentID == "1")
        // An empty name clears the stored one.
        #expect(sent?.name == "")
        #expect(sent?.amount_cents == 650)
        #expect(sent?.set_code == "FDN")
        #expect(api.calls == ["update_purchase"])
    }

    @Test func editingASingleCardPurchaseNeedsOnlyAPriceAndSendsOnlyThePriceAndTheDay() async {
        let api = FakeAPI()
        nonisolated(unsafe) var sent: Components.Schemas.UpdatePurchaseRequest?
        api.onUpdatePurchase = { input in
            if case let .json(body) = input.body { sent = body }
            return .ok(.init(body: .json(singleCardPurchase("1"))))
        }
        let model = PurchaseFormViewModel(api: api, editing: singleCardPurchase("1", cents: 800))

        #expect(model.isSingleCard)
        #expect(model.canSubmit)
        #expect(model.priceText == "8")
        model.priceText = "6,50"
        let saved = await model.submit()

        #expect(saved)
        #expect(sent == .init(amount_cents: 650, purchased_on: "2026-11-13"))
    }

    @Test func editingALinkedPurchaseNeedsOnlyAPriceAndSendsOnlyThePriceAndTheDay() async {
        let api = FakeAPI()
        nonisolated(unsafe) var sent: Components.Schemas.UpdatePurchaseRequest?
        api.onUpdatePurchase = { input in
            if case let .json(body) = input.body { sent = body }
            return .ok(.init(body: .json(purchase("1"))))
        }
        var linked = purchase("1", name: "Foundations Play Booster", cents: 499)
        linked.product_reference_id = "b1"
        let model = PurchaseFormViewModel(api: api, editing: linked)

        #expect(model.isLinked)
        #expect(model.canSubmit)
        model.priceText = "6,50"
        let saved = await model.submit()

        #expect(saved)
        #expect(sent == .init(amount_cents: 650, purchased_on: "2026-11-13"))
    }

    @Test func aPurchaseWithoutReferenceEditsItsProduct() {
        #expect(PurchaseFormViewModel(api: FakeAPI(), editing: purchase("1")).editsProduct)
        #expect(PurchaseFormViewModel(api: FakeAPI()).editsProduct)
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

    @Test func aSealedProductIsNotASingleCard() {
        #expect(!PurchaseFormViewModel(api: FakeAPI(), editing: purchase("1")).isSingleCard)
        #expect(!PurchaseFormViewModel(api: FakeAPI()).isSingleCard)
    }

    @Test func translatesARefusedEdit() async {
        let api = FakeAPI()
        api.onUpdatePurchase = { _ in throw APIError(code: "purchase_not_found", status: 404) }
        let model = PurchaseFormViewModel(api: api, editing: purchase("1"))

        let saved = await model.submit()

        #expect(!saved)
        #expect(model.writeError == "Cet achat n'existe plus.")
    }
}
