use crate::domain::card::{CardId, ImpressionId};
use crate::domain::card_image::CardImage;
use crate::domain::error::FunctionalError;
use crate::domain::language_code::LanguageCode;
use crate::domain::product_reference::ProductReference;
use crate::domain::rarity_code::RarityCode;
use crate::domain::set_name::{SetCode, SetName};
use chrono::NaiveDate;
use std::fmt::{Display, Formatter};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PurchaseId(pub Uuid);

impl Display for PurchaseId {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// The purchase price of one copy of a card, in cents: strictly positive. Signed on the way in so
/// a zero or negative price fails with `invalid_purchase_price` (400) instead of a JSON extractor
/// rejection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PurchasePrice(u32);

impl PurchasePrice {
    pub fn try_new(cents: i32) -> Result<Self, FunctionalError> {
        match u32::try_from(cents) {
            Ok(cents) if cents > 0 => Ok(Self(cents)),
            _ => Err(FunctionalError::InvalidPurchasePrice),
        }
    }

    pub fn cents(self) -> u32 {
        self.0
    }
}

/// The amount of a Purchase, in cents: never negative, and 0 for an offered sealed product only
/// ([`PurchaseKind::check_amount`]). Signed on the way in, like [`PurchasePrice`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PurchaseAmount(u32);

impl PurchaseAmount {
    pub fn try_new(cents: i32) -> Result<Self, FunctionalError> {
        u32::try_from(cents)
            .map(Self)
            .map_err(|_| FunctionalError::InvalidPurchasePrice)
    }

    pub fn cents(self) -> u32 {
        self.0
    }

    /// Whether nothing was paid: the product was offered.
    pub fn is_offered(self) -> bool {
        self.0 == 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SealedProductType {
    Booster,
    Display,
    Bundle,
    PrereleasePack,
    PreconstructedDeck,
}

impl SealedProductType {
    /// The value stored in `purchase.product_type`.
    pub fn as_str(self) -> &'static str {
        match self {
            SealedProductType::Booster => "BOOSTER",
            SealedProductType::Display => "DISPLAY",
            SealedProductType::Bundle => "BUNDLE",
            SealedProductType::PrereleasePack => "PRERELEASE_PACK",
            SealedProductType::PreconstructedDeck => "PRECONSTRUCTED_DECK",
        }
    }

    pub fn from_str_opt(value: &str) -> Option<Self> {
        match value {
            "BOOSTER" => Some(SealedProductType::Booster),
            "DISPLAY" => Some(SealedProductType::Display),
            "BUNDLE" => Some(SealedProductType::Bundle),
            "PRERELEASE_PACK" => Some(SealedProductType::PrereleasePack),
            "PRECONSTRUCTED_DECK" => Some(SealedProductType::PreconstructedDeck),
            _ => None,
        }
    }
}

/// The optional free-text name of a sealed product: trimmed, and absent when blank.
pub fn normalize_sealed_product_name(name: Option<&str>) -> Option<String> {
    name.map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
}

/// A card bought on its own, as a Purchase shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PurchasedCard {
    pub id: CardId,
    pub name: String,
    pub set: SetName,
    /// `None` while the card's image is pending.
    pub image: Option<CardImage>,
}

/// The Card a list of Purchases is narrowed to: an Impression, in one language or, without
/// `language_code`, in any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PurchaseImpressionFilter {
    pub impression: ImpressionId,
    pub language_code: Option<LanguageCode>,
}

/// The kind of Purchase a list is narrowed to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PurchaseKindFilter {
    SealedProduct,
    SingleCard,
}

impl PurchaseKindFilter {
    /// The value of the `purchase.kind` column.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SealedProduct => "sealed_product",
            Self::SingleCard => "single_card",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PurchaseKind {
    SealedProduct {
        product_type: SealedProductType,
        name: Option<String>,
        set: SetName,
        /// The Product reference the purchase is linked to, when it is.
        product_reference_id: Option<Uuid>,
        /// Whether the platform stores an image of the Product reference it is linked to.
        has_product_image: bool,
    },
    /// The card, finish and quantity added with a purchase price.
    SingleCard {
        card: PurchasedCard,
        foil: bool,
        quantity: u32,
    },
}

impl PurchaseKind {
    /// # Errors
    ///
    /// [`FunctionalError::InvalidPurchasePrice`] for an amount of 0 on a single card: only a
    /// sealed product can have been offered.
    pub fn check_amount(&self, amount: PurchaseAmount) -> Result<(), FunctionalError> {
        match self {
            Self::SingleCard { .. } if amount.is_offered() => {
                Err(FunctionalError::InvalidPurchasePrice)
            }
            Self::SingleCard { .. } | Self::SealedProduct { .. } => Ok(()),
        }
    }
}

/// The single card Purchase an addition with a purchase price records: the copies of the card
/// added, dated the day they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NewSingleCardPurchase {
    pub price_per_copy: PurchasePrice,
    /// What the Purchase cost: the price of a copy times the copies.
    pub amount: PurchaseAmount,
    pub purchased_on: NaiveDate,
}

impl NewSingleCardPurchase {
    /// # Errors
    ///
    /// [`FunctionalError::InvalidPurchasePrice`] when the amount does not fit what a Purchase
    /// stores.
    pub fn try_new(
        price_per_copy: PurchasePrice,
        quantity: u8,
        purchased_on: NaiveDate,
    ) -> Result<Self, FunctionalError> {
        // `PurchasePrice` checks the total: a single card is never offered.
        let amount = i32::try_from(u64::from(price_per_copy.cents()) * u64::from(quantity))
            .map_err(|_| FunctionalError::InvalidPurchasePrice)
            .and_then(PurchasePrice::try_new)
            .map(|total| PurchaseAmount(total.cents()))?;

        Ok(Self {
            price_per_copy,
            amount,
            purchased_on,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Purchase {
    pub id: PurchaseId,
    pub kind: PurchaseKind,
    pub amount: PurchaseAmount,
    pub purchased_on: NaiveDate,
}

/// What describes a sealed product a player records: a Product reference, or what they typed when
/// none matches theirs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SealedProductSource {
    Reference(Uuid),
    Manual {
        product_type: SealedProductType,
        set_code: SetCode,
        name: Option<String>,
    },
}

/// What a player asks to record as a sealed product, before its amount and name are checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealedProductRequest {
    pub source: SealedProductSource,
    pub amount_cents: i32,
    pub purchased_on: NaiveDate,
}

/// What a player asks to change on a Purchase, before its amount and name are checked: what is
/// `None` is kept.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct PurchaseEditRequest {
    pub amount_cents: Option<i32>,
    pub purchased_on: Option<NaiveDate>,
    pub product_type: Option<SealedProductType>,
    pub set_code: Option<SetCode>,
    /// An empty or blank name clears the stored one.
    pub name: Option<String>,
    /// The Product reference to link or switch to: its type, set and name replace the Purchase's.
    pub product_reference_id: Option<Uuid>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewSealedProduct {
    pub product_type: SealedProductType,
    pub set_code: SetCode,
    pub name: Option<String>,
    pub product_reference_id: Option<Uuid>,
    pub amount: PurchaseAmount,
    pub purchased_on: NaiveDate,
}

/// The fields of a Purchase an edit replaces: what is `None` is kept.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct PurchaseChanges {
    pub amount: Option<PurchaseAmount>,
    pub purchased_on: Option<NaiveDate>,
    pub product_type: Option<SealedProductType>,
    pub set_code: Option<SetCode>,
    /// `Some(None)` clears the name, `None` keeps it.
    pub name: Option<Option<String>>,
    pub product_reference_id: Option<Uuid>,
}

/// The type, set and name a Purchase copies from the Product reference it is linked to, and the
/// link itself.
struct ReferenceCopy {
    product_type: SealedProductType,
    set_code: SetCode,
    name: String,
    product_reference_id: Uuid,
}

impl From<ProductReference> for ReferenceCopy {
    fn from(reference: ProductReference) -> Self {
        Self {
            product_type: reference.product_type,
            set_code: reference.set_code,
            name: reference.name,
            product_reference_id: reference.id,
        }
    }
}

impl NewSealedProduct {
    /// A sealed product linked to `reference`, which gives its type, set and name.
    pub fn from_reference(
        reference: ProductReference,
        amount: PurchaseAmount,
        purchased_on: NaiveDate,
    ) -> Self {
        let copy = ReferenceCopy::from(reference);
        Self {
            product_type: copy.product_type,
            set_code: copy.set_code,
            name: Some(copy.name),
            product_reference_id: Some(copy.product_reference_id),
            amount,
            purchased_on,
        }
    }
}

impl PurchaseChanges {
    /// Links the Purchase to `reference`, whose type, set and name replace its own.
    pub fn link_to(&mut self, reference: ProductReference) {
        let copy = ReferenceCopy::from(reference);
        self.product_type = Some(copy.product_type);
        self.set_code = Some(copy.set_code);
        self.name = Some(Some(copy.name));
        self.product_reference_id = Some(copy.product_reference_id);
    }
}

/// A line of the content of a Purchase: a card in a finish, with the quantity it brought.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PurchaseContentLine {
    pub card_id: CardId,
    pub name: String,
    pub rarity_code: RarityCode,
    pub image: Option<CardImage>,
    pub foil: bool,
    pub quantity: u32,
    /// The current Cardmarket trend price of the card in its finish, in cents, read when the
    /// Purchase is read and never stored. `None` when Cardmarket has none.
    pub trend_cents: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PurchaseDetail {
    pub purchase: Purchase,
    pub content: Vec<PurchaseContentLine>,
    /// The Sealed value of the product, in cents: the current Cardmarket trend price of its
    /// Product reference, read when the Purchase is read and never stored. `None` when the
    /// Purchase is not linked, or the reference has no Cardmarket price.
    pub sealed_value_cents: Option<u32>,
}

/// What a Profitability compares the amount of a Purchase to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfitabilityBasis {
    /// The Sealed value, while the content is empty.
    Sealed,
    /// The value of the content, from the first line.
    Content,
}

/// The Profitability of a Purchase: its current value minus its amount.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Profitability {
    pub basis: ProfitabilityBasis,
    /// Positive when the value is above what was paid.
    pub cents: i64,
    /// `cents` as a percentage of the amount of the Purchase. `None` for an offered product.
    pub percent: Option<f64>,
}

impl Profitability {
    /// The Profitability of a Purchase of `amount`: on the value of the content from the first
    /// line, on the Sealed value while the content is empty. `None` for a closed product without
    /// Sealed value, and for a content whose value is unknown (`content_value_cents` is `None`),
    /// which does not fall back on the Sealed value.
    fn read(
        amount: PurchaseAmount,
        has_content: bool,
        content_value_cents: Option<u64>,
        sealed_value_cents: Option<u32>,
    ) -> Option<Self> {
        let (basis, value_cents) = if has_content {
            (ProfitabilityBasis::Content, content_value_cents?)
        } else {
            (ProfitabilityBasis::Sealed, u64::from(sealed_value_cents?))
        };
        let amount_cents = f64::from(amount.cents());
        let cents = value_cents as i64 - amount_cents as i64;

        Some(Self {
            basis,
            cents,
            percent: (!amount.is_offered()).then_some(cents as f64 * 100.0 / amount_cents),
        })
    }
}

/// What a list of Purchases shows of a sealed product Purchase, read with it and never stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PurchaseSummary {
    /// The cards attached to the Purchase, counting the quantities.
    pub cards_count: u32,
    /// Like [`PurchaseDetail::content_value_cents`], but `None` when no line has a trend price,
    /// an empty content included.
    pub content_value_cents: Option<u64>,
    /// Like [`PurchaseDetail::sealed_value_cents`].
    pub sealed_value_cents: Option<u32>,
}

/// A Purchase of a list. `summary` is `None` for a single card Purchase.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PurchaseListItem {
    pub purchase: Purchase,
    pub summary: Option<PurchaseSummary>,
}

impl PurchaseListItem {
    /// The same Profitability as [`PurchaseDetail::profitability`]. `None` for a single card
    /// Purchase.
    pub fn profitability(&self) -> Option<Profitability> {
        let summary = self.summary.as_ref()?;
        Profitability::read(
            self.purchase.amount,
            summary.cards_count > 0,
            summary.content_value_cents,
            summary.sealed_value_cents,
        )
    }
}

impl PurchaseDetail {
    /// The sum of the quantities times the trend price of the lines that have one, in cents.
    pub fn content_value_cents(&self) -> u64 {
        self.content
            .iter()
            .filter_map(|line| {
                line.trend_cents
                    .map(|trend| u64::from(trend) * u64::from(line.quantity))
            })
            .sum()
    }

    /// How many lines have no trend price, so are left out of the value.
    pub fn lines_without_trend(&self) -> u32 {
        self.content
            .iter()
            .filter(|line| line.trend_cents.is_none())
            .count() as u32
    }

    /// The Profitability of the Purchase: on the value of the content from the first line, on the
    /// Sealed value while the content is empty. `None` for a closed product without Sealed value,
    /// and for an opened one whose lines all lack a trend price.
    pub fn profitability(&self) -> Option<Profitability> {
        let is_value_known = self.content.iter().any(|line| line.trend_cents.is_some());
        Profitability::read(
            self.purchase.amount,
            !self.content.is_empty(),
            is_value_known.then(|| self.content_value_cents()),
            self.sealed_value_cents,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn line(quantity: u32, trend_cents: Option<u32>) -> PurchaseContentLine {
        PurchaseContentLine {
            card_id: CardId::new("FDN", "1", LanguageCode::EN),
            name: "Card".to_string(),
            rarity_code: RarityCode::C,
            image: None,
            foil: false,
            quantity,
            trend_cents,
        }
    }

    fn detail(amount: i32, content: Vec<PurchaseContentLine>) -> PurchaseDetail {
        detail_with_sealed_value(amount, content, None)
    }

    fn detail_with_sealed_value(
        amount: i32,
        content: Vec<PurchaseContentLine>,
        sealed_value_cents: Option<u32>,
    ) -> PurchaseDetail {
        PurchaseDetail {
            purchase: Purchase {
                id: PurchaseId(Uuid::nil()),
                kind: PurchaseKind::SealedProduct {
                    product_type: SealedProductType::Booster,
                    name: None,
                    set: SetName {
                        code: SetCode::new("FDN"),
                        name: "Foundations".to_string(),
                    },
                    product_reference_id: None,
                    has_product_image: false,
                },
                amount: PurchaseAmount::try_new(amount).unwrap(),
                purchased_on: NaiveDate::from_ymd_opt(2026, 11, 13).unwrap(),
            },
            content,
            sealed_value_cents,
        }
    }

    #[test]
    fn value_sums_quantity_times_trend_and_skips_lines_without_trend() {
        let detail = detail(
            500,
            vec![line(2, Some(100)), line(1, Some(350)), line(3, None)],
        );

        assert_eq!(detail.content_value_cents(), 550);
        assert_eq!(detail.lines_without_trend(), 1);
    }

    #[test]
    fn profitability_reads_the_content_from_the_first_line() {
        let detail = detail_with_sealed_value(
            500,
            vec![line(2, Some(100)), line(1, Some(350)), line(3, None)],
            Some(9_000),
        );

        assert_eq!(
            detail.profitability(),
            Some(Profitability {
                basis: ProfitabilityBasis::Content,
                cents: 50,
                percent: Some(10.0),
            })
        );
    }

    #[test]
    fn profitability_is_negative_when_the_content_is_worth_less_than_the_amount() {
        let detail = detail(400, vec![line(1, Some(100))]);

        assert_eq!(
            detail.profitability(),
            Some(Profitability {
                basis: ProfitabilityBasis::Content,
                cents: -300,
                percent: Some(-75.0),
            })
        );
    }

    #[test]
    fn a_closed_product_reads_its_profitability_on_the_sealed_value() {
        let detail = detail_with_sealed_value(400, vec![], Some(500));

        assert_eq!(
            detail.profitability(),
            Some(Profitability {
                basis: ProfitabilityBasis::Sealed,
                cents: 100,
                percent: Some(25.0),
            })
        );
    }

    #[test]
    fn a_closed_product_without_sealed_value_has_no_profitability() {
        assert_eq!(detail(400, vec![]).profitability(), None);
    }

    #[test]
    fn an_opened_product_without_any_trend_price_has_no_profitability() {
        let detail = detail_with_sealed_value(400, vec![line(2, None), line(1, None)], Some(500));

        assert_eq!(detail.profitability(), None);
    }

    #[test]
    fn a_single_trend_price_is_enough_to_read_the_profitability_in_the_list_as_in_the_detail() {
        let detail = detail(400, vec![line(2, None), line(1, Some(100))]);
        let listed = list_item(Some(PurchaseSummary {
            cards_count: 3,
            content_value_cents: Some(100),
            sealed_value_cents: None,
        }));
        let expected = Some(Profitability {
            basis: ProfitabilityBasis::Content,
            cents: -300,
            percent: Some(-75.0),
        });

        assert_eq!(detail.profitability(), expected);
        assert_eq!(listed.profitability(), expected);
    }

    #[test]
    fn an_opened_list_item_without_any_trend_price_has_no_profitability() {
        let unknown = list_item(Some(PurchaseSummary {
            cards_count: 3,
            content_value_cents: None,
            sealed_value_cents: Some(500),
        }));

        assert_eq!(unknown.profitability(), None);
    }

    fn list_item(summary: Option<PurchaseSummary>) -> PurchaseListItem {
        PurchaseListItem {
            purchase: detail(400, vec![]).purchase,
            summary,
        }
    }

    #[test]
    fn a_list_item_reads_the_same_profitability_as_the_detail() {
        let closed = list_item(Some(PurchaseSummary {
            cards_count: 0,
            content_value_cents: None,
            sealed_value_cents: Some(500),
        }));
        let opened = list_item(Some(PurchaseSummary {
            cards_count: 3,
            content_value_cents: Some(99),
            sealed_value_cents: Some(500),
        }));

        assert_eq!(
            closed.profitability(),
            detail_with_sealed_value(400, vec![], Some(500)).profitability()
        );
        assert_eq!(
            opened.profitability(),
            detail_with_sealed_value(400, vec![line(3, Some(33))], Some(500)).profitability()
        );
    }

    #[test]
    fn a_closed_list_item_without_sealed_value_or_a_single_card_has_no_profitability() {
        let unpriced = list_item(Some(PurchaseSummary {
            cards_count: 0,
            content_value_cents: None,
            sealed_value_cents: None,
        }));

        assert_eq!(unpriced.profitability(), None);
        assert_eq!(list_item(None).profitability(), None);
    }

    #[test]
    fn a_price_must_be_strictly_positive() {
        for cents in [0, -1, i32::MIN] {
            assert_eq!(
                PurchasePrice::try_new(cents),
                Err(FunctionalError::InvalidPurchasePrice)
            );
        }
        assert_eq!(PurchasePrice::try_new(1).unwrap().cents(), 1);
    }

    #[test]
    fn a_purchase_amount_is_never_negative() {
        for cents in [-1, i32::MIN] {
            assert_eq!(
                PurchaseAmount::try_new(cents),
                Err(FunctionalError::InvalidPurchasePrice)
            );
        }
        assert_eq!(PurchaseAmount::try_new(0).unwrap().cents(), 0);
        assert_eq!(
            PurchaseAmount::try_new(i32::MAX).unwrap().cents(),
            i32::MAX as u32
        );
    }

    #[test]
    fn only_a_sealed_product_can_have_been_offered() {
        let offered = PurchaseAmount::try_new(0).unwrap();
        let paid = PurchaseAmount::try_new(1).unwrap();
        let sealed = detail(400, vec![]).purchase.kind;
        let single = PurchaseKind::SingleCard {
            card: PurchasedCard {
                id: CardId::new("FDN", "1", LanguageCode::EN),
                name: "Card".to_string(),
                set: SetName {
                    code: SetCode::new("FDN"),
                    name: "Foundations".to_string(),
                },
                image: None,
            },
            foil: false,
            quantity: 1,
        };

        assert_eq!(sealed.check_amount(offered), Ok(()));
        assert_eq!(single.check_amount(paid), Ok(()));
        assert_eq!(
            single.check_amount(offered),
            Err(FunctionalError::InvalidPurchasePrice)
        );
    }

    #[test]
    fn an_offered_product_has_its_whole_value_as_profitability_without_percentage() {
        let closed = detail_with_sealed_value(0, vec![], Some(500));
        let opened = detail(0, vec![line(2, Some(100))]);
        let listed = PurchaseListItem {
            purchase: opened.purchase.clone(),
            summary: Some(PurchaseSummary {
                cards_count: 2,
                content_value_cents: Some(200),
                sealed_value_cents: None,
            }),
        };
        let gain = |basis, cents| {
            Some(Profitability {
                basis,
                cents,
                percent: None,
            })
        };

        assert_eq!(
            closed.profitability(),
            gain(ProfitabilityBasis::Sealed, 500)
        );
        assert_eq!(
            opened.profitability(),
            gain(ProfitabilityBasis::Content, 200)
        );
        assert_eq!(
            listed.profitability(),
            gain(ProfitabilityBasis::Content, 200)
        );
    }

    #[test]
    fn a_single_card_purchase_costs_the_price_times_the_quantity() {
        let day = NaiveDate::from_ymd_opt(2026, 11, 13).unwrap();

        let price = PurchasePrice::try_new(200).unwrap();

        let purchase = NewSingleCardPurchase::try_new(price, 4, day).unwrap();

        assert_eq!(purchase.price_per_copy.cents(), 200);
        assert_eq!(purchase.amount.cents(), 800);
        assert_eq!(purchase.purchased_on, day);
    }

    #[test]
    fn a_single_card_amount_over_what_a_purchase_stores_is_refused() {
        let day = NaiveDate::from_ymd_opt(2026, 11, 13).unwrap();
        let price = PurchasePrice::try_new(i32::MAX).unwrap();

        assert_eq!(
            NewSingleCardPurchase::try_new(price, 2, day),
            Err(FunctionalError::InvalidPurchasePrice)
        );
    }

    #[test]
    fn blank_name_is_absent_and_the_others_are_trimmed() {
        assert_eq!(normalize_sealed_product_name(None), None);
        assert_eq!(normalize_sealed_product_name(Some("")), None);
        assert_eq!(normalize_sealed_product_name(Some(" \t ")), None);
        assert_eq!(
            normalize_sealed_product_name(Some("  Deck Bleu ")),
            Some("Deck Bleu".to_string())
        );
    }

    #[test]
    fn product_type_round_trips_through_its_stored_value() {
        for product_type in [
            SealedProductType::Booster,
            SealedProductType::Display,
            SealedProductType::Bundle,
            SealedProductType::PrereleasePack,
            SealedProductType::PreconstructedDeck,
        ] {
            assert_eq!(
                SealedProductType::from_str_opt(product_type.as_str()),
                Some(product_type)
            );
        }
        assert_eq!(SealedProductType::from_str_opt("BOX"), None);
    }
}
