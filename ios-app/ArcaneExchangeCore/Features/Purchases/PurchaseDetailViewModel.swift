import APIClient
import Foundation

package typealias PurchaseDetail = Components.Schemas.PurchaseDetailResponse
package typealias PurchaseContentLine = Components.Schemas.PurchaseContentLineResponse

/// Backs the detail of a sealed product (`GET /purchases/{id}`): what it contained, the value of
/// that content at today's trend prices, and how it compares with the price paid.
@MainActor
@Observable
package final class PurchaseDetailViewModel {
    private let api: any APIProtocol

    /// The purchase the screen was opened on, shown until the detail is loaded; the one the API
    /// returned once it was linked to a reference.
    package private(set) var purchase: Purchase
    package private(set) var detail: PurchaseDetail?
    /// Set when the load failed. French message, ready to show.
    package private(set) var loadError: String?

    /// The set and the Product reference the player picks to link the purchase to.
    package let choice: ProductReferenceChoice
    /// Set when the link was refused. French message, ready to show.
    package private(set) var linkError: String?
    package private(set) var isLinking = false

    package init(purchase: Purchase, api: any APIProtocol) {
        self.purchase = purchase
        self.api = api
        choice = ProductReferenceChoice(api: api, setCode: purchase.set?.code)
    }

    package var hasLoaded: Bool {
        detail != nil
    }

    package func load() async {
        let previousError = loadError
        loadError = nil
        do {
            detail = try await api.get_purchase(path: .init(id: purchase.id)).ok.body.json
        } catch where APIError.isCancellation(error) {
            // A cancelled load: the screen stays as it was, its error included.
            loadError = previousError
        } catch {
            detail = nil
            loadError = APIError.read(error).message
        }
    }

    /// "Relier à un produit" or "Changer de produit"; nil for a single card purchase, which has no
    /// reference.
    package var linkActionLabel: String? {
        guard purchase.kind == .sealed_product else { return nil }
        return purchase.product_reference_id == nil ? "Relier à un produit" : "Changer de produit"
    }

    /// Opens the picker on the purchase's set, with nothing picked.
    package func startLinking() {
        choice.setCode = purchase.set?.code
        choice.selectedReference = nil
        linkError = nil
    }

    /// The message to show in the picker: the refused link, or the references that did not load.
    package var pickerError: String? {
        linkError ?? choice.referencesError
    }

    /// Links the purchase to the picked reference, which replaces its type, set and name. Returns
    /// whether it was linked, so the picker can close.
    package func linkSelectedReference() async -> Bool {
        guard let selectedReference = choice.selectedReference else { return false }
        isLinking = true
        linkError = nil
        defer { isLinking = false }
        do {
            purchase = try await api.update_purchase(
                path: .init(id: purchase.id),
                body: .json(.init(product_reference_id: selectedReference.id))
            ).ok.body.json
        } catch {
            linkError = APIError.read(error).message
            return false
        }
        await load()
        return true
    }

    /// The value of the content: the cards without a trend price count for nothing.
    package var valueLabel: String? {
        detail.map { Price.euros(cents: Int($0.content_value_cents)) }
    }

    /// The value minus the price paid, in euros and in percent.
    package var profitabilityLabel: String? {
        detail.map {
            PurchaseCopy.profitability(cents: Int($0.profitability_cents), percent: $0.profitability_percent)
        }
    }

    /// How many cards are left out of the value; nil when none is.
    package var withoutTrendLabel: String? {
        detail.flatMap { PurchaseCopy.withoutTrend(Int($0.lines_without_trend)) }
    }
}
