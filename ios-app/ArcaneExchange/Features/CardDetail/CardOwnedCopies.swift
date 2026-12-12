import ArcaneExchangeCore
import SwiftUI

/// What the user owns of this card: how many, what they paid, and how the trend has moved
/// since. Shown only when the card is in their collection, in either finish.
struct CardOwnedCopies: View {
    /// The figures of the displayed finish; `nil` when the player only has the other one.
    let figures: OwnedCopiesFigures?
    let trendCents: Int?
    let entries: CollectionEntriesViewModel
    /// Called with the entry the player taps: the card screen presents the sheet, because this
    /// block disappears with the last copy.
    let onEdit: (CollectionEntryDetail) -> Void

    var body: some View {
        CardDetailGroup(header: "Dans ma collection") {
            if let figures {
                CardDetailRow("Exemplaires") { Text("×\(figures.quantity)") }
                if let purchase = figures.purchaseCents {
                    Divider()
                    CardDetailRow("Prix d'achat") { Text(Price.euros(cents: purchase)) }
                }
                if let purchase = figures.purchaseCents, let spread = figures.spread, let trendCents {
                    Divider()
                    CardDetailRow("Écart depuis l'achat") {
                        Text(spreadText(to: trendCents, purchase: purchase, spread: spread))
                            .foregroundStyle(spread.kind == .loss ? Palette.down : Palette.primary)
                    }
                }
            }
            ForEach(Array(entries.entries.enumerated()), id: \.element.id) { index, detail in
                if figures != nil || index > 0 {
                    Divider()
                }
                Button { onEdit(detail) } label: {
                    CardDetailRow(OwnedEntryLabel.text(for: detail)) {
                        HStack(spacing: 6) {
                            if let price = OwnedEntryLabel.price(for: detail) {
                                Text(price).foregroundStyle(.secondary)
                            }
                            Text("×\(detail.quantity)")
                            Image(systemName: "chevron.right").font(.caption2).foregroundStyle(.tertiary)
                        }
                    }
                }
                .buttonStyle(.plain)
            }
        }
    }

    private func spreadText(to trend: Int, purchase: Int, spread: PurchaseSpread) -> String {
        let delta = trend - purchase
        let sign = delta >= 0 ? "+" : "−"
        return "\(sign)\(Price.euros(cents: abs(delta))) · \(abs(spread.percent)) %"
    }
}

extension CollectionEntryDetail: @retroactive Identifiable {}

#Preview {
    CardOwnedCopies(
        figures: OwnedCopiesFigures(entries: [.preview], foil: false, trendCents: 1240),
        trendCents: 1240,
        entries: CollectionEntriesViewModel(card: .preview, api: APIClientFactory.preview),
        onEdit: { _ in }
    )
    .padding()
}
