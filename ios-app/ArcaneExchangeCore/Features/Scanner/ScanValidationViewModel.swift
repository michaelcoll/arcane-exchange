import APIClient
import Foundation

/// Backs the sheet that validates the scan batch into the collection, the one step of the scanner
/// that needs the network. It sends the batch of the scanner with its identifier, so a resend after
/// a failure never duplicates the copies, and empties the batch once the API accepted it.
@MainActor
@Observable
package final class ScanValidationViewModel {
    private let scanner: ScannerViewModel
    private let api: any APIProtocol

    /// The binder to store the copies in; `nil` for none. Opens on the receiving binder.
    package var binderID: String? {
        get { chosenBinderID }
        set {
            hasChosenBinder = true
            chosenBinderID = newValue
        }
    }

    private var chosenBinderID: String?
    /// Whether the player picked a binder for this batch, so a late read leaves it alone.
    private var hasChosenBinder = false
    /// The receiving binder as the last `load()` found it in the list; `nil` for none.
    private var receivingBinderID: String?
    /// The sealed product the copies come from; `nil` for none.
    package var sealedProductID: String?

    /// The player's binders. Empty until `load()` answered.
    package private(set) var binders: [Binder] = []
    /// The player's sealed products, most recent first. Empty until `load()` answered.
    package private(set) var sealedProducts: [Purchase] = []
    /// Set when the sealed products could not be read in full. French message, ready to show.
    package private(set) var loadError: String?

    package private(set) var isSending = false
    /// Set when the validation failed. French message, ready to show.
    package var error: String?
    /// The cards the catalog refused on the last send, as the batch named them.
    private var unknownCards: [Components.Schemas.UnknownCardResponse] = []

    package init(scanner: ScannerViewModel, api: any APIProtocol) {
        self.scanner = scanner
        self.api = api
    }

    /// Reads the binders and the sealed products. The receiving binder is read in parallel so no
    /// list waits for it, and becomes the choice when it is still in the list and the player has
    /// not chosen a binder meanwhile.
    package func load() async {
        async let receiving = api.receivingBinderIDOrNil()
        async let sealed = api.readSealedProducts()
        // A failed read leaves "Aucun" as the only choice: the batch can still be validated.
        binders = await api.bindersOrEmpty()
        let read = await sealed
        loadError = read.error
        sealedProducts = read.products
        let receivingID = await receiving
        receivingBinderID = binders.contains { $0.id == receivingID } ? receivingID : nil
        if !hasChosenBinder {
            chosenBinderID = receivingBinderID
        }
    }

    /// Takes the sealed product the router holds as the initial choice, and clears it there. The
    /// player can still change it before sending.
    package func takePendingSealedProduct(from router: AppRouter) {
        guard let id = router.pendingSealedProductID else { return }
        sealedProductID = id
        router.pendingSealedProductID = nil
    }

    /// The lines of the batch the catalog refused, for the list to flag. Follows the batch: a line
    /// the player removed or corrected away is no longer flagged.
    package var rejectedLineIDs: Set<ScanBatchLine.Key> {
        Set(scanner.batch.lines.filter { line in
            unknownCards.contains {
                ImpressionId(set: $0.set_code, number: $0.collector_number) == line.impression
                    && $0.language_code == line.language.rawValue
            }
        }.map(\.id))
    }

    package var canSend: Bool {
        !isSending && !scanner.batch.lines.isEmpty
    }

    /// Returns whether the batch was validated and emptied, so the sheet can close. On a failure the
    /// batch is left as it was, with the same identifier.
    package func send() async -> Bool {
        guard canSend else { return false }
        isSending = true
        defer { isSending = false }
        error = nil
        let batch = scanner.batch
        let body = Components.Schemas.ValidateScanBatchRequest(
            batch_id: batch.id.uuidString.lowercased(),
            binder_id: binderID,
            lines: batch.lines.map {
                .init(collector_number: $0.impression.number, foil: $0.foil, language_code: $0.language.rawValue,
                      quantity: Int32($0.quantity), set_code: $0.impression.set)
            },
            sealed_product_id: sealedProductID
        )
        do {
            // 201 the first time, 200 for a batch already validated: both mean it is in.
            let response = try await api.validate_scan_batch(body: .json(body))
            if (try? response.created) == nil {
                _ = try response.ok
            }
            scanner.clear()
            unknownCards = []
            // The next batch opens on the receiving binder again.
            chosenBinderID = receivingBinderID
            hasChosenBinder = false
            sealedProductID = nil
            return true
        } catch {
            let apiError = APIError.read(error)
            unknownCards = apiError.unknownCards
            self.error = unknownCards.isEmpty ? apiError.message : Self.unknownCardsMessage
            return false
        }
    }

    static let unknownCardsMessage =
        "Des cartes du lot n'existent pas dans le catalogue : elles sont signalées dans la liste."
}
