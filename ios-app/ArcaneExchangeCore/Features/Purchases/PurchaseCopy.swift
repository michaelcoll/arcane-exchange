import APIClient
import Foundation

package typealias Purchase = Components.Schemas.PurchaseResponse
package typealias SealedProductType = Components.Schemas.SealedProductTypeParam
package typealias ProductReference = Components.Schemas.ProductReferenceResponse

package extension Purchase {
    var isOffered: Bool {
        amount_cents == 0
    }
}

/// The picture a sealed product shows when it has no image: the pictogram of its type, with its
/// set's symbol over it. Kept off the `View`, which is `@MainActor` (ADR-0021).
package enum SealedProductPictogram {
    /// The SF Symbol of a type.
    package static func symbolName(for type: SealedProductType) -> String {
        switch type {
        case .BOOSTER: "bag"
        case .DISPLAY: "shippingbox"
        case .BUNDLE: "gift"
        case .PRERELEASE_PACK: "flag"
        case .PRECONSTRUCTED_DECK: "rectangle.stack"
        }
    }
}

/// What the pill of an opened row shows.
package enum OpenedPill: Equatable {
    case offered
    case profitability(label: String, isLoss: Bool)
}

/// The words of a purchase row, kept off the `View`: it is `@MainActor`, and tests call this.
package enum PurchaseCopy {
    package static func label(for type: SealedProductType) -> String {
        switch type {
        case .BOOSTER: "Booster"
        case .DISPLAY: "Display"
        case .BUNDLE: "Bundle"
        case .PRERELEASE_PACK: "Pack d'avant-première"
        case .PRECONSTRUCTED_DECK: "Deck préconstruit"
        }
    }

    /// "Type · Set", what a sealed product without a name is called.
    private static func kind(of purchase: Purchase) -> String {
        [purchase.product_type.map(label(for:)), purchase.set?.name]
            .compactMap(\.self)
            .joined(separator: " · ")
    }

    package static func set(of purchase: Purchase) -> SetInfo? {
        purchase.set ?? purchase.card?.set
    }

    package static func title(of purchase: Purchase) -> String {
        purchase.card?.name ?? purchase.name ?? kind(of: purchase)
    }

    /// What a row of the purchase list is called: the label of the type, or the name of a
    /// preconstructed deck.
    package static func listTitle(of purchase: Purchase) -> String {
        guard let type = purchase.product_type else { return title(of: purchase) }
        if type == .PRECONSTRUCTED_DECK, let name = purchase.name {
            return name
        }
        return label(for: type)
    }

    /// How a sealed product reads in a list to pick from: its name, else "Type · Set", then its
    /// date.
    package static func choice(of purchase: Purchase) -> String {
        "\(title(of: purchase)) · \(PurchaseDate.display(purchase.purchased_on))"
    }

    /// An amount of euros, signed: "+5 €", "−1 €".
    package static func signedEuros(cents: Int) -> String {
        "\(sign(of: cents))\(Price.euros(cents: abs(cents)))"
    }

    /// "acheté 15,50 € · 13 nov. 2026", or "offert · 13 nov. 2026": what the header of a purchase
    /// says under its name.
    package static func paid(_ purchase: Purchase) -> String {
        let price = purchase.isOffered
            ? "offert"
            : "acheté \(Price.euros(cents: Int(purchase.amount_cents)))"
        return "\(price) · \(PurchaseDate.display(purchase.purchased_on))"
    }

    /// "Encore scellé · 15,50 €", or "Encore scellé · offert": what a closed product says under its
    /// name in the list.
    package static func closedSubtitle(of purchase: Purchase) -> String {
        let price = purchase.isOffered ? "offert" : Price.euros(cents: Int(purchase.amount_cents))
        return "Encore scellé · \(price)"
    }

    /// The pill of an opened row. Nil for a paid product without profitability.
    package static func openedPill(of purchase: Purchase) -> OpenedPill? {
        if purchase.isOffered {
            return .offered
        }
        return purchase.profitability_percent.map {
            .profitability(label: signedPercent($0), isLoss: $0 < 0)
        }
    }

    /// "1 carte", "12 cartes".
    package static func cards(_ count: Int) -> String {
        count > 1 ? "\(count) cartes" : "\(count) carte"
    }

    /// "1 exemplaire", "3 exemplaires".
    package static func copies(_ count: Int) -> String {
        count > 1 ? "\(count) exemplaires" : "\(count) exemplaire"
    }

    /// "Aucune référence", "1 référence", "12 références".
    package static func references(_ count: Int) -> String {
        switch count {
        case ...0: "Aucune référence"
        case 1: "1 référence"
        default: "\(count) références"
        }
    }

    /// "27 oct. • 14 cartes • payé 5,90 €": what an opened product says under its name in the list,
    /// without the price on an offered one. No year: the month header gives it.
    package static func openedSubtitle(of purchase: Purchase) -> String {
        openedDetails(of: purchase).joined(separator: " • ")
    }

    /// What the content of an opened product is worth today; "—" without profitability.
    package static func openedValue(of purchase: Purchase) -> String {
        contentCents(of: purchase).map(Price.euros(cents:)) ?? "—"
    }

    /// An opened row read in one go: unlike the screen, it names the profitability and the value.
    /// On an offered product, the whole value is a gain.
    package static func openedAccessibilityLabel(of purchase: Purchase) -> String {
        var parts = [listTitle(of: purchase)] + openedDetails(of: purchase)
        if purchase.isOffered {
            parts.append("offert")
        }
        if let percent = purchase.profitability_percent {
            parts.append("rentabilité \(signedPercent(percent))")
        }
        let value = purchase.isOffered ? "gain de" : "valeur"
        parts.append(contentCents(of: purchase) == nil ? "valeur inconnue" : "\(value) \(openedValue(of: purchase))")
        return parts.joined(separator: ", ")
    }

    private static func openedDetails(of purchase: Purchase) -> [String] {
        var details = [
            PurchaseDate.dayAndMonth(purchase.purchased_on),
            cards(Int(purchase.cards_count ?? 0))
        ]
        if !purchase.isOffered {
            details.append("payé \(Price.euros(cents: Int(purchase.amount_cents)))")
        }
        return details
    }

    private static func contentCents(of purchase: Purchase) -> Int? {
        purchase.profitability_cents.map { Int(purchase.amount_cents) + Int($0) }
    }

    /// A percentage, signed: "+12 %", "−8 %".
    package static func signedPercent(_ percent: Double) -> String {
        let rounded = Int(percent.rounded())
        return "\(sign(of: rounded))\(abs(rounded)) %"
    }

    /// "2 cartes sans prix de tendance, exclues de la valeur"; nil when none is left out.
    package static func withoutTrend(_ count: Int) -> String? {
        switch count {
        case ...0: nil
        case 1: "1 carte sans prix de tendance, exclue de la valeur"
        default: "\(count) cartes sans prix de tendance, exclues de la valeur"
        }
    }

    /// A real minus sign, like the web client; a plus only on a gain, nothing on zero.
    private static func sign(of value: Int) -> String {
        value < 0 ? "−" : (value > 0 ? "+" : "")
    }
}

/// The day of a purchase: `YYYY-MM-DD` on the wire, in the device's calendar (the app is only
/// used in France, so no time zone gymnastics).
package enum PurchaseDate {
    private static func formatter() -> DateFormatter {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.timeZone = .current
        formatter.dateFormat = "yyyy-MM-dd"
        return formatter
    }

    package static func string(from date: Date) -> String {
        formatter().string(from: date)
    }

    package static func date(from string: String) -> Date? {
        formatter().date(from: string)
    }

    /// "novembre 2026" for `2026-11`; the raw value when it is not a month.
    package static func monthTitle(_ month: String) -> String {
        guard let date = date(from: "\(month)-01") else { return month }
        return date.formatted(
            Date.FormatStyle(locale: Locale(identifier: "fr_FR")).month(.wide).year()
        )
    }

    /// "13 nov."; the raw value when it is not a date.
    package static func dayAndMonth(_ string: String) -> String {
        guard let date = date(from: string) else { return string }
        return date.formatted(
            Date.FormatStyle(locale: Locale(identifier: "fr_FR")).day().month(.abbreviated)
        )
    }

    /// "13 nov. 2026"; the raw value when it is not a date.
    package static func display(_ string: String) -> String {
        guard let date = date(from: string) else { return string }
        return date.formatted(
            Date.FormatStyle(date: .abbreviated, time: .omitted, locale: Locale(identifier: "fr_FR"))
        )
    }
}

/// An amount in euros as the player types it, read as cents.
package enum EuroInput {
    /// "49,99", "49.99" and "50" read as 4999 and 5000 cents. Nil when it is not an amount, is not
    /// strictly positive, or has more than two decimals.
    package static func cents(from text: String) -> Int? {
        nonNegativeCents(from: text).flatMap { $0 > 0 ? $0 : nil }
    }

    /// Like `cents(from:)` for the price of a sealed product, which may have been offered: empty or
    /// zero reads as 0.
    package static func sealedProductCents(from text: String) -> Int? {
        text.trimmingCharacters(in: .whitespaces).isEmpty ? 0 : nonNegativeCents(from: text)
    }

    private static func nonNegativeCents(from text: String) -> Int? {
        let normalized = text.trimmingCharacters(in: .whitespaces).replacingOccurrences(of: ",", with: ".")
        guard normalized.wholeMatch(of: /\d+(\.\d+)?/) != nil,
              let euros = Decimal(string: normalized, locale: Locale(identifier: "en_US_POSIX"))
        else {
            return nil
        }
        let cents = euros * 100
        guard cents == cents.rounded(), cents <= Decimal(Int32.max) else { return nil }
        return NSDecimalNumber(decimal: cents).intValue
    }

    /// 4999 as "49,99", 5000 as "50": what the field shows when a purchase is edited. With
    /// `fixedDecimals`, 5000 is "50,00".
    package static func text(cents: Int, fixedDecimals: Bool = false) -> String {
        (Decimal(cents) / 100).formatted(
            .number.precision(.fractionLength(fixedDecimals ? 2 ... 2 : 0 ... 2))
                .grouping(.never).locale(Locale(identifier: "fr_FR"))
        )
    }
}

private extension Decimal {
    func rounded() -> Decimal {
        var value = self
        var result = Decimal()
        NSDecimalRound(&result, &value, 0, .plain)
        return result
    }
}
