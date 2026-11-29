import ArcaneExchangeCore
import SwiftUI

/// The image of a purchase in a row: its sealed product, or the symbol of its set.
struct PurchaseRowImage: View {
    let purchase: Purchase

    var body: some View {
        if let type = purchase.product_type, let set = purchase.set {
            SealedProductImageView(imagePath: purchase.image_url, type: type, setCode: set.code)
        } else if let set = PurchaseCopy.set(of: purchase) {
            SetSymbol(setCode: set.code)
                .foregroundStyle(.secondary)
        }
    }
}

/// Green for a gain, red for a loss.
private func gainColor(_ value: Double) -> Color {
    value < 0 ? Palette.down : .green
}

/// The "Encore scellé" card: the price paid, the profitability on the Sealed value when there
/// is one, a button to the detail and "Ouvrir", which scans with this product chosen.
struct PurchaseClosedRow: View {
    let purchase: Purchase
    let onShow: () -> Void
    let onOpen: () -> Void

    var body: some View {
        HStack(spacing: 12) {
            PurchaseRowImage(purchase: purchase)
            VStack(alignment: .leading, spacing: 2) {
                Text(PurchaseCopy.title(of: purchase))
                    .font(.subheadline.weight(.semibold))
                HStack(spacing: 6) {
                    Text("Encore scellé · \(Price.euros(cents: Int(purchase.amount_cents)))")
                    if let percent = purchase.profitability_percent {
                        Text(PurchaseCopy.signedPercent(percent))
                            .foregroundStyle(gainColor(percent))
                    }
                }
                .font(.caption)
                .foregroundStyle(.secondary)
            }
            Spacer()
            Button("Voir \(PurchaseCopy.title(of: purchase))", systemImage: "chevron.right", action: onShow)
                .labelStyle(.iconOnly)
                .buttonStyle(.borderless)
            Button("Ouvrir", systemImage: "viewfinder", action: onOpen)
        }
    }
}

/// An opened product: its title, its date and the profitability it ended on.
struct PurchaseOpenedRow: View {
    let purchase: Purchase

    var body: some View {
        HStack(spacing: 12) {
            PurchaseRowImage(purchase: purchase)
            VStack(alignment: .leading, spacing: 2) {
                Text(PurchaseCopy.title(of: purchase))
                Text(PurchaseCopy.openedSubtitle(of: purchase))
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            Spacer()
            if let percent = purchase.profitability_percent {
                Text(PurchaseCopy.signedPercent(percent))
                    .font(.caption.weight(.semibold).monospacedDigit())
                    .foregroundStyle(gainColor(percent))
            }
        }
    }
}

/// The header of a month: its title and the net gain of its products, in cents.
struct PurchaseMonthHeader: View {
    let title: String
    let netCents: Int

    var body: some View {
        HStack {
            Text(title)
            Spacer()
            Text(PurchaseCopy.signedEuros(cents: netCents))
                .foregroundStyle(gainColor(Double(netCents)))
        }
    }
}

#Preview("Encore scellé") {
    List {
        PurchaseClosedRow(purchase: .previewClosedValued, onShow: {}, onOpen: {})
        PurchaseClosedRow(purchase: .previewClosedWithoutValue, onShow: {}, onOpen: {})
    }
}

#Preview("Produits ouverts") {
    List {
        Section {
            PurchaseOpenedRow(purchase: .previewOpenedGain)
        } header: {
            PurchaseMonthHeader(title: "novembre 2026", netCents: 640)
        }
        Section {
            PurchaseOpenedRow(purchase: .previewOpenedLoss)
        } header: {
            PurchaseMonthHeader(title: "octobre 2026", netCents: -900)
        }
    }
}
