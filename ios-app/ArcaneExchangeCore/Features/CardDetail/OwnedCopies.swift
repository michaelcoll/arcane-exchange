/// One line of "Dans ma collection": a Collection entry (language, finish, binder) with what the
/// player paid for one copy, the trend of its finish and the spread since the purchase. Every
/// amount is for one copy, whatever the quantity. A missing figure is left out, never shown as
/// `0 €` or a dash (PDR-0009): without a purchase price there is the trend alone, without a
/// trend what was paid alone.
package struct OwnedEntryRow: Equatable, Identifiable {
    /// The spread since the purchase, signed, and how to colour it.
    package struct Spread: Equatable {
        package let cents: Int
        package let kind: PurchaseSpread.Kind

        /// In euros, with its sign: "+3,90 €", "−5,00 €".
        package var text: String {
            "\(cents >= 0 ? "+" : "−")\(Price.euros(cents: abs(cents)))"
        }
    }

    package let entry: CollectionEntryDetail
    package let trend: String?
    package let spread: Spread?

    package var id: String { entry.id }
    package var quantity: String { "×\(entry.quantity)" }
    package var binder: String { entry.binder?.name ?? BinderCopy.noBinder }
    package var isFoil: Bool { entry.foil }
    package var language: String { entry.language_code.uppercased() }
    /// "payé 24,10 €"; `nil` when the entry has no purchase price.
    package let paid: String?

    /// A trend of 0 is the API's way to say it does not know it: like `nil`, it leaves the row
    /// without trend or spread.
    package init(entry: CollectionEntryDetail, trendCents: Int?) {
        self.entry = entry
        let trendCents = trendCents.flatMap { $0 > 0 ? $0 : nil }
        let purchase = entry.purchase_price.map(Int.init)
        paid = purchase.map { "payé \(Price.euros(cents: $0))" }
        trend = trendCents.map { Price.euros(cents: $0) }
        spread = purchase.flatMap { purchase in
            trendCents.flatMap { trend in
                PurchaseSpread(purchaseCents: purchase, trendCents: trend).map {
                    Spread(cents: trend - purchase, kind: $0.kind)
                }
            }
        }
    }

    /// The whole row for VoiceOver, which reads it as one button.
    package var accessibilityLabel: String {
        var parts = [entry.quantity == 1 ? "1 exemplaire" : "\(entry.quantity) exemplaires", binder]
        if isFoil {
            parts.append("Foil")
        }
        parts.append("langue \(language)")
        if let paid {
            parts.append(paid)
        }
        if let trend {
            parts.append("tendance \(trend)")
        }
        if let spread {
            let amount = Price.euros(cents: abs(spread.cents))
            switch spread.kind {
            case .gain: parts.append("gain de \(amount)")
            case .loss: parts.append("perte de \(amount)")
            case .par: parts.append("écart stable, \(spread.text)")
            }
        }
        return parts.joined(separator: ", ")
    }
}
