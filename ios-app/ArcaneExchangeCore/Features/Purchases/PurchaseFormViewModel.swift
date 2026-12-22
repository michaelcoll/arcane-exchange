import APIClient
import Foundation

/// Backs the form that records a sealed product, or edits one (`POST` and `PATCH /purchases`).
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
        choice = ProductReferenceChoice(api: api, setCode: purchase?.set?.code)
        productType = purchase?.product_type ?? .BOOSTER
        name = purchase?.name ?? ""
        // An offered product is edited as it was typed: with no price.
        priceText = purchase.map { $0.isOffered ? "" : EuroInput.text(cents: Int($0.amount_cents)) } ?? ""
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

    /// The Product references of the chosen set, once loaded.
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

    /// A purchase linked to a Product reference gets its type, set and name from it: they are
    /// changed by changing the reference.
    package var isLinked: Bool {
        editing?.product_reference_id != nil
    }

    /// Type, set and name are typed in: the way out of the list, a set without reference, or a
    /// purchase entered by hand. Never on a linked purchase, whose type, set and name come from
    /// its reference.
    package var isManualEntry: Bool {
        !isLinked && (entersManually || (referencesLoaded && references.isEmpty))
    }

    /// The reference picked to link the purchase to; nil when it keeps the one it has.
    private var newReference: ProductReference? {
        guard let selectedReference, selectedReference.id != editing?.product_reference_id else { return nil }
        return selectedReference
    }

    /// A linked purchase still has its own reference, in its own set: it needs no reference loaded
    /// to be saved, whether the list failed to load or no longer contains it.
    private var keepsItsReference: Bool {
        isLinked && !changesItsProduct && setCode == editing?.set?.code
    }

    /// The player went back to the tiles or to the list of the product of a linked purchase.
    private var changesItsProduct = false

    /// The step a creation or an edit is on: the set, the type, the product of that type, then the price and
    /// the day.
    package enum Step {
        case set
        case type
        case product
        case purchase
    }

    /// The type the player picked, nil until step 2 is done.
    package private(set) var selectedType: SealedProductType?

    /// The step of a creation or an edit, derived from what is chosen.
    package var step: Step {
        if setCode == nil {
            return .set
        }
        if keepsItsReference {
            return .purchase
        }
        if selectedType == nil {
            return .type
        }
        return productChosen ? .purchase : .product
    }

    /// The purchase has its product once a reference is picked, the typed-in entry is taken, or a
    /// linked purchase keeps its own reference.
    package var productChosen: Bool {
        selectedReference != nil || keepsItsReference || (referencesLoaded && selectedType != nil && isManualEntry)
    }

    /// How many references the chosen set has of this type: what a type tile shows.
    package func referenceCount(of type: SealedProductType) -> Int {
        references.count { $0.product_type == type }
    }

    /// Whether a type tile can be picked: on a linked purchase, only a type the set has a reference
    /// for, since the typed-in entry is not open to it.
    package func isTypeEnabled(_ type: SealedProductType) -> Bool {
        !isLinked || referenceCount(of: type) > 0
    }

    /// The types the chosen set has a reference for, in the order of the tiles.
    private var typesWithReferences: [SealedProductType] {
        SealedProductType.allCases.filter { referenceCount(of: $0) > 0 }
    }

    /// The player took "Mon produit n'est pas dans la liste" under the tiles: every type is shown.
    private var showsAllTypes = false

    /// The tiles of the type step: the types the set has a reference for, or all five when it has
    /// none or the player looks for a product outside the list.
    package var tileTypes: [SealedProductType] {
        let withReferences = typesWithReferences
        return showsAllTypes || withReferences.isEmpty ? SealedProductType.allCases : withReferences
    }

    /// Whether the tiles offer "Mon produit n'est pas dans la liste", the way to a hidden type,
    /// entered by hand. Never on a linked purchase, since the typed-in entry is not open to it.
    package var canShowAllTypes: Bool {
        !isLinked && tileTypes.count < SealedProductType.allCases.count
    }

    /// "Mon produit n'est pas dans la liste" under the tiles: shows the five types.
    package func showAllTypes() {
        showsAllTypes = true
    }

    /// Whether the list of a type offers "Changer de type": not when the set has a reference of a
    /// single type, picked for the player.
    package var canChangeType: Bool {
        typesWithReferences.count > 1
    }

    /// The references of the chosen type, in the order of the API.
    package var referencesOfSelectedType: [ProductReference] {
        references.filter { $0.product_type == selectedType }
    }

    /// The price is an amount or left empty for an offered product, a set is chosen, and so is the
    /// product: a reference, or the typed-in entry with its type.
    package var canSubmit: Bool {
        EuroInput.sealedProductCents(from: priceText) != nil && setCode != nil && productChosen
    }

    /// Loads the references of the chosen set and forgets the choice made for the previous one.
    /// An edit starts on its purchase step in its own set: on its reference when linked, on its
    /// typed-in entry otherwise. Elsewhere, a set with references of a single type, such as a
    /// Commander set and its preconstructed decks, skips the tiles: that type is picked.
    package func loadReferences() async {
        entersManually = false
        changesItsProduct = false
        showsAllTypes = false
        selectedType = nil
        await choice.loadReferences()
        if let editing, setCode == editing.set?.code {
            if let id = editing.product_reference_id {
                selectedReference = references.first { $0.id == id }
                selectedType = selectedReference?.product_type
            } else if editing.kind == .sealed_product {
                entersManually = true
                selectedType = productType
            }
        } else if typesWithReferences.count == 1, let type = typesWithReferences.first {
            selectedType = type
            productType = type
        }
    }

    /// Picks a type tile. A type with no reference leads straight to the typed-in entry.
    package func chooseType(_ type: SealedProductType) {
        changesItsProduct = true
        selectedType = type
        productType = type
        selectedReference = nil
        entersManually = referenceCount(of: type) == 0
    }

    /// "Changer de type": back to the tiles.
    package func changeType() {
        changesItsProduct = true
        showsAllTypes = false
        selectedType = nil
        selectedReference = nil
        entersManually = false
    }

    /// "Modifier": reopens the choice of the product, or of the type when it has no reference.
    package func changeProduct() {
        changesItsProduct = true
        selectedReference = nil
        entersManually = false
        if referencesOfSelectedType.isEmpty {
            showsAllTypes = false
            selectedType = nil
        }
    }

    /// "Mon produit n'est pas dans la liste".
    package func enterManually() {
        changesItsProduct = true
        selectedReference = nil
        entersManually = true
    }

    /// Set once a creation succeeded: the purchase whose detail the list opens.
    package private(set) var createdPurchase: Purchase?

    package func loadSets() async {
        await choice.loadSets()
    }

    /// Returns whether the purchase was saved, so the form can close.
    package func submit() async -> Bool {
        guard canSubmit, let cents = EuroInput.sealedProductCents(from: priceText) else { return false }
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
                        name: name.isEmpty ? nil : name,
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
