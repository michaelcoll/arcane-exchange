import APIClient
import Foundation

/// Backs `CardDetailView`. It opens with the card's `CardBaseInfo` and loads each section on
/// its own, so one failing never touches the others: the chart's price history (the price
/// guide is its last point), the first few players offering the card — the mockup shows three
/// of them inline before the link to the full list — and the player's copies ("Dans ma
/// collection") and the sealed products it was opened in ("Ouverte dans"), which the screen
/// hides when there are none or the read failed.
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

    package let card: CardBaseInfo
    package private(set) var history: HistoryState = .loading
    package private(set) var offers: OffersState = .loading
    /// The last point of the history, in cents; `nil` while it loads and when it has no point.
    package private(set) var priceGuide: PriceGuide?
    /// Opens a trade from an offer row; the view reads its spinner and error from here.
    package let tradeOpener: CardOfferTrade
    /// The player's copies of the card, both finishes, read again after each write of the entry sheet.
    package let collection: CollectionEntriesViewModel

    /// The sealed products the card came out of, most recent first; empty while they load, when
    /// there are none and when the read failed.
    package private(set) var openedIn: [Purchase] = []

    /// The set name once `/sets/{set_code}` resolves; falls back to the raw code
    /// (mirrors `frontend/`'s `DetailModal.vue` `setName`/`isSetKnown`).
    package private(set) var setName: String
    package private(set) var isSetKnown = false

    private let api: any APIProtocol

    package init(card: CardBaseInfo, api: any APIProtocol) {
        self.card = card
        self.api = api
        tradeOpener = CardOfferTrade(card: card, api: api)
        collection = CollectionEntriesViewModel(card: card, api: api)
        setName = card.setCode.uppercased()
    }

    /// "Dans ma collection" shows as soon as the player has an entry, in either finish.
    package var showsCollection: Bool {
        !collection.entries.isEmpty
    }

    /// The "+" of the navigation bar: the player has no copy of the displayed finish. False until
    /// the entries are read, and when their read failed.
    package var proposesAddition: Bool {
        collection.isLoaded && !collection.entries.contains { $0.foil == card.foil }
    }

    /// "Pas encore dans ta collection" replaces "Dans ma collection" when the player has no copy
    /// in either finish. False until the entries are read, and when their read failed.
    package var showsNotInCollection: Bool {
        collection.isLoaded && collection.entries.isEmpty
    }

    /// The figures of the displayed finish, at the trend of the history; `nil` when the player
    /// only has the other finish.
    package var ownedFigures: OwnedCopiesFigures? {
        OwnedCopiesFigures(
            entries: collection.entries,
            foil: card.foil,
            trendCents: priceGuide?.trend.map(Int.init)
        )
    }

    /// Whether copies of the displayed finish are committed to an accepted trade.
    package var isReserved: Bool {
        collection.reserved(foil: card.foil) > 0
    }

    /// "Ouverte dans" shows as soon as a sealed product has the card in its content.
    package var showsOpenedIn: Bool {
        !openedIn.isEmpty
    }

    /// Reads the first page only: a card is hardly in more than a hundred products.
    package func loadOpenedIn() async {
        do {
            openedIn = try await api.list_purchases(
                query: .init(
                    page: 0,
                    page_size: 100,
                    kind: .sealed_product,
                    set_code: card.setCode,
                    collector_number: card.collectorNumber,
                    language_code: card.languageCode
                )
            ).ok.body.json.items
        } catch {
            openedIn = []
        }
    }

    package func loadCollection() async {
        await collection.load()
    }

    /// Resolves the human-readable set name. A failure just keeps showing the code.
    package func loadSetName() async {
        if let name = await SetName.resolve(card.setCode, api: api) {
            setName = name
            isSetKnown = true
        }
    }

    /// Loads just the cheapest few offers; the header count comes from the page's `total`.
    package func loadOffers() async {
        do {
            let page = try await api.get_card_offers(
                query: .init(
                    set_code: card.setCode,
                    collector_number: card.collectorNumber,
                    language_code: card.languageCode,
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
                path: .init(set_code: card.setCode, collector_number: card.collectorNumber),
                query: .init(foil: card.foil)
            ).ok.body.json
            let points = PriceHistorySeries.points(from: entries)
            history = points.count >= 2 ? .ready(points) : .notEnoughData
            priceGuide = PriceHistorySeries.latest(in: entries).map {
                PriceGuide(avg: Int32(clamping: $0.avg), low: Int32(clamping: $0.low), trend: Int32(clamping: $0.trend))
            }
        } catch {
            priceGuide = nil
            // An unknown card here just means "nothing to plot".
            history = APIError.read(error).code == "card_not_found" ? .notEnoughData : .failed
        }
    }
}
