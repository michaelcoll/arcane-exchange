import Foundation
import Testing

@testable import ArcaneExchangeCore

struct ScanBatchCorrectionTests {
    private func card(_ number: String, set: String = "MOM", language: CardLanguage = .french) -> RecognisedCard {
        RecognisedCard(impression: ImpressionId(set: set, number: number), language: language, rarity: "C", name: "Card \(number)",
                       frenchName: nil)
    }

    private func batch(_ cards: (RecognisedCard, foil: Bool)...) -> ScanBatch {
        var batch = ScanBatch()
        for (card, foil) in cards {
            _ = batch.addFromCamera(card, foil: foil)
        }
        return batch
    }

    @Test func changesTheLanguageOfALine() {
        var batch = batch((card("1"), false))

        batch.setLanguage(.english, ofLine: batch.lines[0].id)

        #expect(batch.lines.count == 1)
        #expect(batch.lines[0].language == .english)
        #expect(batch.lines[0].impression.number == "1")
    }

    @Test func showsTheNameInTheLanguageOfALine() {
        let elesh = RecognisedCard(impression: ImpressionId(set: "MOM", number: "1"), language: .english,
                                   rarity: "R", name: "Elesh Norn", frenchName: "Elesh Norn, Mère des Machines")
        var batch = batch((elesh, false))
        #expect(batch.lines[0].displayName == "Elesh Norn")

        batch.setLanguage(.french, ofLine: batch.lines[0].id)
        #expect(batch.lines[0].displayName == "Elesh Norn, Mère des Machines")

        batch.setLanguage(.japanese, ofLine: batch.lines[0].id)
        #expect(batch.lines[0].displayName == "Elesh Norn, Mère des Machines")
    }

    @Test func showsTheEnglishNameOfALineWithoutFrenchNameInAnyLanguage() {
        var batch = batch((card("1", language: .japanese), false))
        #expect(batch.lines[0].displayName == "Card 1")

        batch.setLanguage(.french, ofLine: batch.lines[0].id)
        #expect(batch.lines[0].displayName == "Card 1")
    }

    @Test func changesTheFinishOfALine() {
        var batch = batch((card("1"), false))

        batch.setFoil(true, ofLine: batch.lines[0].id)

        #expect(batch.lines[0].foil)
        #expect(batch.lines[0].quantity == 1)
    }

    @Test func keepsTheLinePlaceWhenItIsCorrected() {
        var batch = batch((card("1"), false), (card("2"), false), (card("3"), false))
        let middle = batch.lines[1].id

        batch.setLanguage(.german, ofLine: middle)

        #expect(batch.lines.map(\.impression.number) == ["3", "2", "1"])
    }

    @Test func mergesTwoLinesMadeIdenticalByACorrection() {
        var batch = batch((card("1", language: .english), false), (card("2"), false), (card("1"), false))
        batch.setQuantity(3, ofLine: batch.lines[2].id)
        let french = batch.lines[0].id

        batch.setLanguage(.english, ofLine: french)

        #expect(batch.lines.count == 2)
        let merged = batch.lines.first { $0.impression.number == "1" }
        #expect(merged?.language == .english)
        #expect(merged?.quantity == 4)
        #expect(batch.cardCount == 5)
    }

    @Test func capsAMergedLineAtTheMaximumQuantity() {
        var batch = batch((card("1", language: .english), false), (card("2"), false), (card("1"), false))
        batch.setQuantity(200, ofLine: batch.lines[2].id)
        batch.setQuantity(200, ofLine: batch.lines[0].id)

        batch.setLanguage(.english, ofLine: batch.lines[0].id)

        #expect(batch.lines.first { $0.impression.number == "1" }?.quantity == 255)
    }

    @Test func ignoresACorrectionOfAnUnknownLine() {
        var batch = batch((card("1"), false))
        let before = batch

        let unknown = ScanBatchLine.Key(impression: ImpressionId(set: "ZZZ", number: "9"), language: .english, foil: false)
        batch.setLanguage(.english, ofLine: unknown)
        batch.setFoil(true, ofLine: unknown)

        #expect(batch == before)
    }

    @Test func aCorrectionWithdrawsTheUndoOfTheLastCameraAdd() {
        var batch = batch((card("1"), false))

        batch.setFoil(true, ofLine: batch.lines[0].id)
        let undone = batch.undoLastCameraAdd()

        #expect(!undone)
        #expect(batch.cardCount == 1)
    }

    @Test func correctionsSurviveAnEncodingRoundTrip() throws {
        var batch = batch((card("1"), false))
        batch.setLanguage(.english, ofLine: batch.lines[0].id)
        batch.setFoil(true, ofLine: batch.lines[0].id)

        let decoded = try JSONDecoder().decode(ScanBatch.self, from: JSONEncoder().encode(batch))

        #expect(decoded == batch)
    }
}
