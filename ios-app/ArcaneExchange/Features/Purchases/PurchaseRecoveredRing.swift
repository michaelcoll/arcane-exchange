import ArcaneExchangeCore
import SwiftUI

/// The profitability ring of an opened product: how much of the price paid its content gives
/// back. The ring fills up to the price; past it, an inner ring shows the gain.
struct PurchaseRecoveredRing: View {
    let ratio: Double
    let percentLabel: String
    let gainLabel: String

    private static let size: CGFloat = 176

    private var isLoss: Bool {
        ratio < 1
    }

    private var tint: Color {
        isLoss ? Palette.down : .green
    }

    var body: some View {
        ZStack {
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
            VStack(spacing: 2) {
                Text("récupéré")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                Text(percentLabel)
                    .font(.title.bold().monospacedDigit())
                    .foregroundStyle(tint)
                Text(gainLabel)
                    .font(.caption.weight(.semibold).monospacedDigit())
                    .foregroundStyle(tint)
            }
        }
        .frame(width: Self.size, height: Self.size)
        .padding(6)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(percentLabel) du prix récupéré, \(gainLabel)")
    }
}

#Preview {
    VStack {
        PurchaseRecoveredRing(ratio: 0.62, percentLabel: "62 %", gainLabel: "−2,50 €")
        PurchaseRecoveredRing(ratio: 1.4, percentLabel: "140 %", gainLabel: "+6 €")
    }
}
