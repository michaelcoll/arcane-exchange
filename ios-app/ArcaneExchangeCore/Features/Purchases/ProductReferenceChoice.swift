import APIClient
import Foundation

/// What picking a Product reference takes: a set among the known sets, then one of the references of
/// that set. Shared by the purchase form and the detail of a purchase.
@MainActor
@Observable
package final class ProductReferenceChoice {
    private let api: any APIProtocol

    package private(set) var sets: [SetInfo] = []
    /// Set when the sets could not be loaded. French message, ready to show.
    package private(set) var setsError: String?
    /// Code of the chosen set, nil until one is picked.
    package var setCode: String?

    /// The references of the chosen set, once loaded.
    package private(set) var references: [ProductReference] = []
    /// Whether the references of the chosen set are loaded.
    package private(set) var referencesLoaded = false
    /// Set when the references could not be loaded. French message, ready to show.
    package private(set) var referencesError: String?
    package var selectedReference: ProductReference?

    package init(api: any APIProtocol, setCode: String?) {
        self.api = api
        self.setCode = setCode
    }

    /// The references of the chosen set by type, in the order of the types, each in the order of the
    /// API.
    package var referenceGroups: [ProductReferenceGroup] {
        ProductReferenceGroup.groups(of: references)
    }

    package func loadSets() async {
        guard sets.isEmpty else { return }
        setsError = nil
        do {
            sets = try await api.list_sets().ok.body.json
        } catch {
            setsError = APIError.read(error).message
        }
    }

    /// Loads the references of the chosen set and forgets the choice made for the previous one. A
    /// failed load leaves no reference, with its message in `referencesError`; a cancelled one
    /// leaves them not loaded.
    package func loadReferences() async {
        selectedReference = nil
        references = []
        referencesLoaded = false
        referencesError = nil
        guard let code = setCode else { return }
        let loaded: [ProductReference]
        var failure: String?
        do {
            loaded = try await api.list_product_references(path: .init(set_code: code)).ok.body.json
        } catch where APIError.isCancellation(error) {
            return
        } catch {
            loaded = []
            failure = APIError.read(error).message
        }
        guard setCode == code else { return }
        references = loaded
        referencesError = failure
        referencesLoaded = true
    }
}
