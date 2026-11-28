import Foundation
import Testing

@testable import ArcaneExchangeCore

struct ImpressionIdTests {
    @Test func upperCasesTheSet() {
        #expect(ImpressionId(set: "mom", number: "123") == ImpressionId(set: "MOM", number: "123"))
        #expect(ImpressionId(set: "mom", number: "123").set == "MOM")
    }

    @Test func upperCasesTheSetWhenDecoded() throws {
        let json = Data(#"{"set":"mom","number":"123"}"#.utf8)

        let id = try JSONDecoder().decode(ImpressionId.self, from: json)

        #expect(id == ImpressionId(set: "MOM", number: "123"))
    }

    @Test func readsALineInTheFlatSavedShape() throws {
        let json = Data("""
        {"set":"MOM","number":"123","language":"FR","foil":true,"quantity":2,
         "rarity":"R","name":"Elesh Norn"}
        """.utf8)

        let line = try JSONDecoder().decode(ScanBatchLine.self, from: json)

        #expect(line.impression == ImpressionId(set: "MOM", number: "123"))
        #expect(line.language == .french)
        #expect(line.foil)
        #expect(line.quantity == 2)
    }

    @Test func keepsTheSavedShapeOfALine() throws {
        var batch = ScanBatch()
        batch.addFromCamera(
            RecognisedCard(impression: ImpressionId(set: "MOM", number: "123"), language: .french, rarity: "R",
                           name: "Elesh Norn", frenchName: nil),
            foil: false
        )

        let data = try JSONEncoder().encode(batch.lines[0])
        let object = try #require(try JSONSerialization.jsonObject(with: data) as? [String: Any])

        #expect(object["set"] as? String == "MOM")
        #expect(object["number"] as? String == "123")
        #expect(object["impression"] == nil)
    }
}
