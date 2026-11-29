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

    /// "acheté X € · date", under the name of the product.
    package var paidLabel: String {
        PurchaseCopy.paid(purchase)
    }

    /// Whether a card is attached to the product.
    package var isOpened: Bool {
        detail.map { !$0.content.isEmpty } ?? false
    }

    /// The value of the content over the price paid; nil on a closed product or a free one.
    package var recoveredRatio: Double? {
        guard let detail, isOpened, purchase.amount_cents > 0 else { return nil }
        return Double(detail.content_value_cents) / Double(purchase.amount_cents)
    }

    /// "87 %", what the ring says it recovered.
    package var recoveredPercentLabel: String? {
        recoveredRatio.map { "\(Int(($0 * 100).rounded())) %" }
    }

    /// The value of the content minus the price paid, in cents; negative on a loss.
    package var recoveredGainCents: Int? {
        guard let detail, isOpened else { return nil }
        return Int(detail.content_value_cents) - Int(purchase.amount_cents)
    }

    /// The gain signed: "+5 €".
    package var recoveredGainLabel: String? {
        recoveredGainCents.map { PurchaseCopy.signedEuros(cents: $0) }
    }

    /// A card at this trend price or more is one the player puts in a sleeve: 1 €.
    package static let protectedThresholdCents = 100
    /// How many lines of the rest one tap on "Afficher plus" reveals.
    package static let restPageSize = 20

    private var restLinesShown = PurchaseDetailViewModel.restPageSize

    /// The cards at 1 € or more, the most valuable (trend × quantity) first.
    package var protectedLines: [PurchaseContentLine] {
        sortedByValue((detail?.content ?? []).filter { Self.isProtected($0) })
    }

    /// The cards under 1 € and those without a trend price, the most valuable first.
    package var restLines: [PurchaseContentLine] {
        sortedByValue((detail?.content ?? []).filter { !Self.isProtected($0) })
    }

    package var protectedQuantity: Int {
        Self.quantity(of: protectedLines)
    }

    package var protectedValueLabel: String {
        Price.euros(cents: Self.value(of: protectedLines))
    }

    package var restQuantity: Int {
        Self.quantity(of: restLines)
    }

    package var restValueLabel: String {
        Price.euros(cents: Self.value(of: restLines))
    }

    package var visibleRestLines: [PurchaseContentLine] {
        Array(restLines.prefix(restLinesShown))
    }

    /// The cards of the rest the page does not show yet.
    package var remainingRestQuantity: Int {
        Self.quantity(of: Array(restLines.dropFirst(restLinesShown)))
    }

    /// "Afficher plus · 3 cartes restantes"; nil when the rest is all shown.
    package var showMoreLabel: String? {
        let left = remainingRestQuantity
        guard left > 0 else { return nil }
        return "Afficher plus · \(PurchaseCopy.cards(left)) restante\(left > 1 ? "s" : "")"
    }

    package func showMoreRestLines() {
        restLinesShown += Self.restPageSize
    }

    private static func isProtected(_ line: PurchaseContentLine) -> Bool {
        (line.trend_cents.map(Int.init) ?? 0) >= protectedThresholdCents
    }

    private static func value(of line: PurchaseContentLine) -> Int {
        (line.trend_cents.map(Int.init) ?? 0) * Int(line.quantity)
    }

    private static func value(of lines: [PurchaseContentLine]) -> Int {
        lines.reduce(0) { $0 + value(of: $1) }
    }

    private static func quantity(of lines: [PurchaseContentLine]) -> Int {
        lines.reduce(0) { $0 + Int($1.quantity) }
    }

    /// Descending by value; ties keep the order of the API.
    private func sortedByValue(_ lines: [PurchaseContentLine]) -> [PurchaseContentLine] {
        lines.enumerated()
            .sorted { lhs, rhs in
                let (left, right) = (Self.value(of: lhs.element), Self.value(of: rhs.element))
                return left != right ? left > right : lhs.offset < rhs.offset
            }
            .map(\.element)
    }

    /// How many cards are left out of the value; nil when none is.
    package var withoutTrendLabel: String? {
        detail.flatMap { PurchaseCopy.withoutTrend(Int($0.lines_without_trend)) }
    }
}
