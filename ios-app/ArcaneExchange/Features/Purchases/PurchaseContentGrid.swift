import ArcaneExchangeCore
import SwiftUI

/// The cards of an opened product as a grid of artwork with its price under: quantity on the
/// corner, the price colored and weighed by how much it is worth.
struct PurchaseContentGrid: View {
    let lines: [PurchaseContentLine]

    private let columns = Array(repeating: GridItem(.flexible(), spacing: 12), count: 2)

    var body: some View {
        LazyVGrid(columns: columns, spacing: 14) {
            ForEach(lines, id: \.self) { line in
                NavigationLink(value: CardDetailRoute(card: CardBaseInfo(line))) {
                    PurchaseContentTile(line: line)
                }
                .buttonStyle(.plain)
            }
        }
    }
}

private struct PurchaseContentTile: View {
    let line: PurchaseContentLine

    private static let cornerRadius: CGFloat = 6

    var body: some View {
        VStack(spacing: 6) {
            Color.clear
                .aspectRatio(5.0 / 7.0, contentMode: .fit)
                .overlay { CardImageView(url: CardArtwork.url(imagePath: line.image_url), foil: line.foil) }
                .clipShape(RoundedRectangle(cornerRadius: Self.cornerRadius, style: .continuous))
                .overlay {
                    RoundedRectangle(cornerRadius: Self.cornerRadius, style: .continuous)
                        .strokeBorder(.black.opacity(0.4))
                }
                .overlay(alignment: .bottomLeading) { quantityBadge }
            PurchasePriceTag(cents: line.trend_cents.map(Int.init))
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(
            "\(line.name), \(PurchaseCopy.copies(Int(line.quantity))), "
                + Price.eurosOrDash(cents: line.trend_cents.map(Int.init))
        )
    }

    @ViewBuilder private var quantityBadge: some View {
        if line.quantity > 1 {
            Text("×\(line.quantity)")
                .font(.caption2.weight(.semibold).monospacedDigit())
                .padding(.horizontal, 6)
                .padding(.vertical, 2)
                .background(.ultraThinMaterial, in: Capsule())
                .padding(4)
        }
    }
}

#Preview("Cartes mélangées") {
    ScrollView {
        PurchaseContentGrid(lines: PurchaseContentLine.previewLines)
            .padding()
    }
}

/// A card's trend price: dull under 1 €, then cyan to green to gold, bigger and bolder as it
/// goes up (`PriceHeat`); a dash without a trend.
private struct PurchasePriceTag: View {
    let cents: Int?

    private var heat: Double {
        PriceHeat.heat(cents: cents ?? 0)
    }

    var body: some View {
        Text(Price.eurosOrDash(cents: cents))
            .font(.system(size: 13 + heat * 3, weight: PriceHeat.weight(cents: cents)).monospacedDigit())
            .foregroundStyle(PriceHeat.color(cents: cents))
            .shadow(color: heat > 0.6 ? PriceHeat.gold.opacity(0.45) : .clear, radius: heat * 6)
    }
}
