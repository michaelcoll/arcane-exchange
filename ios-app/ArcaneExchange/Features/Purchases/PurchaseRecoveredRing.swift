import ArcaneExchangeCore
import SwiftUI

private let ringSize: CGFloat = 176

/// The profitability ring of an opened product: how much of the price paid its content gives
/// back. The ring fills up to the price; past it, an inner ring shows the gain.
struct PurchaseRecoveredRing: View {
    let ratio: Double
    let percentLabel: String
    let gainLabel: String

    private var isLoss: Bool {
        ratio < 1
    }

    private var tint: Color {
        isLoss ? Palette.down : .green
    }

    var body: some View {
        RingShell(
            caption: "récupéré",
            headline: Text(percentLabel).font(.title.bold().monospacedDigit()),
            gainLabel: gainLabel,
            tint: tint,
            accessibilityLabel: "\(percentLabel) du prix récupéré, \(gainLabel)"
        ) {
            Circle().stroke(.quaternary, lineWidth: 12)
            Circle()
                .trim(from: 0, to: min(ratio, 1))
                .stroke(isLoss ? Palette.down : Palette.primary, style: StrokeStyle(lineWidth: 12, lineCap: .round))
                .rotationEffect(.degrees(-90))
            if ratio > 1 {
                Circle()
                    .trim(from: 0, to: min(ratio - 1, 1))
                    .stroke(Color.green, style: StrokeStyle(lineWidth: 6, lineCap: .round))
                    .rotationEffect(.degrees(-90))
                    .padding(14)
            }
        }
    }
}

/// The ring of an offered product: full, since its whole content is a gain.
struct PurchaseOfferedRing: View {
    let gainLabel: String
    let accessibilityLabel: String

    var body: some View {
        RingShell(
            caption: "produit",
            headline: Text("Offert").font(.title2.bold()),
            gainLabel: gainLabel,
            tint: .green,
            accessibilityLabel: accessibilityLabel
        ) {
            Circle().stroke(Color.green, lineWidth: 12)
        }
    }
}

/// What both rings share: the circles around a caption, a headline and the gain in euros.
private struct RingShell<Circles: View>: View {
    let caption: String
    let headline: Text
    let gainLabel: String
    /// The color of the headline and of the gain.
    let tint: Color
    let accessibilityLabel: String
    @ViewBuilder let circles: Circles

    var body: some View {
        ZStack {
            circles
            VStack(spacing: 2) {
                Text(caption)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                headline
                    .foregroundStyle(tint)
                Text(gainLabel)
                    .font(.caption.weight(.semibold).monospacedDigit())
                    .foregroundStyle(tint)
            }
        }
        .frame(width: ringSize, height: ringSize)
        .padding(6)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(accessibilityLabel)
    }
}

#Preview("Payé") {
    VStack {
        PurchaseRecoveredRing(ratio: 0.62, percentLabel: "62 %", gainLabel: "−2,50 €")
        PurchaseRecoveredRing(ratio: 1.4, percentLabel: "140 %", gainLabel: "+6 €")
    }
}

#Preview("Offert") {
    PurchaseOfferedRing(gainLabel: "+12,30 €", accessibilityLabel: "Offert, gain de 12,30 €")
}
