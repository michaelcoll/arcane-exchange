import ArcaneExchangeCore
import SwiftUI

/// The image of the product, its name, and what was paid.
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
            Text(PurchaseCopy.title(of: purchase))
                .font(.title3.weight(.semibold))
                .multilineTextAlignment(.center)
            Text(paidLabel)
                .font(.footnote.monospacedDigit())
                .foregroundStyle(.secondary)
        }
        .padding(.top, 8)
    }
}

/// "Encore scellé", with its Sealed value and profitability when it has them.
struct PurchaseClosedBanner: View {
    let sealedValue: String?
    let profitability: String?
    let profitabilityBasis: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Label("Encore scellé", systemImage: "lock.fill")
                .font(.subheadline.weight(.semibold))
            Text("Ouvre le produit et scanne ses cartes : la rentabilité se calcule au fil du scan.")
                .font(.footnote)
                .foregroundStyle(.secondary)
            if let sealedValue {
                LabeledContent("Valeur du scellé", value: sealedValue)
            }
            if let profitability {
                LabeledContent("Rentabilité", value: profitability)
                if let profitabilityBasis {
                    Text(profitabilityBasis)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
            }
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .tintSecondary(in: RoundedRectangle(cornerRadius: 14, style: .continuous))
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

#Preview("Encore scellé") {
    VStack(spacing: 16) {
        PurchaseClosedBanner(
            sealedValue: "6,19 €",
            profitability: "+1,20 € (+24,1 %)",
            profitabilityBasis: "Calculée sur la valeur du scellé"
        )
        PurchaseClosedBanner(sealedValue: nil, profitability: nil, profitabilityBasis: nil)
    }
    .padding()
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
