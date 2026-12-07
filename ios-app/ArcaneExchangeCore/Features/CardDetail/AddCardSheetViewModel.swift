import APIClient
import Foundation

/// Backs the sheet of the card screen that adds copies of the card to the collection: quantity,
/// finish, an optional purchase price per copy, language and binder. It opens on the finish and
/// the language of the card, and on the binder last used. The copies never come from a sealed
/// product.
@MainActor
@Observable
package final class AddCardSheetViewModel {
    package static let quantityRange = 1 ... 255

    package let card: CardBaseInfo
    private let api: any APIProtocol
    private let memory: DeviceMemory

    private var chosenQuantity = 1

    /// The number of copies, kept within `quantityRange`.
    package var quantity: Int {
        get { chosenQuantity }
        set { chosenQuantity = min(max(newValue, Self.quantityRange.lowerBound), Self.quantityRange.upperBound) }
    }

    package var foil: Bool
    package var language: CardLanguage
    /// The binder the copies go to; `nil` for none.
    package var binderID: String?

    /// The trend of each finish in cents, as far as it is known.
    private var trends: [Bool: Int] = [:]
    /// The price as the player typed it, empty included; `nil` until they touch the field.
    private var typedPrice: String?

    /// The player's binders. Empty until `loadBinders()` answered.
    package private(set) var binders: [Binder] = []
    package private(set) var isWriting = false
    /// Set when the addition was refused. French message, ready to show.
    package var writeError: String?

    package init(card: CardBaseInfo, trend: Int32?, api: any APIProtocol, defaults: UserDefaults = .standard) {
        self.card = card
        self.api = api
        memory = DeviceMemory(defaults: defaults)
        foil = card.foil
        language = CardLanguage(rawValue: card.languageCode.uppercased()) ?? .default
        trends[card.foil] = trend.map(Int.init)
    }

    /// The purchase price of one copy in euros. Until the player types in it, it follows the
    /// trend of the chosen finish and is empty when that trend is unknown; once they typed, even
    /// to clear it, it is theirs.
    package var priceText: String {
        get { typedPrice ?? trends[foil].map(Self.euros) ?? "" }
        set { typedPrice = newValue }
    }

    /// Reads the trend of the finish the card does not show, for the price to follow the finish.
    /// A failed read, or a card with no price, leaves that finish with no price.
    package func loadOtherFinishTrend() async {
        let other = !card.foil
        guard let entries = try? await api.get_card_price_history(
            path: .init(set_code: card.setCode, collector_number: card.collectorNumber),
            query: .init(foil: other)
        ).ok.body.json else { return }
        trends[other] = PriceHistorySeries.latest(in: entries).map { Int(clamping: $0.trend) }
    }

    /// Reads the binders and picks the one last used when it still exists, no binder otherwise.
    package func loadBinders() async {
        // A failed read leaves "Sans binder" as the only choice.
        binders = await api.bindersOrEmpty()
        let remembered = memory.read(String.self, for: PlayerKey.addCardBinder)
        binderID = binders.contains { $0.id == remembered } ? remembered : nil
    }

    private var binder: Binder? {
        binders.first { $0.id == binderID }
    }

    package var binderName: String {
        binder?.name ?? BinderCopy.noBinder
    }

    /// Whether the other players see the copies of the chosen binder. Copies out of any binder
    /// are private: the backend only offers the entries of a binder open to trade.
    package var isTradable: Bool {
        binder?.is_open ?? false
    }

    package var buttonTitle: String {
        "Ajouter ×\(quantity) · \(binderName)"
    }

    /// The price of one copy in cents; nil when the field is empty or is not a positive amount.
    private var priceCents: Int? {
        EuroInput.cents(from: priceText)
    }

    /// The price is empty (no purchase) or a positive amount.
    package var canSubmit: Bool {
        priceText.trimmingCharacters(in: .whitespaces).isEmpty || priceCents != nil
    }

    /// Returns whether the copies were added, so the sheet can close.
    package func add() async -> Bool {
        guard canSubmit else { return false }
        isWriting = true
        defer { isWriting = false }
        do {
            let body = Components.Schemas.AddCollectionEntryRequest(
                binder_id: binderID,
                collector_number: card.collectorNumber,
                foil: foil,
                language_code: language.rawValue,
                purchase_price: priceCents.map { Int32($0) },
                quantity: Int32(quantity),
                set_code: card.setCode
            )
            _ = try await api.add_collection_entry(body: .json(body)).created
            if let binderID {
                memory.write(binderID, for: PlayerKey.addCardBinder)
            } else {
                memory.remove(PlayerKey.addCardBinder)
            }
            return true
        } catch where APIError.isCancellation(error) {
            return false
        } catch {
            writeError = APIError.read(error).message
            return false
        }
    }

    /// 880 as "8,80": two decimals, as the mockup pre-fills the field.
    private static func euros(cents: Int) -> String {
        (Decimal(cents) / 100).formatted(
            .number.precision(.fractionLength(2)).grouping(.never).locale(Locale(identifier: "fr_FR"))
        )
    }
}
