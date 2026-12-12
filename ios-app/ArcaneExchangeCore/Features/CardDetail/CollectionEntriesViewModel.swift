import APIClient
import Foundation

package typealias CollectionEntryDetail = Components.Schemas.CollectionEntryDetailResponse

/// Backs the entries of a card in "Dans ma collection": what the player owns of the card in each
/// finish and binder, and the copies committed to accepted trades. It only reads: the writes go
/// through `CollectionEntrySheetViewModel`, after which the screen reads again.
@MainActor
@Observable
package final class CollectionEntriesViewModel {
    private let card: CardBaseInfo
    private let api: any APIProtocol

    package init(card: CardBaseInfo, api: any APIProtocol) {
        self.card = card
        self.api = api
    }

    package private(set) var entries: [CollectionEntryDetail] = []
    /// Copies committed by the accepted trades, per finish.
    package private(set) var reservedNormal = 0
    package private(set) var reservedFoil = 0
    /// Whether the last read of the entries succeeded: an empty list means "none" only then.
    package private(set) var isLoaded = false

    package func load() async {
        do {
            let output = try await api.get_collection_entries(path: .init(
                set_code: card.setCode,
                collector_number: card.collectorNumber,
                language_code: card.languageCode
            ))
            let response = try output.ok.body.json
            entries = response.entries
            reservedNormal = Int(response.reserved_quantity.normal)
            reservedFoil = Int(response.reserved_quantity.foil)
            isLoaded = true
        } catch {
            // The entries are an addition to the card screen: a failed read leaves it without them.
            entries = []
            isLoaded = false
        }
    }

    package func reserved(foil: Bool) -> Int {
        foil ? reservedFoil : reservedNormal
    }
}
