import APIClient
import Foundation

/// Backs `CardDetailView`. It opens with the card's `CardBaseInfo` and loads each section on
/// its own, so one failing never touches the others: the chart's price history (the price
/// guide is its last point), the cheapest offers — one page, reserved offers last — and the
/// player's copies ("Dans ma collection") and the sealed products it was opened in ("Ouverte
/// dans"), which the screen hides when there are none or the read failed.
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

    /// The offers list. `offers` is the page shown, available ones first; `total` is the whole
    /// count of offers behind the section header, which may exceed the page.
    package enum OffersState: Equatable {
        case loading
        case loaded(offers: [CardOffer], total: Int)
        case failed
    }

    /// How many offers the card screen shows: a single page, the cheapest first.
    package static let offersPageSize = 20

    package let card: CardBaseInfo
    package private(set) var history: HistoryState = .loading
    package private(set) var offers: OffersState = .loading
    /// The last point of the history, in cents; `nil` while it loads and when it has no point.
    package private(set) var priceGuide: PriceGuide?
    /// Opens a trade from an offer row; the view reads its spinner and error from here.
    package let tradeOpener: CardOfferTrade
    /// The player's copies of the Impression, in every language and both finishes, read again after
    /// each write of the entry sheet.
    package let collection: CollectionEntriesViewModel

    /// The last trend of the finish that is not displayed, in cents; `nil` until read, when the
    /// player has no copy of it and when the read failed.
    private var otherFinishTrendCents: Int?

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

    /// The "+" of the navigation bar: there as soon as the entries are read, even when the player
    /// already has copies of the displayed finish (they may add another language). False until
    /// the entries are read, and when their read failed.
    package var proposesAddition: Bool {
        collection.isLoaded
    }

    /// "Pas encore dans ta collection" replaces "Dans ma collection" when the player has no copy
    /// in either finish. False until the entries are read, and when their read failed.
    package var showsNotInCollection: Bool {
        collection.isLoaded && collection.entries.isEmpty
    }

    /// One row per entry, each at the trend of its own finish: the displayed finish takes the
    /// price guide's, the other one its own read. Derived on each access, so the rows are right
    /// whichever of the history and the entries answers first.
    package var ownedRows: [OwnedEntryRow] {
        collection.entries.map { entry in
            OwnedEntryRow(
                entry: entry,
                trendCents: entry.foil == card.foil ? priceGuide?.trend.map(Int.init) : otherFinishTrendCents
            )
        }
    }

    /// Whether copies of the displayed finish are committed to an accepted trade.
    package var isReserved: Bool {
        collection.reserved(foil: card.foil) > 0
    }

    /// Whether a shown offer is reserved, which the section explains under its rows.
    package var hasReservedOffer: Bool {
        if case let .loaded(offers, _) = offers { offers.contains(where: \.reserved) } else { false }
    }

    /// "Ouverte dans" shows as soon as a sealed product has the card in its content.
    package var showsOpenedIn: Bool {
        !openedIn.isEmpty
    }

    /// In every language: the card may be opened in one the sheet was not opened with. Reads the first
    /// page only: a card is hardly in more than a hundred products.
    package func loadOpenedIn() async {
        do {
            openedIn = try await api.list_purchases(
                query: .init(
                    page: 0,
                    page_size: 100,
                    kind: .sealed_product,
                    set_code: card.setCode,
                    collector_number: card.collectorNumber
                )
            ).ok.body.json.items
        } catch {
            openedIn = []
        }
    }

    /// Reads the entries, then the trend of the other finish when the player owns a copy of it. The
    /// need is judged on each read: an addition or an edit may bring that finish in.
    package func loadCollection() async {
        await collection.load()
        guard otherFinishTrendCents == nil, collection.entries.contains(where: { $0.foil != card.foil }) else {
            return
        }
        // A failed read leaves those rows without trend or spread, and is tried again at the next read.
        // Only an answer is kept: two reads can overlap, and a late failure must not erase a trend.
        if let trend = await api.latestTrendCents(of: card, foil: !card.foil) {
            otherFinishTrendCents = trend
        }
    }

    /// Resolves the human-readable set name. A failure just keeps showing the code.
    package func loadSetName() async {
        if let name = await SetName.resolve(card.setCode, api: api) {
            setName = name
            isSetKnown = true
        }
    }

    /// Loads the cheapest page of offers and sinks the reserved ones to the end, keeping the price
    /// order inside each group; the header count comes from the page's `total`.
    package func loadOffers() async {
        do {
            let page = try await api.get_card_offers(
                query: .init(
                    set_code: card.setCode,
                    collector_number: card.collectorNumber,
                    sort_by: .selling_price,
                    page: 0,
                    page_size: Int32(Self.offersPageSize)
                )
            ).ok.body.json
            offers = .loaded(
                offers: page.items.filter { !$0.reserved } + page.items.filter(\.reserved),
                total: Int(page.total)
            )
        } catch {
            offers = .failed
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
