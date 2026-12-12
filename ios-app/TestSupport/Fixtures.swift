import APIClient
import ArcaneExchangeCore
import Foundation

/// A domain of its own per call: no test reads `.standard` or another test's writes.
func isolatedDefaults() -> UserDefaults {
    UserDefaults(suiteName: "ArcaneExchangeCoreTests.\(UUID().uuidString)")!
}

func card(_ id: String) -> CollectionCard {
    CollectionCard(
        collector_number: "001",
        foil: false,
        image_url: nil,
        language_code: "fr",
        name: "Card \(id)",
        rarity_code: "C",
        reserved: false,
        scryfall_id: id,
        set_code: "FDN"
    )
}

func searchCard(_ id: String) -> SearchCard {
    SearchCard(
        collector_number: "001",
        image_url: nil,
        name: "Card \(id)",
        offered_languages: [],
        owned_quantity: 0,
        owner_count: 1,
        rarity_code: "C",
        scryfall_id: id,
        set_code: "FDN",
        set_name: "Foundations"
    )
}

func testCard(foil: Bool = false) -> CardBaseInfo {
    CardBaseInfo(
        setCode: "FIN",
        collectorNumber: "243",
        languageCode: "fr",
        foil: foil,
        name: "The Soul Stone",
        rarityCode: "R"
    )
}

func offer(
    _ owner: String, reserved: Bool = false, foil: Bool = false, language: String = "EN"
) -> Components.Schemas.CardOfferResponse {
    Components.Schemas.CardOfferResponse(foil: foil, language_code: language, owner_username: owner, quantity: 1, reserved: reserved, selling_price: 500)
}

func offersPage(_ items: [Components.Schemas.CardOfferResponse], total: Int64, pageSize: Int32 = 20) -> Operations.get_card_offers.Output {
    .ok(.init(body: .json(.init(items: items, page: 0, page_size: pageSize, total: total))))
}
