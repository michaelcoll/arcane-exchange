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

    /// "Ouvrir et scanner" on a closed product, "Scanner d'autres cartes" on an opened one (a card
    /// is attached); nil for a single card purchase, or until the detail is loaded.
    package var scanActionLabel: String? {
        guard purchase.kind == .sealed_product, let detail else { return nil }
        return detail.content.isEmpty ? "Ouvrir et scanner" : "Scanner d'autres cartes"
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

    /// The value of the content, once a card is attached: the cards without a trend price count
    /// for nothing.
    package var valueLabel: String? {
        guard let detail, !detail.content.isEmpty else { return nil }
        return Price.euros(cents: Int(detail.content_value_cents))
    }

    /// The Sealed value of the product; nil without a product reference or a Cardmarket price.
    package var sealedValueLabel: String? {
        detail?.sealed_value_cents.map { Price.euros(cents: Int($0)) }
    }

    /// The value minus the price paid, in euros and in percent; nil for a closed product without
    /// Sealed value.
    package var profitabilityLabel: String? {
        guard let cents = detail?.profitability_cents, let percent = detail?.profitability_percent else {
            return nil
        }
        return PurchaseCopy.profitability(cents: Int(cents), percent: percent)
    }

    /// What the profitability is read on: the Sealed value or the content.
    package var profitabilityBasisLabel: String? {
        guard detail?.profitability_cents != nil else { return nil }
        return switch detail?.profitability_basis {
        case .sealed: "Calculée sur la valeur du scellé"
        case .content: "Calculée sur la valeur du contenu"
        case nil: nil
        }
    }

    /// How many cards are left out of the value; nil when none is.
    package var withoutTrendLabel: String? {
        detail.flatMap { PurchaseCopy.withoutTrend(Int($0.lines_without_trend)) }
    }
}
