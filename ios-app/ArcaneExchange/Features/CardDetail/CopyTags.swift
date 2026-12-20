import SwiftUI

/// The tag of a foil finish (`.copy-tag.foil` in the mockup): a small portrait card with a fixed
/// iridescent gradient and a dark four-pointed star, no visible text. Shared by every section that
/// signals a finish; VoiceOver reads "Foil".
struct FoilTag: View {
    private static let shape = RoundedRectangle(cornerRadius: 3, style: .continuous)

    /// The web's hexadecimal tints, so both clients show the same tag.
    private static func tint(_ red: Double, _ green: Double, _ blue: Double) -> Color {
        Color(red: red / 255, green: green / 255, blue: blue / 255)
    }

    var body: some View {
        Self.shape
            .fill(LinearGradient(
                stops: [
                    .init(color: Self.tint(0xF2, 0xC5, 0x5C), location: 0),
                    .init(color: Self.tint(0xFF, 0x9F, 0xB1), location: 0.3),
                    .init(color: Self.tint(0xCD, 0xBD, 0xFF), location: 0.55),
                    .init(color: Self.tint(0x7E, 0xE0, 0xC3), location: 0.8),
                    .init(color: Self.tint(0xF2, 0xC5, 0x5C), location: 1)
                ],
                startPoint: .topLeading,
                endPoint: .bottomTrailing
            ))
            .overlay {
                LinearGradient(
                    stops: [
                        .init(color: .clear, location: 0.35),
                        .init(color: .white.opacity(0.55), location: 0.48),
                        .init(color: .clear, location: 0.62)
                    ],
                    startPoint: .topLeading,
                    endPoint: .bottomTrailing
                )
                .clipShape(Self.shape)
            }
            .overlay {
                FourPointedStar()
                    .fill(Self.tint(0x1A, 0x14, 0x08))
                    .frame(width: 8, height: 8)
            }
            .overlay {
                Self.shape.strokeBorder(.tertiary)
            }
            .frame(width: 12, height: 16)
            .accessibilityElement()
            .accessibilityLabel("Foil")
    }
}

private struct FourPointedStar: Shape {
    func path(in rect: CGRect) -> Path {
        let centre = CGPoint(x: rect.midX, y: rect.midY)
        let inner = rect.width * 0.14
        var path = Path()
        // Tips at the four sides, pinched toward the centre between them.
        let tips = [
            CGPoint(x: centre.x, y: rect.minY), CGPoint(x: rect.maxX, y: centre.y),
            CGPoint(x: centre.x, y: rect.maxY), CGPoint(x: rect.minX, y: centre.y)
        ]
        let pinches = [
            CGPoint(x: centre.x + inner, y: centre.y - inner), CGPoint(x: centre.x + inner, y: centre.y + inner),
            CGPoint(x: centre.x - inner, y: centre.y + inner), CGPoint(x: centre.x - inner, y: centre.y - inner)
        ]
        path.move(to: tips[0])
        for index in 0 ..< 4 {
            path.addQuadCurve(to: tips[(index + 1) % 4], control: pinches[index])
        }
        path.closeSubpath()
        return path
    }
}

/// The language of a copy or an offer, in capitals and monospaced, outlined.
struct LanguageTag: View {
    let code: String

    var body: some View {
        Text(code.uppercased())
            .font(.caption2.weight(.bold).monospaced())
            .foregroundStyle(.secondary)
            .padding(.horizontal, 7)
            .frame(minHeight: 20)
            .overlay {
                RoundedRectangle(cornerRadius: 6, style: .continuous).strokeBorder(.tertiary)
            }
            .fixedSize()
    }
}

#Preview("Tags") {
    HStack(spacing: 6) {
        FoilTag()
        LanguageTag(code: "fr")
        LanguageTag(code: "EN")
    }
    .padding()
}
