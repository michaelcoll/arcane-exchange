import Foundation
import SwiftUI
import Testing

@testable import ArcaneExchangeCore

private func card(trend: Int32?, quantity: Int32 = 1) -> TradeCard {
    TradeCard(
        collector_number: "243",
        foil: false,
        language_code: "fr",
        name: "The Soul Stone",
        price_guide: trend.map { .init(avg: nil, low: nil, trend: $0) },
        quantity: quantity,
        rarity_code: "R",
        scryfall_id: "7a79190f-de60-4eb6-b925-594eb76ca8c3",
        set_code: "FIN"
    )
}

struct TradeStatusTests {
    @Test func narrowsTheApiStringAndFallsBackToPending() {
        #expect(TradeStatus(apiValue: "FULLY_ACCEPTED") == .fullyAccepted)
        // The API types `status` as a plain string; anything unknown must not crash the screen.
        #expect(TradeStatus(apiValue: "SOMETHING_ELSE") == .pending)
    }

    @Test func cardsAreReservedFromTheFirstAcceptanceUntilTheExchangeIsConfirmed() {
        #expect(TradeStatus.oneAccepted.isReserved)
        #expect(TradeStatus.fullyAccepted.isReserved)
        #expect(!TradeStatus.pending.isReserved)
        #expect(!TradeStatus.completed.isReserved)
    }

    @Test func anActiveTradeIsNeitherCompletedNorInAnEndState() {
        #expect(TradeStatus.allCases.filter(\.isActive) == [.pending, .oneAccepted, .fullyAccepted])
    }

    /// A completed trade still waits for the parties' ratings, so it stays in « En cours ».
    @Test func theOngoingTabAlsoHoldsCompletedTrades() {
        #expect(TradeStatus.allCases.filter(\.isShownInOngoing)
            == [.pending, .oneAccepted, .fullyAccepted, .completed])
    }

    @Test func abandonedIsNotAStepOfTheLifecycle() {
        #expect(TradeStatus.abandoned.lifecycleIndex == nil)
        #expect(TradeStatus.pending.lifecycleIndex == 0)
        #expect(TradeStatus.closed.lifecycleIndex == 4)
    }

    @Test func aTradeInProgressIsPrimaryAndALockedOneSecondary() {
        #expect(TradeStatus.pending.tint == Palette.primary)
        #expect(TradeStatus.oneAccepted.tint == Palette.primary)
        #expect(TradeStatus.pending.ink == Palette.primaryInk)
        #expect(TradeStatus.pending.onTint == Palette.onPrimary)
        // Both sides committed: the cards are reserved for the other player, the exchange's role.
        #expect(TradeStatus.fullyAccepted.tint == Palette.secondary)
        #expect(TradeStatus.fullyAccepted.ink == Palette.secondaryInk)
        #expect(TradeStatus.fullyAccepted.onTint == Palette.onSecondary)
    }
}

struct TradeSideTests {
    @Test func whatIGiveIsNeutral() {
        // SwiftUI's label color, not the `Palette.primary` accent.
        #expect(TradeSide.give.valueTint == Color.primary)
        #expect(TradeSide.give.ownerTint == nil)
    }

    @Test func whatIReceiveAndThePartnerAreSecondary() {
        #expect(TradeSide.receive.valueTint == Palette.secondary)
        #expect(TradeSide.receive.ownerTint == Palette.secondary)
    }
}

struct TradeBalanceTests {
    @Test func totalsTrendPriceTimesQuantityAndIgnoresUnpricedCards() {
        #expect(TradeBalance.total(of: [card(trend: 900, quantity: 2), card(trend: nil)]) == 1800)
        #expect(TradeBalance.total(of: []) == 0)
    }

    @Test func aDifferenceUnderThreeEurosReadsAsEven() {
        let balance = TradeBalance(give: [card(trend: 1000)], get: [card(trend: 1200)])
        #expect(balance.isEven)
        #expect(balance.verdict == "Équilibré")
        #expect(balance.settlementLabel == nil)
    }

    @Test func theUserOwesWhenTheCardsComingInAreWorthMore() {
        let balance = TradeBalance(give: [card(trend: 1900)], get: [card(trend: 4000)])
        #expect(balance.diffCents == 2100)
        #expect(!balance.isEven)
        #expect(balance.verdict.hasPrefix("Tu dois"))
        #expect(balance.settlementLabel?.hasPrefix("payer") == true)
    }

    @Test func theUserIsOwedWhenTheCardsGoingOutAreWorthMore() {
        let balance = TradeBalance(give: [card(trend: 4000)], get: [card(trend: 1900)])
        #expect(balance.diffCents == -2100)
        #expect(balance.verdict.hasPrefix("On te doit"))
        #expect(balance.settlementLabel?.hasPrefix("recevoir") == true)
    }

    @Test func anEmptyTradeSplitsTheBarDownTheMiddle() {
        #expect(TradeBalance(give: [], get: []).receivedShare == 0.5)
        #expect(TradeBalance(give: [card(trend: 1000)], get: [card(trend: 3000)]).receivedShare == 0.75)
    }
}

struct TradeCopyTests {
    @Test func parsesTheApiTimestampWithOrWithoutFractionalSeconds() {
        #expect(TradeTimestamp.date(from: "2026-09-03T10:15:30.123Z") != nil)
        #expect(TradeTimestamp.date(from: "2026-09-03T10:15:30Z") != nil)
        #expect(TradeTimestamp.date(from: "pas une date") == nil)
        #expect(TradesCopy.relativeDate(from: "pas une date") == "")
    }

    @Test func formatsTheRelativeDateInFrench() {
        let thirtyMinutesAgo = ISO8601DateFormatter().string(from: Date(timeIntervalSinceNow: -1800))
        #expect(TradesCopy.relativeDate(from: thirtyMinutesAgo).hasPrefix("il y a"))
    }

    /// Guards the app's `DEVELOPMENT_LANGUAGE`: left at XcodeGen's `en`, iOS resolves the app's
    /// language to English and system sheets read "Cancel" on a French device. Read from the
    /// manifest: the test process has no app Info.plist to ask.
    @Test func theAppsLanguageIsFrench() throws {
        let manifest = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent().deletingLastPathComponent()
            .appendingPathComponent("project.yml")
        #expect(try String(contentsOf: manifest, encoding: .utf8).contains("DEVELOPMENT_LANGUAGE: fr"))
    }

    @Test func pluralisesTheCardCount() {
        #expect(TradesCopy.cardCount(1) == "1 carte")
        #expect(TradesCopy.cardCount(3) == "3 cartes")
    }

    @Test func spellsOutTheCashOwedBeforeAccepting() {
        #expect(TradesCopy.settlementSentence("payer 21 €") == "Tu t'engages à payer 21 € en main propre. ")
    }

    @Test func saysNoCashChangesHandsWhenTheSidesAreEven() {
        #expect(TradesCopy.settlementSentence(nil) == "Les valeurs sont équivalentes, aucun règlement. ")
    }

    @Test func identifiesACardLineByItsFourKeyFields() {
        #expect(card(trend: 900).lineID == "FIN-243-fr-false")
    }
}

struct TradeCardBaseInfoTests {
    @Test func opensTheDetailOnTheCardOfTheLine() {
        let line = TradeCard(
            collector_number: "243",
            foil: true,
            image_back_url: "/card-images/FIN_243_FR_back.webp",
            image_url: "/card-images/FIN_243_FR.webp",
            language_code: "FR",
            name: "The Soul Stone",
            quantity: 2,
            rarity_code: "M",
            scryfall_id: "7a79190f-de60-4eb6-b925-594eb76ca8c3",
            set_code: "FIN"
        )

        let base = CardBaseInfo(line)

        #expect(base == CardBaseInfo(
            setCode: "FIN",
            collectorNumber: "243",
            languageCode: "FR",
            foil: true,
            name: "The Soul Stone",
            rarityCode: "M",
            imagePath: "/card-images/FIN_243_FR.webp",
            imageBackPath: "/card-images/FIN_243_FR_back.webp"
        ))
    }
}
