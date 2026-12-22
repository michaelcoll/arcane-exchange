import APIClient
import Foundation

/// Backs `CardDetailView`. It opens with the card's `CardBaseInfo` and loads each section on
/// its own, so one failing never touches the others: the price history of both finishes (a
/// price guide is the last point of one), the cheapest offers — one page, reserved offers last —
/// and the player's copies ("Dans ma collection") and the sealed products it was opened in
/// ("Ouverte dans"), which the screen hides when there are none or the read failed.
@MainActor
@Observable
package final class CardDetailViewModel {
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
    /// The prices to show, normal before foil: a finish without any price has none, unless neither
    /// has, which leaves an empty one for the card's finish. Empty until both histories answered.
    package private(set) var finishPrices: [FinishPrice] = []
    package private(set) var offers: OffersState = .loading
    /// Opens a trade from an offer row; the view reads its spinner and error from here.
    package let tradeOpener: CardOfferTrade
    /// The player's copies of the Impression, in every language and both finishes, read again after
    /// each write of the entry sheet.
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

    /// The finish the prices open on: the card's, or the other one when the card's has no price.
    package var initialFoil: Bool {
        finishPrices.contains { $0.foil == card.foil } ? card.foil : !card.foil
    }

    /// The price guide of the card's finish; `nil` while it loads and when it has no point.
    package var priceGuide: PriceGuide? {
        guide(foil: card.foil)
    }

    /// One row per entry, each at the trend of its own finish. Derived on each access, so the rows
    /// are right whichever of the histories and the entries answers first.
    package var ownedRows: [OwnedEntryRow] {
        collection.entries.map { entry in
            OwnedEntryRow(entry: entry, trendCents: guide(foil: entry.foil)?.trend.map(Int.init))
        }
    }

    private func guide(foil: Bool) -> PriceGuide? {
        finishPrices.first { $0.foil == foil }?.guide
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

    /// Reads both finishes at once, over the default window (the API falls back to the last 30 days
    /// on its own). A reload keeps the prices shown until both have answered; a cancelled one, and
    /// a finish it cannot read, leave them as they are.
    package func loadHistory() async {
        do {
            async let normal = finishPrice(foil: false)
            async let foil = finishPrice(foil: true)
            let priced = try await [normal, foil].compactMap(\.self)
            finishPrices = priced.isEmpty ? [FinishPrice(foil: card.foil, guide: nil, chart: .notEnoughData)] : priced
        } catch {
            // Only a cancellation gets here.
        }
    }

    /// `nil` when the finish has no price at all. Throws only when the read is cancelled.
    private func finishPrice(foil: Bool) async throws -> FinishPrice? {
        do {
            let entries = try await api.get_card_price_history(
                path: .init(set_code: card.setCode, collector_number: card.collectorNumber),
                query: .init(foil: foil)
            ).ok.body.json
            guard let latest = PriceHistorySeries.latest(in: entries) else { return nil }
            let points = PriceHistorySeries.points(from: entries)
            return FinishPrice(
                foil: foil,
                guide: PriceGuide(
                    avg: Int32(clamping: latest.avg),
                    low: Int32(clamping: latest.low),
                    trend: Int32(clamping: latest.trend)
                ),
                chart: points.count >= 2 ? .ready(points) : .notEnoughData
            )
        } catch where !APIError.isCancellation(error) {
            // An unknown card has no price, which is not a failed read.
            if APIError.read(error).code == "card_not_found" { return nil }
            return finishPrices.first { $0.foil == foil && $0.chart != .failed }
                ?? FinishPrice(foil: foil, guide: nil, chart: .failed)
        }
    }
}
