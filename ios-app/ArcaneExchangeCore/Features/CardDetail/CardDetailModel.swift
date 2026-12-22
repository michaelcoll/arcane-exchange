import APIClient
import Foundation

package typealias PriceHistoryEntry = Components.Schemas.PriceHistoryEntryResponse
package typealias CardOffer = Components.Schemas.CardOfferResponse

package extension CardOffer {
    /// An offer is one player in one language and one finish, so one player can have several.
    var id: String {
        "\(owner_username)/\(language_code)/\(foil)"
    }
}

package typealias CollectionEntry = Components.Schemas.CollectionEntryResponse
package typealias PriceGuide = Components.Schemas.PriceGuideResponse

/// One day of the Cardmarket price guide, in euros — the shape `PriceHistoryChart` plots.
/// `Codable` for the collection widget, which keeps its last series on disk.
package struct PricePoint: Identifiable, Equatable, Codable {
    package let date: Date
    package let low: Double
    package let avg: Double
    package let trend: Double

    package init(date: Date, low: Double, avg: Double, trend: Double) {
        self.date = date
        self.low = low
        self.avg = avg
        self.trend = trend
    }

    package var id: Date {
        date
    }
}

/// What the card screen shows of one finish: its price guide and its 30-day price history.
package struct FinishPrice: Equatable, Identifiable {
    package enum Chart: Equatable {
        /// Two points or more, oldest first.
        case ready([PricePoint])
        case notEnoughData
        case failed
    }

    package let foil: Bool
    /// The last point of the history, in cents; `nil` without any point or when the read failed.
    package let guide: PriceGuide?
    package let chart: Chart

    package init(foil: Bool, guide: PriceGuide?, chart: Chart) {
        self.foil = foil
        self.guide = guide
        self.chart = chart
    }

    package var id: Bool {
        foil
    }

    /// `nil` without a chart.
    package var variation: ValueVariation? {
        guard case let .ready(points) = chart else { return nil }
        return PriceHistorySeries.variation(of: points)
    }

    package var title: String {
        foil ? "tendance foil" : "tendance normale"
    }

    /// « prix normal » or « prix foil », to name the price in a sentence.
    package var name: String {
        foil ? "prix foil" : "prix normal"
    }

    package var accessibilityLabel: String {
        let trend = guide?.trend.map { Price.euros(cents: Int($0)) } ?? "indisponible"
        return "\(foil ? "Prix foil" : "Prix normal"), tendance \(trend)"
    }
}

/// Turns `GET /card/{set_code}/{collector_number}/price-history` (cents, `YYYY-MM-DD` strings) into chart-ready
/// points and the values the chart derives from them. Free of SwiftUI so it stays testable.
package enum PriceHistorySeries {
    private static let dateParser: DateFormatter = {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.timeZone = TimeZone(identifier: "UTC")
        formatter.dateFormat = "yyyy-MM-dd"
        return formatter
    }()

    /// Chart points, oldest first. Entries whose date does not parse are dropped rather
    /// than aborting the whole series.
    package static func points(from entries: [PriceHistoryEntry]) -> [PricePoint] {
        entries
            .compactMap { entry -> PricePoint? in
                guard let date = dateParser.date(from: entry.date) else { return nil }
                return PricePoint(
                    date: date,
                    low: Double(entry.low) / 100,
                    avg: Double(entry.avg) / 100,
                    trend: Double(entry.trend) / 100
                )
            }
            .sorted { $0.date < $1.date }
    }

    /// Y range covering every plotted value — `low`, `avg` *and* `trend`, since the trend line
    /// is not bounded by the low/avg band and would otherwise run off the chart — padded 12 %
    /// top and bottom (a little slack also absorbs Catmull-Rom overshoot).
    package static func yDomain(for points: [PricePoint]) -> ClosedRange<Double> {
        let values = points.flatMap { [$0.low, $0.avg, $0.trend] }
        guard let low = values.min(), let high = values.max(), high >= low else {
            return 0 ... 1
        }
        let span = high - low
        let pad = span > 0 ? span * 0.12 : max(1, high * 0.1)
        let bottom = max(0, low - pad)
        let top = high + pad
        return bottom ... top
    }

    /// The most recent entry. `YYYY-MM-DD` dates sort as text: the greatest is the latest.
    package static func latest(in entries: [PriceHistoryEntry]) -> PriceHistoryEntry? {
        entries.max { $0.date < $1.date }
    }

    /// Last trend against the first one — the web's `computeVariation`. `nil` below two points.
    package static func variation(of points: [PricePoint]) -> ValueVariation? {
        guard let first = points.first, let last = points.last, points.count >= 2 else { return nil }
        let firstCents = Price.cents(euros: first.trend)
        let lastCents = Price.cents(euros: last.trend)
        let percent = firstCents == 0 ? 0 : Double(lastCents - firstCents) / Double(firstCents) * 100
        return ValueVariation(deltaCents: lastCents - firstCents, percent: percent)
    }

    package static func nearest(to date: Date, in points: [PricePoint]) -> PricePoint? {
        points.min {
            abs($0.date.timeIntervalSince(date)) < abs($1.date.timeIntervalSince(date))
        }
    }
}

package struct ValueVariation: Equatable {
    package let deltaCents: Int
    package let percent: Double

    /// Flat counts as rising, as on the web: the tile never shows a red « 0 € ».
    package var isRising: Bool {
        percent >= 0
    }

    /// « ▴ 42,10 € ·+3,5 % (30 j) », the web tile's wording.
    package var label: String {
        let amount = Price.euros(cents: abs(deltaCents))
        return "\(arrow) \(amount) · \(signedPercent) (30 j)"
    }

    /// « ▴ +3,5 % », the web card sheet's wording.
    package var percentLabel: String {
        "\(arrow) \(signedPercent)"
    }

    private var arrow: String {
        isRising ? "▴" : "▾"
    }

    /// « +3,5 % » or « −3,5 % ».
    package var signedPercent: String {
        let sign = isRising ? "+" : "−"
        // Half away from zero, like the web's `toLocaleString`: 1,25 reads 1,3, not 1,2.
        let pct = abs(percent).formatted(
            .number
                .precision(.fractionLength(1))
                .rounded(rule: .toNearestOrAwayFromZero)
                .locale(Locale(identifier: "fr_FR"))
        )
        return "\(sign)\(pct) %"
    }
}

package extension APIProtocol {
    /// The trend of the last point of the price history of a finish, in cents; `nil` when the read
    /// failed or the history has no point.
    func latestTrendCents(of card: CardBaseInfo, foil: Bool) async -> Int? {
        guard let entries = try? await get_card_price_history(
            path: .init(set_code: card.setCode, collector_number: card.collectorNumber),
            query: .init(foil: foil)
        ).ok.body.json else { return nil }
        return PriceHistorySeries.latest(in: entries).map { Int(clamping: $0.trend) }
    }
}
