import ArcaneExchangeCore
import SwiftUI

/// What the user owns of this card, one row per Collection entry (language, finish, binder): its
/// quantity, binder, tags, what was paid, the trend of its finish and the spread since. Shown only
/// when the card is in their collection, in either finish.
struct CardOwnedCopies: View {
    let rows: [OwnedEntryRow]
    /// Called with the entry the player taps: the card screen presents the sheet, because this
    /// block disappears with the last copy.
    let onEdit: (CollectionEntryDetail) -> Void

    var body: some View {
        CardDetailGroup(header: "Dans ma collection") {
            ForEach(Array(rows.enumerated()), id: \.element.id) { index, row in
                if index > 0 {
                    Divider()
                }
                Button { onEdit(row.entry) } label: {
                    OwnedEntryRowView(row: row)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(row.accessibilityLabel)
            }
        }
    }
}

private struct OwnedEntryRowView: View {
    let row: OwnedEntryRow

    var body: some View {
        HStack(spacing: 12) {
            quantity
            VStack(alignment: .leading, spacing: 5) {
                HStack(spacing: 6) {
                    Image(systemName: "square.stack")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .accessibilityHidden(true)
                    Text(row.binder)
                        .font(.subheadline.weight(.semibold))
                        .lineLimit(1)
                        .truncationMode(.tail)
                }
                WrappingHStack(spacing: 6, lineSpacing: 4) {
                    if row.isFoil {
                        foilTag
                    }
                    languageTag
                    if let paid = row.paid {
                        paidLabel(paid)
                    }
                }
            }
            Spacer(minLength: 8)
            VStack(alignment: .trailing, spacing: 3) {
                if let trend = row.trend {
                    Text(trend).font(.footnote.weight(.semibold))
                }
                if let spread = row.spread {
                    Text(spread.text)
                        .font(.caption)
                        .foregroundStyle(color(of: spread.kind))
                }
            }
            .monospacedDigit()
            .fixedSize(horizontal: true, vertical: false)
            .layoutPriority(1)
            Image(systemName: "chevron.right").font(.caption2).foregroundStyle(.tertiary)
        }
        .padding(.vertical, 12)
        .contentShape(Rectangle())
    }

    /// Wide enough for "×12" whatever the digits, so the columns stay aligned; "×255" grows it.
    private var quantity: some View {
        Text(row.quantity)
            .font(.footnote.weight(.bold))
            .monospacedDigit()
            .lineLimit(1)
            .fixedSize()
            .foregroundStyle(Palette.primary)
            .padding(.horizontal, 8)
            .frame(minWidth: 44, minHeight: 28)
            .background(Palette.primary.opacity(0.14), in: RoundedRectangle(cornerRadius: 9, style: .continuous))
            .overlay {
                RoundedRectangle(cornerRadius: 9, style: .continuous).strokeBorder(Palette.primary.opacity(0.35))
            }
    }

    private var foilTag: some View {
        Text("✦ Foil")
            .font(.caption2.weight(.bold))
            .padding(.horizontal, 7)
            .frame(minHeight: 20)
            .background(.quaternary, in: RoundedRectangle(cornerRadius: 6, style: .continuous))
            .fixedSize()
    }

    private var languageTag: some View {
        Text(row.language)
            .font(.caption2.weight(.bold).monospaced())
            .foregroundStyle(.secondary)
            .padding(.horizontal, 7)
            .frame(minHeight: 20)
            .overlay {
                RoundedRectangle(cornerRadius: 6, style: .continuous).strokeBorder(.tertiary)
            }
            .fixedSize()
    }

    private func paidLabel(_ paid: String) -> some View {
        Text(paid)
            .font(.caption.monospacedDigit())
            .foregroundStyle(.secondary)
            .lineLimit(1)
            .fixedSize()
    }

    private func color(of kind: PurchaseSpread.Kind) -> Color {
        switch kind {
        case .gain: .green
        case .loss: Palette.down
        case .par: .secondary
        }
    }
}

/// Lays its subviews out in a row and starts a new line when the next one no longer fits.
private struct WrappingHStack: Layout {
    let spacing: CGFloat
    let lineSpacing: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache _: inout ()) -> CGSize {
        arrange(in: proposal.width ?? .infinity, subviews).size
    }

    func placeSubviews(in bounds: CGRect, proposal _: ProposedViewSize, subviews: Subviews, cache _: inout ()) {
        let origins = arrange(in: bounds.width, subviews).origins
        for (subview, origin) in zip(subviews, origins) {
            subview.place(at: CGPoint(x: bounds.minX + origin.x, y: bounds.minY + origin.y), proposal: .unspecified)
        }
    }

    /// Each subview is centred vertically in its line.
    private func arrange(in width: CGFloat, _ subviews: Subviews) -> (origins: [CGPoint], size: CGSize) {
        var lines: [[(index: Int, size: CGSize)]] = [[]]
        var left: CGFloat = 0
        var usedWidth: CGFloat = 0
        for (index, subview) in subviews.enumerated() {
            let size = subview.sizeThatFits(.unspecified)
            if left > 0, left + size.width > width {
                lines.append([])
                left = 0
            }
            lines[lines.count - 1].append((index, size))
            left += size.width
            usedWidth = max(usedWidth, left)
            left += spacing
        }
        var origins = [CGPoint](repeating: .zero, count: subviews.count)
        var top: CGFloat = 0
        for line in lines {
            let lineHeight = line.map(\.size.height).max() ?? 0
            var left: CGFloat = 0
            for item in line {
                origins[item.index] = CGPoint(x: left, y: top + (lineHeight - item.size.height) / 2)
                left += item.size.width + spacing
            }
            top += lineHeight + lineSpacing
        }
        return (origins, CGSize(width: usedWidth, height: max(0, top - lineSpacing)))
    }
}

extension CollectionEntryDetail: @retroactive Identifiable {}

#Preview {
    CardOwnedCopies(
        rows: [
            OwnedEntryRow(entry: .preview, trendCents: 1240),
            OwnedEntryRow(entry: .preview, trendCents: nil)
        ],
        onEdit: { _ in }
    )
    .padding()
}
