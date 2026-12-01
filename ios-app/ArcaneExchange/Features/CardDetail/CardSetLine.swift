import ArcaneExchangeCore
import SwiftUI

struct CardSetLine: View {
    let card: CardBaseInfo
    let setName: String
    let isSetKnown: Bool
    var size: CGFloat = 13

    var body: some View {
        HStack(spacing: 5) {
            Text(String(KeyruneGlyph.glyph(forSetCode: card.setCode)))
                .font(.custom("Keyrune", size: size))
                .foregroundStyle(isSetKnown ? RarityColor.tint(forRarityCode: card.rarityCode) : .secondary)
            Text("\(setName)")
                .font(.system(size: size - 0.5).monospaced())
                .foregroundStyle(.secondary)
            Text("·")
                .font(.system(size: size - 0.5).monospaced())
                .foregroundStyle(.tertiary)
            Text("#\(card.collectorNumber)")
                .font(.system(size: size - 0.5).monospaced())
                .foregroundStyle(.primary)
        }
        .lineLimit(1)
    }
}

#Preview {
    VStack(alignment: .leading, spacing: 12) {
        CardSetLine(
            card: .init(
                setCode: "SOA",
                collectorNumber: "243",
                languageCode: "fr",
                foil: true,
                name: "The Soul Stone",
                rarityCode: "R"
            ),
            setName: "Final Fantasy",
            isSetKnown: true
        )
        CardSetLine(
            card: .init(
                setCode: "UNK",
                collectorNumber: "17",
                languageCode: "fr",
                foil: false,
                name: "Contrat divin",
                rarityCode: "M"
            ),
            // The set name has not resolved yet: falls back to the raw code, no rarity tint.
            setName: "UNK",
            isSetKnown: false,
            size: 15
        )
    }
    .padding()
}
