import APIClient
import Foundation

/// Backs `CardDetailView`: the chart's price history, plus the first few players offering
/// the card — the mockup shows three of them inline before the link to the full list.
/// The price guide is the last point of that history; the collection figures come from the
/// `CollectionCard` the list passed in.
@MainActor
@Observable
package final class CardDetailViewModel {
    /// What the chart area shows. The distinction the mockup makes is "loading" vs "not enough
    /// history yet" vs a real chart; a failed request folds into a plain unavailable message.
    package enum HistoryState: Equatable {
        case loading
        case ready([PricePoint])
        case notEnoughData
        case failed
    }

    /// The inline owners list. `total` is the whole count behind the section header, not the
    /// handful of rows shown.
    package enum OffersState: Equatable {
        case loading
        case loaded(preview: [CardOffer], total: Int)
        case failed
    }

    /// How many offers the card screen shows before "Voir tous les possesseurs".
    package static let previewCount = 3

    package let card: CollectionCard
    package private(set) var history: HistoryState = .loading
    package private(set) var offers: OffersState = .loading
    /// The last point of the history, in cents; `nil` while it loads and when it has no point.
    package private(set) var priceGuide: PriceGuide?
    /// Opens a trade from an offer row; the view reads its spinner and error from here.
    package let tradeOpener: CardOfferTrade

    /// The set name once `/sets/{set_code}` resolves; falls back to the raw code
    /// (mirrors `frontend/`'s `DetailModal.vue` `setName`/`isSetKnown`).
    package private(set) var setName: String
    package private(set) var isSetKnown = false

    private let api: any APIProtocol

    package init(card: CollectionCard, api: any APIProtocol) {
        self.card = card
        self.api = api
        tradeOpener = CardOfferTrade(card: card, api: api)
        setName = card.set_code.uppercased()
    }

    /// Resolves the human-readable set name. A failure just keeps showing the code.
    package func loadSetName() async {
        if let name = await SetName.resolve(card.set_code, api: api) {
            setName = name
            isSetKnown = true
        }
    }

    /// Loads just the cheapest few offers; the header count comes from the page's `total`.
    package func loadOffers() async {
        do {
            let page = try await api.get_card_offers(
                query: .init(
                    set_code: card.set_code,
                    collector_number: card.collector_number,
                    language_code: card.language_code,
                    foil: card.foil,
                    sort_by: .selling_price,
                    page: 0,
                    page_size: Int32(Self.previewCount)
                )
            ).ok.body.json
            offers = .loaded(preview: page.items, total: Int(page.total))
        } catch {
            // An unknown card has nobody offering it, which is not an error.
            offers = APIError.read(error).code == "card_not_found" ? .loaded(preview: [], total: 0) : .failed
        }
    }

    /// Loads the default window (the API falls back to the last 30 days on its own).
    package func loadHistory() async {
        history = .loading
        do {
            let entries = try await api.get_card_price_history(
                path: .init(set_code: card.set_code, collector_number: card.collector_number),
                query: .init(foil: card.foil)
            ).ok.body.json
            let points = PriceHistorySeries.points(from: entries)
            history = points.count >= 2 ? .ready(points) : .notEnoughData
            // `YYYY-MM-DD` dates sort as text: the greatest is the latest.
            priceGuide = entries.max { $0.date < $1.date }.map {
                PriceGuide(avg: Int32(clamping: $0.avg), low: Int32(clamping: $0.low), trend: Int32(clamping: $0.trend))
            }
        } catch {
            priceGuide = nil
            // An unknown card here just means "nothing to plot".
            history = APIError.read(error).code == "card_not_found" ? .notEnoughData : .failed
        }
    }
}
