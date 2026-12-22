import ArcaneExchangeCore
import SwiftUI

/// The mockup's aurora (`ios.css`, `.ios::before`): two faint accent glows at the top of the
/// screen, dark mode only. Draw it behind the content, so that it stays put while that scrolls.
struct AuroraBackground: View {
    @Environment(\.colorScheme) private var colorScheme

    var body: some View {
        GeometryReader { screen in
            if colorScheme == .dark {
                glow(Palette.primary.opacity(0.14), radiusX: 700, radiusY: 420, fadeOut: 0.70)
                    .position(x: screen.size.width * 0.82, y: screen.size.height * -0.06)
                glow(Palette.secondary.opacity(0.11), radiusX: 620, radiusY: 380, fadeOut: 0.72)
                    .position(x: screen.size.width * 0.08, y: screen.size.height * 0.04)
            }
        }
        // The glows are wider than the screen: unclipped, they could spill over it during a push.
        .clipped()
        .ignoresSafeArea()
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }

    /// - Parameter fadeOut: share of the radius at which the glow has faded out.
    private func glow(_ color: Color, radiusX: CGFloat, radiusY: CGFloat, fadeOut: CGFloat) -> some View {
        EllipticalGradient(
            colors: [color, color.opacity(0)],
            center: .center,
            startRadiusFraction: 0,
            // Half the frame is the full radius.
            endRadiusFraction: fadeOut / 2
        )
        .frame(width: radiusX * 2, height: radiusY * 2)
    }
}
