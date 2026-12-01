import Foundation

/// What a screen knows of a card when it opens its detail: the Card's identity (set, collector
/// number, language), the finish to show, and what the header draws (name, rarity, artwork).
/// Nothing private travels with it — the detail loads the player's copies itself.
///
/// Every screen that shows a card builds one from what it already holds: `init(_: CollectionCard)`,
/// `init(_: SearchCard)`, `init(_: PurchaseContentLine)` and `init(_: TradeCard)`.
package struct CardBaseInfo: Hashable, Sendable {
    package let setCode: String
    package let collectorNumber: String
    package let languageCode: String
    package let foil: Bool
    package let name: String
    package let rarityCode: String
    /// Path of the front face, resolved by `CardArtwork.url(imagePath:)`.
    package let imagePath: String?
    /// Path of the back face of a double-faced card.
    package let imageBackPath: String?

    package init(
        setCode: String,
        collectorNumber: String,
        languageCode: String,
        foil: Bool,
        name: String,
        rarityCode: String,
        imagePath: String? = nil,
        imageBackPath: String? = nil
    ) {
        self.setCode = setCode
        self.collectorNumber = collectorNumber
        self.languageCode = languageCode
        self.foil = foil
        self.name = name
        self.rarityCode = rarityCode
        self.imagePath = imagePath
        self.imageBackPath = imageBackPath
    }

    package init(_ card: CollectionCard) {
        self.init(
            setCode: card.set_code,
            collectorNumber: card.collector_number,
            languageCode: card.language_code,
            foil: card.foil,
            name: card.name,
            rarityCode: card.rarity_code,
            imagePath: card.image_url,
            imageBackPath: card.image_back_url
        )
    }

    /// A search result has no language and no finish: it opens on the French card when the
    /// impression is offered in French, the English one otherwise, in foil when it only has a
    /// foil price.
    package init(_ card: SearchCard) {
        self.init(
            setCode: card.set_code,
            collectorNumber: card.collector_number,
            languageCode: card.offered_languages.contains("FR") ? "FR" : "EN",
            foil: card.isFoilOnly,
            name: card.displayName,
            rarityCode: card.rarity_code,
            imagePath: card.image_url,
            imageBackPath: card.image_back_url
        )
    }

    package init(_ line: PurchaseContentLine) {
        self.init(
            setCode: line.set_code,
            collectorNumber: line.collector_number,
            languageCode: line.language_code,
            foil: line.foil,
            name: line.name,
            rarityCode: line.rarity_code,
            imagePath: line.image_url,
            imageBackPath: line.image_back_url
        )
    }

    /// A line of a trade rail opens the detail of its own card, in its own language and finish.
    package init(_ card: TradeCard) {
        self.init(
            setCode: card.set_code,
            collectorNumber: card.collector_number,
            languageCode: card.language_code,
            foil: card.foil,
            name: card.name,
            rarityCode: card.rarity_code,
            imagePath: card.image_url,
            imageBackPath: card.image_back_url
        )
    }
}
