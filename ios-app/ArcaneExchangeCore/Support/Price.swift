import Foundation

package enum Price {
    /// Formats a price stored in cents the way the web client does (`utils/format-price.ts`):
    /// fr-FR euros, two decimals unless the amount is round: "5,90 €", "5 €".
    ///
    /// The locale is pinned rather than taken from the device: the whole UI is French and the
    /// backend only ever deals in euros, so a device set to another region should not end up
    /// reading "€31.00" next to "31 €" elsewhere in the product.
    package static func euros(cents: Int) -> String {
        (Decimal(cents) / 100).formatted(
            .currency(code: "EUR")
                .precision(.fractionLength(cents.isMultiple(of: 100) ? 0 : 2))
                .locale(Locale(identifier: "fr_FR"))
        )
    }

    /// Reads an amount the API sends in euros. Rounds: 0.29 × 100 is 28.999…, which truncation
    /// would turn into 28.
    package static func cents(euros: Double) -> Int {
        Int((euros * 100).rounded())
    }

    /// Like `euros(cents:)`, a dash when the price is unknown.
    package static func eurosOrDash(cents: Int?) -> String {
        cents.map { euros(cents: $0) } ?? "—"
    }
}

/// Compares what a card is worth today against what it was bought for.
///
/// Mirrors the web `utils/purchase-spread.ts`'s `computePurchaseSpread`: a swing under 3 % is noise, not a spread.
package struct PurchaseSpread: Equatable {
    package enum Kind: Equatable {
        case gain
        case loss
        case par
    }

    package let percent: Int
    package let kind: Kind

    package init?(purchaseCents: Int?, trendCents: Int?) {
        guard let purchase = purchaseCents, purchase > 0, let trend = trendCents else { return nil }
        let percent = Int(((Double(trend) - Double(purchase)) / Double(purchase) * 100).rounded())
        self.percent = percent
        kind = percent >= 3 ? .gain : (percent <= -3 ? .loss : .par)
    }

    /// Signed percentage, using a real minus sign like the web client.
    package var label: String {
        percent <= 0 ? "−\(abs(percent))%" : "+\(percent)%"
    }
}
