import APIClient
import Foundation

/// Backs the form that records a sealed product, or edits a purchase, sealed product or single
/// card (`POST` and `PATCH /purchases`).
@MainActor
@Observable
package final class PurchaseFormViewModel {
    private let api: any APIProtocol
    /// The purchase being edited, nil for a creation.
    private let editing: Purchase?
    /// The set and the Product reference the player picks.
    package let choice: ProductReferenceChoice

    package var productType: SealedProductType
    /// Optional label, e.g. the name of a preconstructed deck.
    package var name: String
    /// The amount in euros, as typed.
    package var priceText: String
    /// The day of the purchase: today for a creation.
    package var date: Date

    /// Set when the write failed. French message, ready to show.
    package private(set) var writeError: String?
    package private(set) var isSaving = false

    /// The player took "Mon produit n'est pas dans la liste": type, set and name are typed in. A
    /// purchase entered by hand starts so when edited.
    private var entersManually = false

    package init(api: any APIProtocol, editing purchase: Purchase? = nil) {
        self.api = api
        editing = purchase
        entersManually = purchase.map { $0.kind == .sealed_product && $0.product_reference_id == nil } ?? false
        choice = ProductReferenceChoice(api: api, setCode: purchase?.set?.code)
        productType = purchase?.product_type ?? .BOOSTER
        name = purchase?.name ?? ""
        priceText = purchase.map { EuroInput.text(cents: Int($0.amount_cents)) } ?? ""
        date = purchase.flatMap { PurchaseDate.date(from: $0.purchased_on) } ?? Date()
    }

    package var isEditing: Bool {
        editing != nil
    }

    /// Code of the chosen set, nil until one is picked.
    package var setCode: String? {
        get { choice.setCode }
        set { choice.setCode = newValue }
    }

    package var sets: [SetInfo] {
        choice.sets
    }

    /// Set when the sets could not be loaded. French message, ready to show.
    package var loadError: String? {
        choice.setsError
    }

    /// The Product references of the chosen set, once loaded (creation only).
    package var references: [ProductReference] {
        choice.references
    }

    /// Whether the references of the chosen set are loaded: until then, nothing can be submitted.
    package var referencesLoaded: Bool {
        choice.referencesLoaded
    }

    /// The reference the purchase is linked to: it gives the purchase its type, set and name. On a
    /// linked purchase, the current one until another is picked.
    package var selectedReference: ProductReference? {
        get { choice.selectedReference }
        set { choice.selectedReference = newValue }
    }

    package var selectedSet: SetInfo? {
        sets.first { $0.code == setCode } ?? editing?.set.flatMap { $0.code == setCode ? $0 : nil }
    }

    /// A single card purchase, edited by its price and day only: it has no type, set or name.
    package var isSingleCard: Bool {
        editing?.kind == .single_card
    }

    /// A purchase linked to a Product reference gets its type, set and name from it: they are
    /// changed by changing the reference.
    package var isLinked: Bool {
        editing?.product_reference_id != nil
    }

    /// The product can be chosen: not for a single card, which is edited by its price and day only.
    package var editsProduct: Bool {
        !isSingleCard
    }

    /// Type, set and name are typed in: the way out of the list, a set without reference, or a
    /// purchase entered by hand. Never on a linked purchase, whose type, set and name come from
    /// its reference.
    package var isManualEntry: Bool {
        !isLinked && (entersManually || (referencesLoaded && references.isEmpty))
    }

    /// Whether the player can type the product in instead of picking a reference.
    package var canEnterManually: Bool {
        !isLinked
    }

    /// The reference picked to link the purchase to; nil when it keeps the one it has.
    private var newReference: ProductReference? {
        guard let selectedReference, selectedReference.id != editing?.product_reference_id else { return nil }
        return selectedReference
    }

    /// The references of the set by type, in the order of the types, each in the order of the API.
    package var referenceGroups: [ProductReferenceGroup] {
        choice.referenceGroups
    }

    /// The step a creation is on: the set, the type, the product of that type, then the price and
    /// the day.
    package enum Step {
        case set
        case type
        case product
        case purchase
    }

    /// The type the player picked for a new purchase, nil until step 2 is done.
    package private(set) var selectedType: SealedProductType?

    /// The step of a creation, derived from what is chosen.
    package var step: Step {
        if setCode == nil {
            return .set
        }
        if selectedType == nil {
            return .type
        }
        return productChosen ? .purchase : .product
    }

    /// A new purchase has its product once a reference is picked, or the typed-in entry is taken.
    package var productChosen: Bool {
        selectedReference != nil || (referencesLoaded && selectedType != nil && isManualEntry)
    }

    /// How many references the chosen set has of this type: what a type tile shows.
    package func referenceCount(of type: SealedProductType) -> Int {
        references.count { $0.product_type == type }
    }

    /// The references of the chosen type, in the order of the API.
    package var referencesOfSelectedType: [ProductReference] {
        references.filter { $0.product_type == selectedType }
    }

    /// The price is a positive amount, and a set is chosen unless the purchase has no product to
    /// edit. The product is a reference, or the typed-in entry; a linked purchase keeps its
    /// reference as long as its set is not changed. A new purchase also needs a type chosen for
    /// the typed-in entry.
    package var canSubmit: Bool {
        guard EuroInput.cents(from: priceText) != nil else { return false }
        if !editsProduct {
            return true
        }
        guard setCode != nil else { return false }
        if !isEditing {
            return productChosen
        }
        if isLinked {
            return selectedReference != nil || setCode == editing?.set?.code
        }
        return selectedReference != nil || isManualEntry
    }

    /// Loads the references of the chosen set and forgets the choice made for the previous one.
    /// An edit keeps its way of entering the product; a linked purchase starts on its reference.
    package func loadReferences() async {
        if !isEditing {
            entersManually = false
            selectedType = nil
        }
        await choice.loadReferences()
        if let id = editing?.product_reference_id, setCode == editing?.set?.code, selectedReference == nil {
            selectedReference = references.first { $0.id == id }
        }
    }

    /// Picks a type tile. A type with no reference leads straight to the typed-in entry.
    package func chooseType(_ type: SealedProductType) {
        selectedType = type
        productType = type
        selectedReference = nil
        entersManually = referenceCount(of: type) == 0
    }

    /// "Changer de type": back to the tiles.
    package func changeType() {
        selectedType = nil
        selectedReference = nil
        entersManually = false
    }

    /// "Modifier": reopens the choice of the product, or of the type when it has no reference.
    package func changeProduct() {
        selectedReference = nil
        entersManually = false
        if referencesOfSelectedType.isEmpty {
            selectedType = nil
        }
    }

    /// "Mon produit n'est pas dans la liste".
    package func enterManually() {
        selectedReference = nil
        entersManually = true
    }

    /// "Choisir dans la liste", on the edit form.
    package func chooseFromList() {
        entersManually = false
    }

    /// Set once a creation succeeded: the purchase the Scanner can be opened on.
    package private(set) var createdPurchase: Purchase?

    /// "Créer et scanner": creates the purchase, then opens the Scanner with it already chosen.
    package func createAndScan(router: AppRouter) async -> Bool {
        guard await submit(), let created = createdPurchase else { return false }
        router.scan(sealedProductID: created.id)
        return true
    }

    package func loadSets() async {
        await choice.loadSets()
    }

    /// Returns whether the purchase was saved, so the form can close.
    package func submit() async -> Bool {
        guard canSubmit, let cents = EuroInput.cents(from: priceText) else { return false }
        isSaving = true
        writeError = nil
        createdPurchase = nil
        defer { isSaving = false }
        let amount = Int32(cents)
        let day = PurchaseDate.string(from: date)
        do {
            if let editing {
                let body: Components.Schemas.UpdatePurchaseRequest = if let newReference {
                    .init(amount_cents: amount, product_reference_id: newReference.id, purchased_on: day)
                } else if isManualEntry, let setCode {
                    .init(
                        amount_cents: amount,
                        name: name,
                        product_type: productType,
                        purchased_on: day,
                        set_code: setCode
                    )
                } else {
                    .init(amount_cents: amount, purchased_on: day)
                }
                _ = try await api.update_purchase(path: .init(id: editing.id), body: .json(body)).ok
            } else if let selectedReference {
                createdPurchase = try await api.create_purchase(body: .json(.init(
                    amount_cents: amount,
                    product_reference_id: selectedReference.id,
                    purchased_on: day
                ))).created.body.json
            } else if let setCode {
                createdPurchase = try await api.create_purchase(body: .json(.init(
                    amount_cents: amount,
                    name: name.isEmpty ? nil : name,
                    product_type: productType,
                    purchased_on: day,
                    set_code: setCode
                ))).created.body.json
            }
            return true
        } catch {
            writeError = APIError.read(error).message
            return false
        }
    }

    /// Deletes the edited purchase, never a card of the collection. Returns whether it was deleted,
    /// so the form can close.
    package func delete() async -> Bool {
        guard let editing else { return false }
        isSaving = true
        writeError = nil
        defer { isSaving = false }
        do {
            _ = try await api.delete_purchase(path: .init(id: editing.id)).noContent
            return true
        } catch {
            writeError = APIError.read(error).message
            return false
        }
    }
}
