import ArcaneExchangeCore
import SwiftUI

private enum CarouselMetrics {
    /// The horizontal padding of the card screen, which the carousel runs past.
    static let screenPadding: CGFloat = 16
    /// How much narrower than the screen's content a price card is, to leave the other one in sight.
    static let peek: CGFloat = 34
    static let dotsSpacing: CGFloat = 9
    static let dotSize: CGFloat = 7
}

/// The prices of a card, one per finish: a single full-width card, or a carousel of two which opens
/// on `initialFoil`. Without any price yet, a placeholder of the same height.
struct CardPriceGuide: View {
    let prices: [FinishPrice]
    let initialFoil: Bool

    var body: some View {
        if prices.isEmpty {
            placeholder
        } else if prices.count == 1 {
            FinishPriceCard(price: prices[0], isDisplayed: true)
        } else {
            FinishPriceCarousel(prices: prices, initialFoil: initialFoil)
        }
    }

    private var placeholder: some View {
        VStack(spacing: CarouselMetrics.dotsSpacing) {
            FinishPriceContent(price: FinishPrice(foil: false, guide: nil, chart: .notEnoughData))
                .hidden()
                .overlay { ProgressView() }
                .background(.regularMaterial, in: FinishPriceCard.shape)
            // Keeps the room of the dots, so the screen does not jump when both finishes show up.
            Color.clear.frame(height: CarouselMetrics.dotSize)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("Chargement des prix")
    }
}

/// The two price cards side by side, swiped, tapped or picked with the dots.
private struct FinishPriceCarousel: View {
    let prices: [FinishPrice]
    let initialFoil: Bool

    @State private var position: Bool?
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    init(prices: [FinishPrice], initialFoil: Bool) {
        self.prices = prices
        self.initialFoil = initialFoil
        _position = State(initialValue: initialFoil)
    }

    private var displayedFoil: Bool {
        position ?? initialFoil
    }

    var body: some View {
        VStack(spacing: CarouselMetrics.dotsSpacing) {
            ScrollView(.horizontal) {
                HStack(spacing: 10) {
                    ForEach(prices) { price in
                        slide(price)
                    }
                }
                .scrollTargetLayout()
            }
            .scrollIndicators(.hidden)
            // The read-out of the chart rises above the card.
            .scrollClipDisabled()
            .contentMargins(.horizontal, CarouselMetrics.screenPadding, for: .scrollContent)
            .scrollTargetBehavior(.viewAligned)
            // The center tells the two apart: the leading edge still shows the normal card once on the foil one.
            .scrollPosition(id: $position, anchor: .center)
            .defaultScrollAnchor(initialFoil ? .trailing : .leading)
            .padding(.horizontal, -CarouselMetrics.screenPadding)

            dots
        }
    }

    private func slide(_ price: FinishPrice) -> some View {
        let isDisplayed = price.foil == displayedFoil
        return FinishPriceCard(price: price, isDisplayed: isDisplayed)
            .containerRelativeFrame(.horizontal) { width, _ in width - CarouselMetrics.peek }
            .accessibilityHidden(!isDisplayed)
            .overlay {
                // Over the receded card, so a touch brings it forward instead of reading its chart.
                if !isDisplayed {
                    Color.clear
                        .contentShape(Rectangle())
                        .onTapGesture { show(foil: price.foil) }
                        .accessibilityHidden(true)
                }
            }
            .opacity(isDisplayed ? 1 : 0.45)
            .scaleEffect(isDisplayed ? 1 : 0.95, anchor: price.foil ? .leading : .trailing)
            .animation(reduceMotion ? nil : .easeInOut(duration: 0.3), value: isDisplayed)
    }

    private var dots: some View {
        HStack(spacing: 7) {
            ForEach(prices) { price in
                let isDisplayed = price.foil == displayedFoil
                Button {
                    show(foil: price.foil)
                } label: {
                    Capsule()
                        .fill(isDisplayed
                            ? AnyShapeStyle(price.foil ? Palette.foil : Palette.primary)
                            : AnyShapeStyle(.tertiary))
                        .frame(width: isDisplayed ? 18 : CarouselMetrics.dotSize, height: CarouselMetrics.dotSize)
                        // A touch target larger than the dot, without moving anything.
                        .padding(8)
                        .contentShape(Rectangle())
                        .padding(-8)
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Afficher le \(price.name)")
                .accessibilityAddTraits(isDisplayed ? .isSelected : [])
            }
        }
        .animation(reduceMotion ? nil : .snappy, value: displayedFoil)
    }

    private func show(foil: Bool) {
        withAnimation(reduceMotion ? nil : .snappy) {
            position = foil
        }
    }
}

/// The surface of one finish's price: gold-washed for the foil, outlined in its color when in front.
private struct FinishPriceCard: View {
    static let shape = RoundedRectangle(cornerRadius: 16, style: .continuous)

    let price: FinishPrice
    let isDisplayed: Bool

    var body: some View {
        FinishPriceContent(price: price)
            .background {
                Self.shape.fill(.regularMaterial)
                if price.foil {
                    Self.shape.fill(LinearGradient(
                        stops: [
                            .init(color: Palette.foil.opacity(0.15), location: 0),
                            .init(color: .clear, location: 0.55)
                        ],
                        startPoint: .topLeading,
                        endPoint: .bottomTrailing
                    ))
                }
            }
            .overlay {
                if isDisplayed {
                    Self.shape.strokeBorder((price.foil ? Palette.foil : Palette.primary).opacity(0.42))
                }
            }
    }
}

/// Trend headlined on the left, low and average as a small aside on the right — the mockup's
/// `pxhead`, which gives the number people actually read the most room — over the 30-day chart and
/// its variation.
private struct FinishPriceContent: View {
    let price: FinishPrice

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(alignment: .center, spacing: 12) {
                trend
                Spacer(minLength: 0)
                VStack(alignment: .trailing, spacing: 3) {
                    aside("bas", cents: price.guide?.low)
                    aside("moyenne", cents: price.guide?.avg)
                }
            }
            chartArea
                .frame(height: 150)
            footer
        }
        .padding(14)
        .frame(maxWidth: .infinity)
    }

    private var trend: some View {
        VStack(alignment: .leading, spacing: 3) {
            HStack(spacing: 6) {
                Text(price.title)
                    .font(.caption2.monospaced())
                    .textCase(.uppercase)
                    .foregroundStyle(.secondary)
                if price.foil {
                    FoilTag()
                }
            }
            // The tag is taller than the text: both cards keep the same height.
            .frame(height: 16)
            Text(euros(price.guide?.trend))
                .font(.system(size: 30, weight: .semibold).monospacedDigit())
                .foregroundStyle(price.foil ? AnyShapeStyle(Palette.foilInk) : AnyShapeStyle(.primary))
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(price.accessibilityLabel)
    }

    private var footer: some View {
        HStack(spacing: 8) {
            Text("30 derniers jours · Cardmarket")
                .foregroundStyle(.secondary)
            Spacer(minLength: 0)
            if let variation = price.variation {
                Text(variation.percentLabel)
                    .foregroundStyle(variation.isRising ? Palette.primary : Palette.down)
                    .accessibilityLabel("Variation \(variation.signedPercent)")
            }
        }
        .font(.caption2.monospaced())
        .lineLimit(1)
    }

    private func aside(_ label: String, cents: Int32?) -> some View {
        HStack(spacing: 5) {
            Text(label)
                .foregroundStyle(.secondary)
            Text(euros(cents))
                .fontWeight(.semibold)
        }
        .font(.caption.monospaced())
        .accessibilityElement(children: .combine)
    }

    private func euros(_ cents: Int32?) -> String {
        Price.eurosOrDash(cents: cents.map(Int.init))
    }

    @ViewBuilder private var chartArea: some View {
        switch price.chart {
        case let .ready(points):
            PriceHistoryChart(points: points, foil: price.foil)
        case .notEnoughData:
            message("Pas encore assez d'historique")
        case .failed:
            message("Historique indisponible")
        }
    }

    private func message(_ text: String) -> some View {
        Text(text)
            .font(.caption2.monospaced())
            .foregroundStyle(.secondary)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

#Preview("Chargement") {
    CardPriceGuide(prices: [], initialFoil: false)
        .padding(16)
}

#Preview("Carrousel, ouvert sur la foil") {
    CardPriceGuide(
        prices: [
            FinishPrice(foil: false, guide: .preview, chart: .ready(PricePoint.previewSeries)),
            FinishPrice(foil: true, guide: .preview, chart: .ready(PricePoint.previewSeries))
        ],
        initialFoil: true
    )
    .padding(16)
}

#Preview("Une seule finition en échec") {
    CardPriceGuide(prices: [FinishPrice(foil: false, guide: nil, chart: .failed)], initialFoil: false)
        .padding(16)
}
