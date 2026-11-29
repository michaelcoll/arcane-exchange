import Foundation
import SwiftUI

/// How much a card price stands out, from 0 to 1: nothing under 1 €, then up on a logarithmic
/// scale to 1 at 50 €. The detail of a sealed product colors and weighs a price with it.
package enum PriceHeat {
    package static let floorCents = 100
    package static let ceilingCents = 5000

    /// The top of the scale, the rare rarity's gold.
    package static var gold: Color {
        RarityColor.tint(forRarityCode: "R")
    }

    package static func heat(cents: Int) -> Double {
        guard cents >= floorCents else { return 0 }
        return min(1, log(Double(cents) / Double(floorCents)) / log(Double(ceilingCents) / Double(floorCents)))
    }

    /// Dull under 1 €, then cyan to green to gold; dull too without a trend price.
    package static func color(cents: Int?) -> Color {
        guard let cents, cents >= floorCents else { return .secondary }
        let heat = heat(cents: cents)
        if heat < 0.5 {
            return Palette.primary.mix(with: .green, by: heat * 2)
        }
        return Color.green.mix(with: gold, by: (heat - 0.5) * 2)
    }

    /// Medium under 1 € or without a trend price, then semibold, bold and heavy.
    package static func weight(cents: Int?) -> Font.Weight {
        guard let cents, cents >= floorCents else { return .medium }
        return [Font.Weight.semibold, .bold, .heavy][Int((heat(cents: cents) * 2).rounded())]
    }
}
