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

    package var productType: SealedProductType
    /// Code of the chosen set, nil until one is picked.
    package var setCode: String?
    /// Optional label, e.g. the name of a preconstructed deck.
    package var name: String
    /// The amount in euros, as typed.
    package var priceText: String
    /// The day of the purchase: today for a creation.
    package var date: Date

    package private(set) var sets: [SetInfo] = []
    /// Set when the sets could not be loaded. French message, ready to show.
    package private(set) var loadError: String?
    /// Set when the write failed. French message, ready to show.
    package private(set) var writeError: String?
    package private(set) var isSaving = false

    /// The Product references of the chosen set, once loaded (creation only).
    package private(set) var references: [ProductReference] = []
    /// Whether the references of the chosen set are loaded: until then, nothing can be submitted.
    package private(set) var referencesLoaded = false
    /// The reference the new purchase is linked to: it gives the purchase its type, set and name.
    package var selectedReference: ProductReference?
    /// The player took "Mon produit n'est pas dans la liste": type, set and name are typed in.
    private var entersManually = false

    package init(api: any APIProtocol, editing purchase: Purchase? = nil) {
        self.api = api
        editing = purchase
        productType = purchase?.product_type ?? .BOOSTER
        setCode = purchase?.set?.code
        name = purchase?.name ?? ""
        priceText = purchase.map { EuroInput.text(cents: Int($0.amount_cents)) } ?? ""
        date = purchase.flatMap { PurchaseDate.date(from: $0.purchased_on) } ?? Date()
    }

    package var isEditing: Bool {
        editing != nil
    }

    package var selectedSet: SetInfo? {
        sets.first { $0.code == setCode } ?? editing?.set.flatMap { $0.code == setCode ? $0 : nil }
    }

    /// A single card purchase, edited by its price and day only: it has no type, set or name.
    package var isSingleCard: Bool {
        editing?.kind == .single_card
    }

    /// Type, set and name are typed in: an edit, the way out of the list, or a set without reference.
    package var isManualEntry: Bool {
        isEditing || entersManually || (referencesLoaded && references.isEmpty)
    }

    /// The references of the set by type, in the order of the types, each in the order of the API.
    package var referenceGroups: [ProductReferenceGroup] {
        SealedProductType.allCases.compactMap { type in
            let group = references.filter { $0.product_type == type }
            return group.isEmpty ? nil : ProductReferenceGroup(type: type, references: group)
        }
    }

    /// The price is a positive amount, and a set is chosen unless it is a single card purchase. A
    /// new purchase also needs a reference, or the typed-in entry.
    package var canSubmit: Bool {
        guard EuroInput.cents(from: priceText) != nil else { return false }
        if isSingleCard {
            return true
        }
        return setCode != nil && (isEditing || selectedReference != nil || (referencesLoaded && isManualEntry))
    }

    /// Loads the references of the chosen set and forgets the choice made for the previous one.
    /// An edit keeps its typed-in fields; a failed load falls back to them too.
    package func loadReferences() async {
        selectedReference = nil
        entersManually = false
        references = []
        referencesLoaded = false
        guard !isEditing, let code = setCode else { return }
        let loaded: [ProductReference]
        do {
            loaded = try await api.list_product_references(path: .init(set_code: code)).ok.body.json
        } catch where APIError.isCancellation(error) {
            return
        } catch {
            loaded = []
        }
        guard setCode == code else { return }
        references = loaded
        referencesLoaded = true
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
        guard sets.isEmpty else { return }
        loadError = nil
        do {
            sets = try await api.list_sets().ok.body.json
        } catch {
            loadError = APIError.read(error).message
        }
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
            if let editing, isSingleCard {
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
