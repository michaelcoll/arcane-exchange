#if DEBUG
    import APIClient
    import ArcaneExchangeCore
    import Foundation

    /// Fixtures shared by the sealed purchase previews: a closed product with and without a Sealed
    /// value, opened products over two months (a gain, a loss), cards on both sides of 1 €.
    extension Purchase {
        /// Closed, with a Sealed value and so a profitability.
        static let previewClosedValued = Purchase(
            amount_cents: 499,
            cards_count: 0,
            id: "p-closed-valued",
            kind: .sealed_product,
            name: nil,
            product_type: .BOOSTER,
            profitability_basis: .sealed,
            profitability_cents: 120,
            profitability_percent: 24.1,
            purchased_on: "2026-11-13",
            set: .init(code: "FDN", name: "Foundations")
        )

        /// Closed, without a Sealed value: no profitability.
        static let previewClosedWithoutValue = Purchase(
            amount_cents: 3500,
            cards_count: 0,
            id: "p-closed-plain",
            kind: .sealed_product,
            name: "Display de la boutique",
            product_type: .DISPLAY,
            purchased_on: "2026-11-02",
            set: .init(code: "ECL", name: "Lorwyn Eclipsed")
        )

        /// Opened in November with a gain.
        static let previewOpenedGain = Purchase(
            amount_cents: 499,
            cards_count: 15,
            id: "p-opened-gain",
            kind: .sealed_product,
            name: nil,
            product_type: .BOOSTER,
            profitability_basis: .content,
            profitability_cents: 640,
            profitability_percent: 128.3,
            purchased_on: "2026-11-08",
            set: .init(code: "FDN", name: "Foundations")
        )

        /// Opened, without profitability: no card of its content has a trend price.
        static let previewOpenedWithoutValue = Purchase(
            amount_cents: 590,
            cards_count: 14,
            id: "p-opened-unknown",
            kind: .sealed_product,
            name: nil,
            product_type: .BOOSTER,
            purchased_on: "2026-11-05",
            set: .init(code: "FDN", name: "Foundations")
        )

        /// Offered and still closed: no price, no profitability without a Sealed value.
        static let previewClosedOffered = Purchase(
            amount_cents: 0,
            cards_count: 0,
            id: "p-closed-offered",
            kind: .sealed_product,
            name: nil,
            product_type: .PRERELEASE_PACK,
            purchased_on: "2026-11-01",
            set: .init(code: "ECL", name: "Lorwyn Eclipsed")
        )

        /// Offered and opened: the whole value is a gain, without a percentage.
        static let previewOpenedOffered = Purchase(
            amount_cents: 0,
            cards_count: 14,
            id: "p-opened-offered",
            kind: .sealed_product,
            name: nil,
            product_type: .BOOSTER,
            profitability_basis: .content,
            profitability_cents: 1230,
            purchased_on: "2026-11-04",
            set: .init(code: "FDN", name: "Foundations")
        )

        /// Offered and opened, no card of its content having a trend price.
        static let previewOpenedOfferedWithoutValue = Purchase(
            amount_cents: 0,
            cards_count: 14,
            id: "p-opened-offered-unknown",
            kind: .sealed_product,
            name: nil,
            product_type: .BOOSTER,
            purchased_on: "2026-11-03",
            set: .init(code: "FDN", name: "Foundations")
        )

        /// Opened in October with a loss.
        static let previewOpenedLoss = Purchase(
            amount_cents: 2500,
            cards_count: 40,
            id: "p-opened-loss",
            kind: .sealed_product,
            name: "Bundle du lancement",
            product_type: .BUNDLE,
            profitability_basis: .content,
            profitability_cents: -900,
            profitability_percent: -36,
            purchased_on: "2026-10-18",
            set: .init(code: "ECL", name: "Lorwyn Eclipsed")
        )
    }

    /// Cards of an opened product: 1 € or more, under 1 €, a quantity above one, a foil, no trend.
    extension PurchaseContentLine {
        static let previewLines: [PurchaseContentLine] = [
            PurchaseContentLine(
                collector_number: "0013",
                foil: true,
                language_code: "fr",
                name: "Eirdu, Carrier of Dawn // Isilu, Carrier of Twilight",
                quantity: 1,
                rarity_code: "M",
                set_code: "ECL",
                trend_cents: 1850
            ),
            PurchaseContentLine(
                collector_number: "0007",
                foil: false,
                language_code: "fr",
                name: "Brigid, Clachan's Heart // Brigid, Doun's Mind",
                quantity: 1,
                rarity_code: "R",
                set_code: "ECL",
                trend_cents: 210
            ),
            PurchaseContentLine(
                collector_number: "0087",
                foil: false,
                language_code: "fr",
                name: "Goblin Boarders",
                quantity: 3,
                rarity_code: "C",
                set_code: "FDN",
                trend_cents: 12
            ),
            PurchaseContentLine(
                collector_number: "0032",
                foil: false,
                language_code: "fr",
                name: "Repeal",
                quantity: 2,
                rarity_code: "U",
                set_code: "GPT",
                trend_cents: 95
            ),
            PurchaseContentLine(
                collector_number: "0123",
                foil: false,
                language_code: "fr",
                name: "Vampiric Tutor",
                quantity: 1,
                rarity_code: "R",
                set_code: "SOA",
                trend_cents: nil
            )
        ]
    }

    /// The Product references of a set, over three types.
    extension ProductReference {
        static let previewReferences: [ProductReference] = [
            ProductReference(id: "r-play", name: "Foundations Play Booster", product_type: .BOOSTER),
            ProductReference(id: "r-collector", name: "Foundations Collector Booster", product_type: .BOOSTER),
            ProductReference(id: "r-display", name: "Foundations Play Booster Display", product_type: .DISPLAY),
            ProductReference(id: "r-bundle", name: "Foundations Bundle", product_type: .BUNDLE)
        ]
    }
#endif
