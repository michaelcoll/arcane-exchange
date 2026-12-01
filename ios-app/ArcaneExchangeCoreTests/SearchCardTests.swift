import APIClient
import Foundation
import Testing

@testable import ArcaneExchangeCore

struct SearchCardTests {
    private func impression(
        french: String? = nil,
        normal: Int32? = nil,
        foil: Int32? = nil,
        reserved: Bool? = nil,
        offeredLanguages: [String] = []
    ) -> SearchCard {
        SearchCard(
            collector_number: "246",
            foil_price_guide: foil.map { .init(trend: $0) },
            french_name: french,
            name: "Sol Ring",
            offered_languages: offeredLanguages,
            owned_quantity: 0,
            owner_count: 2,
            price_guide: normal.map { .init(trend: $0) },
            rarity_code: "R",
            reserved: reserved,
            scryfall_id: "abc",
            set_code: "LTR",
            set_name: "The Lord of the Rings"
        )
    }

    @Test func opensTheDetailWithTheBaseInfoOfTheResult() {
        let base = CardBaseInfo(impression(french: "Anneau solaire"))

        #expect(base.setCode == "LTR")
        #expect(base.collectorNumber == "246")
        #expect(base.rarityCode == "R")
        #expect(base.name == "Anneau solaire")
    }

    @Test func showsTheFrenchNameWhenThereIsOne() {
        #expect(impression(french: "Anneau solaire").displayName == "Anneau solaire")
        #expect(impression().displayName == "Sol Ring")
    }

    @Test func theReferencePriceIsTheNormalTrend() {
        let card = impression(normal: 500, foil: 900)

        #expect(card.referencePriceCents == 500)
        #expect(!card.isFoilOnly)
    }

    @Test func theReferencePriceIsTheFoilTrendWithoutANormalPrice() {
        let card = impression(foil: 900)

        #expect(card.referencePriceCents == 900)
        #expect(card.isFoilOnly)
    }

    @Test func anUnpricedImpressionHasNoReferencePrice() {
        let card = impression()

        #expect(card.referencePriceCents == nil)
        #expect(!card.isFoilOnly)
    }

    @Test func theDetailOpensOnTheEnglishCardInTheNormalFinish() {
        let base = CardBaseInfo(impression(french: "Anneau solaire", normal: 500, foil: 900))

        #expect(base.languageCode == "EN")
        #expect(!base.foil)
    }

    @Test func theDetailOpensOnTheFrenchCardWhenItIsOffered() {
        #expect(CardBaseInfo(impression(offeredLanguages: ["EN", "FR"])).languageCode == "FR")
        #expect(CardBaseInfo(impression(offeredLanguages: ["FR"])).languageCode == "FR")
    }

    @Test func theDetailOpensOnTheEnglishCardWhenFrenchIsNotOffered() {
        #expect(CardBaseInfo(impression(offeredLanguages: ["EN", "JA"])).languageCode == "EN")
        #expect(CardBaseInfo(impression(offeredLanguages: ["JA"])).languageCode == "EN")
        #expect(CardBaseInfo(impression(offeredLanguages: [])).languageCode == "EN")
    }

    @Test func theDetailOfAFoilOnlyImpressionOpensInFoil() {
        #expect(CardBaseInfo(impression(foil: 900)).foil)
    }
}
