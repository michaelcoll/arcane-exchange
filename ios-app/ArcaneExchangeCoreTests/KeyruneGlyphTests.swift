import Testing

@testable import ArcaneExchangeCore

/// The expected codepoints are read off Keyrune's own `keyrune.css` (`.ss-{code}:before`).
struct KeyruneGlyphTests {
    @Test func aNewSetHasItsOwnSymbol() {
        #expect(KeyruneGlyph.glyph(forSetCode: "TRK") == "\u{ea23}")
    }

    @Test func anAliasDrawsTheSymbolItPointsTo() {
        #expect(KeyruneGlyph.glyph(forSetCode: "PSAL") == "\u{e909}")
    }

    @Test func anExistingSetHasItsOwnSymbol() {
        #expect(KeyruneGlyph.glyph(forSetCode: "MID") == "\u{e978}")
    }

    @Test func theCaseOfTheSetCodeIsIgnored() {
        #expect(KeyruneGlyph.glyph(forSetCode: "trk") == "\u{ea23}")
        #expect(KeyruneGlyph.glyph(forSetCode: "Trk") == "\u{ea23}")
    }

    @Test func anUnknownSetCodeDrawsTheGenericSymbol() {
        #expect(KeyruneGlyph.glyph(forSetCode: "ZZZ") == "\u{e684}")
    }
}
