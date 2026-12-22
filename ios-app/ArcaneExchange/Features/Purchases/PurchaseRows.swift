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

/// The "Encore scellé" card: the price paid and the profitability on the Sealed value when
/// there is one, or that the product was offered.
struct PurchaseClosedRow: View {
    let purchase: Purchase

    var body: some View {
        HStack(spacing: 12) {
            PurchaseRowImage(purchase: purchase)
            VStack(alignment: .leading, spacing: 2) {
                Text(PurchaseCopy.listTitle(of: purchase))
                    .font(.subheadline.weight(.semibold))
                HStack(spacing: 6) {
                    Text(PurchaseCopy.closedSubtitle(of: purchase))
                    if let percent = purchase.profitability_percent {
                        Text(PurchaseCopy.signedPercent(percent))
                            .foregroundStyle(gainColor(percent))
                    }
                }
                .font(.caption)
                .foregroundStyle(.secondary)
            }
        }
    }
}

/// An opened product: what was paid, then the profitability over what its content is worth.
struct PurchaseOpenedRow: View {
    let purchase: Purchase

    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        HStack(spacing: 12) {
            PurchaseRowImage(purchase: purchase)
            // At accessibility sizes the value goes under the texts, which need the whole width.
            let layout = typeSize.isAccessibilitySize
                ? AnyLayout(VStackLayout(alignment: .leading, spacing: 4))
                : AnyLayout(HStackLayout(spacing: 12))
            layout {
                VStack(alignment: .leading, spacing: 2) {
                    Text(PurchaseCopy.listTitle(of: purchase))
                    Text(PurchaseCopy.openedSubtitle(of: purchase))
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                VStack(alignment: typeSize.isAccessibilitySize ? .leading : .trailing, spacing: 3) {
                    switch PurchaseCopy.openedPill(of: purchase) {
                    case .offered:
                        PurchaseOfferedPill()
                    case let .profitability(label, isLoss):
                        PurchaseProfitabilityPill(label: label, tint: isLoss ? Palette.down : .green)
                    case nil:
                        EmptyView()
                    }
                    Text(PurchaseCopy.openedValue(of: purchase))
                        .font(.caption.monospacedDigit())
                        .foregroundStyle(.secondary)
                }
                .fixedSize()
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(PurchaseCopy.openedAccessibilityLabel(of: purchase))
    }
}

private struct PurchaseProfitabilityPill: View {
    let label: String
    let tint: Color

    var body: some View {
        Text(label)
            .font(.caption.weight(.semibold).monospacedDigit())
            .foregroundStyle(tint)
            .modifier(PillShape(tint: tint))
    }
}

/// What an offered product shows instead of a percentage: it has none.
private struct PurchaseOfferedPill: View {
    var body: some View {
        HStack(spacing: 4) {
            Image(systemName: "gift")
            Text("Offert")
        }
        .font(.caption.weight(.semibold))
        .foregroundStyle(Palette.primaryInk)
        .modifier(PillShape(tint: Palette.primary))
    }
}

private struct PillShape: ViewModifier {
    let tint: Color

    func body(content: Content) -> some View {
        content
            .padding(.horizontal, 8)
            .padding(.vertical, 3)
            .background(tint.opacity(0.12), in: Capsule())
            .overlay { Capsule().strokeBorder(tint.opacity(0.34)) }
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
        PurchaseClosedRow(purchase: .previewClosedValued)
        PurchaseClosedRow(purchase: .previewClosedWithoutValue)
        PurchaseClosedRow(purchase: .previewClosedOffered)
    }
}

#Preview("Produits ouverts") {
    List {
        Section {
            PurchaseOpenedRow(purchase: .previewOpenedGain)
            PurchaseOpenedRow(purchase: .previewOpenedWithoutValue)
            PurchaseOpenedRow(purchase: .previewOpenedOffered)
            PurchaseOpenedRow(purchase: .previewOpenedOfferedWithoutValue)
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

#Preview("Produits ouverts, grande taille") {
    List {
        PurchaseOpenedRow(purchase: .previewOpenedGain)
        PurchaseOpenedRow(purchase: .previewOpenedLoss)
        PurchaseOpenedRow(purchase: .previewOpenedOffered)
    }
    .dynamicTypeSize(.accessibility3)
}
