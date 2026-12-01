import APIClient
import Testing

@testable import ArcaneExchangeCore

struct PurchaseContentLineTests {
    @Test("a content line opens the card detail with its identity, finish, rarity and both faces")
    func baseInfoCarriesTheLine() {
        let line = PurchaseContentLine(
            collector_number: "0013",
            foil: true,
            image_back_url: "/card-images/ECL_0013_FR_back.webp",
            image_url: "/card-images/ECL_0013_FR.webp",
            language_code: "FR",
            name: "Eirdu",
            quantity: 2,
            rarity_code: "M",
            set_code: "ECL",
            trend_cents: 1850
        )

        #expect(
            CardBaseInfo(line)
                == CardBaseInfo(
                    setCode: "ECL",
                    collectorNumber: "0013",
                    languageCode: "FR",
                    foil: true,
                    name: "Eirdu",
                    rarityCode: "M",
                    imagePath: "/card-images/ECL_0013_FR.webp",
                    imageBackPath: "/card-images/ECL_0013_FR_back.webp"
                )
        )
    }
}
