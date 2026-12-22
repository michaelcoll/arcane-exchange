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

    /// The purchase the screen was opened on, shown until the detail is loaded; then the one the
    /// API returned, which an edit may have changed.
    package private(set) var purchase: Purchase
    package private(set) var detail: PurchaseDetail?
    /// Set when the load failed. French message, ready to show.
    package private(set) var loadError: String?

    package init(purchase: Purchase, api: any APIProtocol) {
        self.purchase = purchase
        self.api = api
    }

    package var hasLoaded: Bool {
        detail != nil
    }

    package func load() async {
        let previousError = loadError
        loadError = nil
        do {
            let loaded = try await api.get_purchase(path: .init(id: purchase.id)).ok.body.json
            detail = loaded
            purchase = loaded.purchase
        } catch where APIError.isCancellation(error) {
            // A cancelled load: the screen stays as it was, its error included.
            loadError = previousError
        } catch {
            detail = nil
            loadError = APIError.read(error).message
        }
    }

    /// Whether the "Scanner" button shows: a sealed product whose detail is loaded.
    package var showsScanButton: Bool {
        purchase.kind == .sealed_product && hasLoaded
    }

    /// The value of the content, once a card is attached: the cards without a trend price count
    /// for nothing.
    package var valueLabel: String? {
        guard let detail, !detail.content.isEmpty else { return nil }
        return Price.euros(cents: Int(detail.content_value_cents))
    }

    /// "acheté X € · date", under the name of the product.
    package var paidLabel: String {
        PurchaseCopy.paid(purchase)
    }

    /// Whether a card is attached to the product.
    package var isOpened: Bool {
        detail.map { !$0.content.isEmpty } ?? false
    }

    /// The value of the content over the price paid; nil on a closed product, an offered one, or when
    /// the value of the content is unknown.
    package var recoveredRatio: Double? {
        guard let detail = valuedContent, !purchase.isOffered else { return nil }
        return Double(detail.content_value_cents) / Double(purchase.amount_cents)
    }

    /// The detail of an opened product whose content has a known value. The API says it is unknown
    /// by giving no profitability: `content_value_cents` is then 0, not a loss.
    private var valuedContent: PurchaseDetail? {
        guard isOpened, detail?.profitability_cents != nil else { return nil }
        return detail
    }

    /// "87 %", what the ring says it recovered.
    package var recoveredPercentLabel: String? {
        recoveredRatio.map { "\(Int(($0 * 100).rounded())) %" }
    }

    /// The value of the content minus the price paid, in cents; negative on a loss. Nil like the
    /// ratio, except on an offered product.
    package var recoveredGainCents: Int? {
        guard let detail = valuedContent else { return nil }
        return Int(detail.content_value_cents) - Int(purchase.amount_cents)
    }

    /// The gain signed: "+5 €".
    package var recoveredGainLabel: String? {
        recoveredGainCents.map { PurchaseCopy.signedEuros(cents: $0) }
    }

    /// What the full ring of an offered product says.
    package struct OfferedRing {
        /// "+12,30 €".
        package let gainLabel: String
        package let accessibilityLabel: String
    }

    /// Nil on a paid product, a closed one, or when the value of the content is unknown.
    package var offeredRing: OfferedRing? {
        guard purchase.isOffered, let cents = recoveredGainCents else { return nil }
        return OfferedRing(
            gainLabel: PurchaseCopy.signedEuros(cents: cents),
            accessibilityLabel: "Offert, gain de \(Price.euros(cents: cents))"
        )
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
