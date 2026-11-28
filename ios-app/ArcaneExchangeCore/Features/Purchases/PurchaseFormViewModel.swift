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
    /// The set and the Product reference the player picks (creation only).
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

    /// The player took "Mon produit n'est pas dans la liste": type, set and name are typed in.
    private var entersManually = false

    package init(api: any APIProtocol, editing purchase: Purchase? = nil) {
        self.api = api
        editing = purchase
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

    /// The reference the new purchase is linked to: it gives the purchase its type, set and name.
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
    /// changed by changing the reference, from the detail of the purchase.
    package var isLinked: Bool {
        editing?.product_reference_id != nil
    }

    /// Type, set and name can be chosen or typed in: not for a single card or a linked purchase,
    /// which are edited by their price and day only.
    package var editsProduct: Bool {
        !isSingleCard && !isLinked
    }

    /// Type, set and name are typed in: an edit, the way out of the list, or a set without reference.
    package var isManualEntry: Bool {
        isEditing || entersManually || (referencesLoaded && references.isEmpty)
    }

    /// The references of the set by type, in the order of the types, each in the order of the API.
    package var referenceGroups: [ProductReferenceGroup] {
        choice.referenceGroups
    }

    /// The price is a positive amount, and a set is chosen unless the purchase has no product to
    /// edit. A new purchase also needs a reference, or the typed-in entry.
    package var canSubmit: Bool {
        guard EuroInput.cents(from: priceText) != nil else { return false }
        if !editsProduct {
            return true
        }
        return setCode != nil && (isEditing || selectedReference != nil || (referencesLoaded && isManualEntry))
    }

    /// Loads the references of the chosen set and forgets the choice made for the previous one.
    /// An edit keeps its typed-in fields; a failed load falls back to them too.
    package func loadReferences() async {
        entersManually = false
        guard !isEditing else { return }
        await choice.loadReferences()
    }

    /// "Mon produit n'est pas dans la liste".
    package func enterManually() {
        selectedReference = nil
        entersManually = true
    }

    package func chooseFromList() {
        entersManually = false
    }

    package func loadSets() async {
        await choice.loadSets()
    }

    /// Returns whether the purchase was saved, so the form can close.
    package func submit() async -> Bool {
        guard canSubmit, let cents = EuroInput.cents(from: priceText) else { return false }
        isSaving = true
        writeError = nil
        defer { isSaving = false }
        let amount = Int32(cents)
        let day = PurchaseDate.string(from: date)
        do {
            if let editing, !editsProduct {
                _ = try await api.update_purchase(
                    path: .init(id: editing.id),
                    body: .json(.init(amount_cents: amount, purchased_on: day))
                ).ok
            } else if let editing, let setCode {
                _ = try await api.update_purchase(
                    path: .init(id: editing.id),
                    body: .json(.init(
                        amount_cents: amount,
                        name: name,
                        product_type: productType,
                        purchased_on: day,
                        set_code: setCode
                    ))
                ).ok
            } else if let selectedReference {
                _ = try await api.create_purchase(body: .json(.init(
                    amount_cents: amount,
                    product_reference_id: selectedReference.id,
                    purchased_on: day
                ))).created
            } else if let setCode {
                _ = try await api.create_purchase(body: .json(.init(
                    amount_cents: amount,
                    name: name.isEmpty ? nil : name,
                    product_type: productType,
                    purchased_on: day,
                    set_code: setCode
                ))).created
            }
            return true
        } catch {
            writeError = APIError.read(error).message
            return false
        }
    }
}
