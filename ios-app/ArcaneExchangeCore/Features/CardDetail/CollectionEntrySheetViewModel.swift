import APIClient
import Foundation

/// Backs the sheet of the card screen that adds copies to the collection, edits one entry,
/// moves its copies to another binder, or removes it: quantity, finish, an optional purchase
/// price per copy and binder, plus the language of an addition. One sheet, one button to
/// validate, whose title says what it does (`action`).
///
/// An addition opens on the finish and the language of the card, and on the receiving binder.
/// An edit opens on the values of the entry. Choosing another binder than the entry's turns the
/// edit into a move: the other fields go back to the entry's values and are locked. The copies
/// never come from a sealed product. A write answers nothing here: the screen reads its entries
/// again once the sheet closed, or as soon as a write failed after changing them
/// (`entriesChangedDespiteError`).
@MainActor
@Observable
package final class CollectionEntrySheetViewModel {
    package static let quantityRange = 1 ... 255

    /// What the validation button does.
    package enum Action: Equatable {
        case add
        case edit
        case move
    }

    private enum Mode {
        case add(CardBaseInfo)
        case edit(CollectionEntryDetail)
    }

    /// An edit keeps the entry as the writes left it: once the price was cleared, it has none.
    private var mode: Mode
    private let api: any APIProtocol

    private var chosenQuantity = 1
    private var chosenFoil = false
    private var chosenBinderID: String?
    private var chosenMovedQuantity = 1
    /// Whether the player picked a binder, so a late read of the binders leaves it alone.
    private var hasChosenBinder = false
    /// The price as the player typed it, empty included; `nil` until they touch the field.
    private var typedPrice: String?
    /// The trend of each finish in cents, as far as it is known.
    private var trends: [Bool: Int] = [:]

    /// The language of an addition. An existing entry has its own, which the API cannot change.
    package var language = CardLanguage.default

    /// The player's binders. Empty until `loadBinders()` answered.
    package private(set) var binders: [Binder] = []
    package private(set) var isWriting = false
    /// Set when the write was refused. French message, ready to show.
    package var writeError: String?
    /// Set when an edit cleared the price, then failed to apply the rest: the sheet stays open
    /// with `writeError`, but the entries already changed and the screen must read them again.
    package private(set) var entriesChangedDespiteError = false

    /// Adds copies of `card`; `trend` is the one the card screen already has for its finish.
    package init(card: CardBaseInfo, trend: Int32?, api: any APIProtocol) {
        mode = .add(card)
        self.api = api
        chosenFoil = card.foil
        language = CardLanguage(rawValue: card.languageCode.uppercased()) ?? .default
        trends[card.foil] = trend.map(Int.init)
    }

    /// Edits, moves or removes `entry`.
    package init(entry: CollectionEntryDetail, api: any APIProtocol) {
        mode = .edit(entry)
        self.api = api
        chosenBinderID = entry.binder?.id
        restoreValues(of: entry)
    }

    private func restoreValues(of entry: CollectionEntryDetail) {
        chosenQuantity = Int(entry.quantity)
        chosenFoil = entry.foil
        typedPrice = entry.purchase_price.map { EuroInput.text(cents: Int($0), fixedDecimals: true) } ?? ""
        chosenMovedQuantity = Int(entry.quantity)
    }

    package var action: Action {
        guard case let .edit(entry) = mode else { return .add }
        return chosenBinderID == entry.binder?.id ? .edit : .move
    }

    /// Whether the language is chosen here: only an addition does.
    package var choosesLanguage: Bool {
        action == .add
    }

    /// Whether the entry can be removed from the sheet.
    package var canRemove: Bool {
        if case .edit = mode { true } else { false }
    }

    /// The quantity, finish and price are the entry's and cannot be changed while it moves.
    package var fieldsAreLocked: Bool {
        action == .move
    }

    package var title: String {
        action == .add ? "Ajouter" : "Exemplaire"
    }

    package var buttonTitle: String {
        switch action {
        case .add: "Ajouter"
        case .edit: "Enregistrer"
        case .move: "Déplacer"
        }
    }

    /// Says whether the other players can be offered the copies, following the chosen binder.
    /// Nil while the state of the chosen binder is unknown: the binders are being read, or the
    /// read failed.
    package var note: String? {
        guard binderID != nil else {
            return "Sans binder : la carte compte dans ta valeur mais n'est pas proposée."
        }
        guard let binder else { return nil }
        return binder.is_open
            ? "Ouvert à l'échange : la carte peut être proposée, selon tes réglages."
            : "Binder fermé à l'échange : la carte compte dans ta valeur mais n'est pas proposée."
    }

    /// The number of copies, kept within `quantityRange`.
    package var quantity: Int {
        get { chosenQuantity }
        set {
            guard !fieldsAreLocked else { return }
            chosenQuantity = min(max(newValue, Self.quantityRange.lowerBound), Self.quantityRange.upperBound)
        }
    }

    package var foil: Bool {
        get { chosenFoil }
        set {
            guard !fieldsAreLocked else { return }
            chosenFoil = newValue
        }
    }

    /// The purchase price of one copy in euros. In an addition, until the player types in it, it
    /// follows the trend of the chosen finish and is empty when that trend is unknown; once they
    /// typed, even to clear it, it is theirs. An edit starts on the price of the entry.
    package var priceText: String {
        get { typedPrice ?? trends[foil].map { EuroInput.text(cents: $0, fixedDecimals: true) } ?? "" }
        set {
            guard !fieldsAreLocked else { return }
            typedPrice = newValue
        }
    }

    /// The binder the copies go to; `nil` for none. In an edit, another binder than the entry's
    /// turns it into a move.
    package var binderID: String? {
        get { chosenBinderID }
        set {
            hasChosenBinder = true
            guard case let .edit(entry) = mode else {
                chosenBinderID = newValue
                return
            }
            if newValue != entry.binder?.id, action != .move {
                restoreValues(of: entry)
            }
            chosenBinderID = newValue
        }
    }

    /// How many copies a move takes, from 1 to the copies of the entry; all of them to begin with.
    package var movedQuantity: Int {
        get { chosenMovedQuantity }
        set { chosenMovedQuantity = min(max(newValue, 1), entryQuantity) }
    }

    package var movedQuantityRange: ClosedRange<Int> {
        1 ... entryQuantity
    }

    package var movedQuantityLabel: String {
        "À déplacer : \(movedQuantity) sur \(entryQuantity)"
    }

    private var entryQuantity: Int {
        if case let .edit(entry) = mode { Int(entry.quantity) } else { 1 }
    }

    private var binder: Binder? {
        binders.first { $0.id == binderID }
    }

    /// A binder of the menu.
    package struct BinderChoice: Equatable {
        package let id: String
        package let name: String
    }

    /// The binders of the menu: the player's, and the binder of the entry even when the binders
    /// are not read yet or their read failed.
    package var binderChoices: [BinderChoice] {
        let read = binders.map { BinderChoice(id: $0.id, name: $0.name) }
        guard case let .edit(entry) = mode, let current = entry.binder,
              !read.contains(where: { $0.id == current.id })
        else { return read }
        return [BinderChoice(id: current.id, name: current.name)] + read
    }

    /// The price of one copy in cents; nil when the field is empty or is not a positive amount.
    private var priceCents: Int? {
        EuroInput.cents(from: priceText)
    }

    private var isPriceEmpty: Bool {
        priceText.trimmingCharacters(in: .whitespaces).isEmpty
    }

    /// An addition needs an empty (no purchase) or positive price. An edit needs a change, and an
    /// empty (it clears the price of the entry) or positive price. A move always can.
    package var canSubmit: Bool {
        switch mode {
        case .add:
            return isPriceEmpty || priceCents != nil
        case let .edit(entry):
            if action == .move { return true }
            guard isPriceEmpty || priceCents != nil else { return false }
            return changes(of: entry).hasAny
        }
    }

    /// Reads the trend of each finish the sheet does not have, for the price to follow the finish.
    /// A failed read, or a card with no price, leaves that finish with no price.
    package func loadMissingTrends() async {
        guard case let .add(card) = mode else { return }
        for foil in [false, true] where trends[foil] == nil {
            guard let entries = try? await api.get_card_price_history(
                path: .init(set_code: card.setCode, collector_number: card.collectorNumber),
                query: .init(foil: foil)
            ).ok.body.json else { continue }
            trends[foil] = PriceHistorySeries.latest(in: entries).map { Int(clamping: $0.trend) }
        }
    }

    /// Reads the binders. An addition also reads the receiving binder, in parallel so the list
    /// does not wait for it, and opens on it when it is still in the list and the player has not
    /// chosen a binder meanwhile.
    package func loadBinders() async {
        async let receiving = receivingBinderID()
        // A failed read leaves "Sans binder" as the only choice.
        binders = await api.bindersOrEmpty()
        guard case .add = mode else { return }
        let receivingID = await receiving
        guard !hasChosenBinder else { return }
        chosenBinderID = binders.contains { $0.id == receivingID } ? receivingID : nil
    }

    /// The receiving binder of the player; `nil` when they have none or the setting is unreadable.
    private func receivingBinderID() async -> String? {
        guard case .add = mode else { return nil }
        return try? await api.get_receiving_binder().ok.body.json.binder?.id
    }

    /// Writes what the action says: adds, edits or moves. Returns whether it was accepted, so
    /// the sheet can close.
    package func submit() async -> Bool {
        guard canSubmit, !isWriting else { return false }
        switch mode {
        case let .add(card):
            return await write { try await self.add(card) }
        case let .edit(entry):
            if action == .move {
                return await write { try await self.move(entry) }
            }
            return await write { try await self.update(entry) }
        }
    }

    /// Returns whether the entry was removed, so the sheet can close.
    package func remove() async -> Bool {
        guard case let .edit(entry) = mode, !isWriting else { return false }
        return await write {
            _ = try await self.api.remove_collection_entry(path: .init(id: entry.id)).noContent
        }
    }

    private func add(_ card: CardBaseInfo) async throws {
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
    }

    private func update(_ entry: CollectionEntryDetail) async throws {
        let changed = changes(of: entry)
        // Cleared first: a finish change can merge the entry into another, and the clearing
        // would then reach the wrong price.
        if changed.clearsPrice {
            _ = try await api.clear_purchase_price(path: .init(id: entry.id)).ok
            entriesChangedDespiteError = true
            var cleared = entry
            cleared.purchase_price = nil
            mode = .edit(cleared)
        }
        guard changed.hasUpdate else { return }
        let body = Components.Schemas.UpdateCollectionEntryRequest(
            foil: changed.foil,
            purchase_price: changed.purchaseCents.map { Int32($0) },
            quantity: changed.quantity.map { Int32($0) }
        )
        _ = try await api.update_collection_entry(path: .init(id: entry.id), body: .json(body)).ok
    }

    private func move(_ entry: CollectionEntryDetail) async throws {
        let body = Components.Schemas.MoveCollectionEntryRequest(
            binder_id: binderID,
            quantity: Int32(movedQuantity)
        )
        _ = try await api.move_collection_entry(path: .init(id: entry.id), body: .json(body)).ok
    }

    private func write(_ operation: () async throws -> Void) async -> Bool {
        isWriting = true
        entriesChangedDespiteError = false
        defer { isWriting = false }
        do {
            try await operation()
            entriesChangedDespiteError = false
            return true
        } catch where APIError.isCancellation(error) {
            return false
        } catch {
            writeError = APIError.read(error).message
            return false
        }
    }
}

private extension CollectionEntrySheetViewModel {
    struct Changes {
        var foil: Bool?
        var purchaseCents: Int?
        var quantity: Int?
        var clearsPrice: Bool

        var hasUpdate: Bool {
            foil != nil || purchaseCents != nil || quantity != nil
        }

        var hasAny: Bool {
            hasUpdate || clearsPrice
        }
    }

    func changes(of entry: CollectionEntryDetail) -> Changes {
        Changes(
            foil: foil == entry.foil ? nil : foil,
            purchaseCents: priceCents == entry.purchase_price.map(Int.init) ? nil : priceCents,
            quantity: quantity == Int(entry.quantity) ? nil : quantity,
            clearsPrice: isPriceEmpty && entry.purchase_price != nil
        )
    }
}
