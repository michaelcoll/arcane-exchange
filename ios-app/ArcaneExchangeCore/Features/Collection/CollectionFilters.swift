import APIClient
import Foundation

package typealias CollectionCard = Components.Schemas.CollectionCardResponse
package typealias RarityCode = Components.Schemas.RarityCodeParam
package typealias SetInfo = Components.Schemas.SetInfoResponse
package typealias SortField = Components.Schemas.SortByParam
package typealias SortDirection = Components.Schemas.SortDirParam

/// What `GET /collection` is asked for, minus the pagination the view model owns.
///
/// `Hashable` on purpose: the view drives reloads with `.task(id:)`, so any change here — a
/// rarity toggled, a different sort — re-runs the request without an explicit refresh call.
/// `Codable` so `CollectionFiltersStore` can keep it across launches.
package struct CollectionFilters: Hashable, Codable {
    package var rarities: Set<RarityCode> = []
    package var sets: Set<String> = []
    /// Binder ids, plus `noBinder` for the copies sitting in none. Only the Collection tab
    /// narrows by binder: a search never fills it.
    package var binders: Set<String> = []
    package var sortBy: SortField = .trend
    package var sortDir: SortDirection = .desc

    /// What the `binders` query parameter calls "the copies without a binder".
    package static let noBinder = "none"

    package init(
        rarities: Set<RarityCode> = [],
        sets: Set<String> = [],
        binders: Set<String> = [],
        sortBy: SortField = .trend,
        sortDir: SortDirection = .desc
    ) {
        self.rarities = rarities
        self.sets = sets
        self.binders = binders
        self.sortBy = sortBy
        self.sortDir = sortDir
    }

    /// Filters saved before the binders existed have no `binders` key: they are still restored.
    package init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        rarities = try container.decode(Set<RarityCode>.self, forKey: .rarities)
        sets = try container.decode(Set<String>.self, forKey: .sets)
        binders = try container.decodeIfPresent(Set<String>.self, forKey: .binders) ?? []
        sortBy = try container.decode(SortField.self, forKey: .sortBy)
        sortDir = try container.decode(SortDirection.self, forKey: .sortDir)
    }

    package var activeCount: Int {
        rarities.count + sets.count + binders.count
    }

    /// The `rarity` query parameter, in the schema's own order so the same selection always gives
    /// the same URL. `nil` when nothing narrows. Shared by `get_collection` and `search_cards`.
    package var rarityQuery: [RarityCode]? {
        rarities.isEmpty ? nil : RarityCode.allCases.filter(rarities.contains)
    }

    /// The `sets` query parameter: the codes sorted, comma-joined. `nil` when nothing narrows.
    package var setsQuery: String? {
        sets.isEmpty ? nil : sets.sorted().joined(separator: ",")
    }

    /// The `binders` query parameter: the ids sorted, comma-joined, `none` included. `nil` when
    /// nothing narrows.
    package var bindersQuery: String? {
        binders.isEmpty ? nil : binders.sorted().joined(separator: ",")
    }

    package mutating func clearAll() {
        rarities = []
        sets = []
        binders = []
    }

    /// Forgets the binders the player no longer has, and "no binder" when they have none left:
    /// a remembered binder can have been deleted since, and would blank the grid.
    package mutating func dropBinders(notIn owned: [Binder]) {
        var kept = Set(owned.map(\.id))
        if !owned.isEmpty {
            kept.insert(Self.noBinder)
        }
        binders.formIntersection(kept)
    }

    /// Forgets the sets the collection no longer holds — a remembered set can outlive a
    /// re-import, and would then blank the grid for no visible reason.
    package mutating func dropSets(notIn owned: [SetInfo]) {
        sets.formIntersection(owned.map(\.code))
    }
}

/// Local, device-only memory of the Collection tab's sort and filters, restored at launch and
/// wiped by `SignOutCleanup`: the sets filtered belong to the previous player's collection.
package struct CollectionFiltersStore {
    private let memory: DeviceMemory

    package init(defaults: UserDefaults = .standard) {
        memory = DeviceMemory(defaults: defaults)
    }

    /// The saved filters, or the defaults when nothing — or nothing readable — was saved.
    package func load() -> CollectionFilters {
        memory.read(CollectionFilters.self, for: PlayerKey.collectionFilters) ?? CollectionFilters()
    }

    package func save(_ filters: CollectionFilters) {
        memory.write(filters, for: PlayerKey.collectionFilters)
    }
}

package extension RarityCode {
    /// Plural labels, as the mockup's filter sheet lists them.
    var label: String {
        switch self {
        case .C: "Communes"
        case .U: "Peu communes"
        case .R: "Rares"
        case .M: "Mythiques"
        case .S: "Spéciales"
        }
    }
}

package extension SortDirection {
    /// The arrow, which is the only thing telling the two directions apart at a glance.
    var icon: String {
        switch self {
        case .desc: "arrow.down"
        case .asc: "arrow.up"
        }
    }

    var label: String {
        switch self {
        case .desc: "Décroissant"
        case .asc: "Croissant"
        }
    }
}

package extension SortField {
    /// The two sorts that mean something on a collection grid: what a card is worth, and when
    /// it was added. `avg` duplicates `trend`, `set_code`/`language_code` are filter facets.
    static let collectionOptions: [SortField] = [.trend, .added_at]

    var label: String {
        switch self {
        case .trend: "Valeur"
        case .avg: "Prix moyen"
        case .set_code: "Set"
        case .language_code: "Langue"
        case .added_at: "Ajout"
        }
    }
}

package enum CollectionCopy {
    package static func cardCount(_ count: Int) -> String {
        count > 1 ? "\(count) cartes" : "\(count) carte"
    }

    /// "42 cartes · triées par valeur" — the line above a sorted card grid.
    package static func sortedSummary(total: Int, sortBy: SortField) -> String {
        "\(cardCount(total)) · triées par \(sortBy.label.lowercased())"
    }

    /// "3 offres" / "1 offre" — the offers-list section header.
    package static func offerCount(_ count: Int) -> String {
        count > 1 ? "\(count) offres" : "\(count) offre"
    }

    /// Shown where a card has no offer: the "Offres" section and screen.
    package static let noOffers = "Personne d'autre ne propose cette carte pour l'instant."

    /// "2 disponibles · 1 réservée" — the "Offres" section header, which splits the
    /// copies that can be asked for from those already locked into an accepted trade.
    package static func offerAvailability(available: Int, reserved: Int) -> String {
        let head = available > 1 ? "\(available) disponibles" : "\(available) disponible"
        guard reserved > 0 else { return head }
        return reserved > 1 ? "\(head) · \(reserved) réservées" : "\(head) · \(reserved) réservée"
    }

    /// The value on the "Raretés" row of the filter menu: nothing picked means no restriction,
    /// so it reads "Toutes" rather than "0".
    package static func raritySelection(selected: Int) -> String {
        selected > 0 ? "\(selected) sur \(RarityCode.allCases.count)" : "Toutes"
    }

    /// The value on the "Binders…" row of the filter menu.
    package static func binderFilterValue(selected: Int) -> String {
        selected > 1 ? "\(selected) choisis" : selected == 1 ? "1 choisi" : "Tous"
    }
}

/// The sets sheet's search field. Purely on-device: the screen already holds the sets of its
/// cards (`list_sets` or `search_card_sets`), so narrowing that list needs no request.
package enum SetSearch {
    /// Keeps the sets whose name or code matches, ignoring case and accents. A blank query
    /// keeps them all.
    package static func filter(_ sets: [SetInfo], matching query: String) -> [SetInfo] {
        let needle = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !needle.isEmpty else { return sets }
        return sets.filter { matches($0.name, needle) || matches($0.code, needle) }
    }

    private static func matches(_ value: String, _ needle: String) -> Bool {
        value.range(of: needle, options: [.caseInsensitive, .diacriticInsensitive]) != nil
    }
}
