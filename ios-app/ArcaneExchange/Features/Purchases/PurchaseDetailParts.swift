import ArcaneExchangeCore
import SwiftUI

/// The image of the product, its set, and what was paid.
struct PurchaseDetailHeader: View {
    let purchase: Purchase
    let paidLabel: String

    var body: some View {
        VStack(spacing: 6) {
            if let type = purchase.product_type, let set = purchase.set {
                SealedProductImageView(
                    imagePath: purchase.image_url,
                    type: type,
                    setCode: set.code,
                    size: 150
                )
            }
            if let set = purchase.set {
                HStack(spacing: 5) {
                    SetSymbol(setCode: set.code, size: 13)
                    Text(set.name)
                        .font(.system(size: 12.5).monospaced())
                }
                .foregroundStyle(.secondary)
                .lineLimit(1)
            }
            Text(paidLabel)
                .font(.footnote.monospacedDigit())
                .foregroundStyle(.secondary)
        }
        .padding(.top, 8)
    }
}

/// The header of a section of cards: its title and what it adds up to.
struct PurchaseSectionHeader<Title: View>: View {
    let title: Title
    let trailing: String

    init(_ title: Title, trailing: String) {
        self.title = title
        self.trailing = trailing
    }

    var body: some View {
        HStack {
            title
            Spacer()
            Text(trailing).monospacedDigit()
        }
        .font(.footnote.weight(.semibold))
        .textCase(.uppercase)
        .foregroundStyle(.secondary)
    }
}

#Preview("En-tête") {
    PurchaseDetailHeader(
        purchase: .previewClosedValued,
        paidLabel: PurchaseCopy.paid(.previewClosedValued)
    )
}

#Preview("Sections de cartes") {
    ScrollView {
        VStack(alignment: .leading, spacing: 14) {
            PurchaseSectionHeader(Label("À protéger · 2", systemImage: "shield"), trailing: "20,60 €")
            PurchaseContentGrid(lines: Array(PurchaseContentLine.previewLines.prefix(2)))
            PurchaseSectionHeader(Label("Le reste · 6", systemImage: "square.stack"), trailing: "moins de 1 €")
                .padding(.top, 8)
            PurchaseContentGrid(lines: Array(PurchaseContentLine.previewLines.dropFirst(2)))
        }
        .padding()
    }
}
