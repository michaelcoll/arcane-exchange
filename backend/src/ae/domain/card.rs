use crate::domain::card_image::CardImage;
use crate::domain::error::FunctionalError;
use crate::domain::language_code::LanguageCode;
use crate::domain::price::PriceGuide;
use crate::domain::rarity_code::RarityCode;
use crate::domain::set_name::{SetCode, SetName};
use serde::Serialize;
use std::fmt::{Display, Formatter};

/// The longest collector number a Card, and the `collector_number` columns, accept.
pub const MAX_COLLECTOR_NUMBER_LENGTH: usize = 10;

/// Identifies an **Impression**: a set and a collector number, all languages together. Does not
/// normalize the number: the catalog's form (no leading zeros) is up to the caller, through
/// [`ImpressionId::without_leading_zeros`].
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct ImpressionId {
    pub set_code: SetCode,
    pub collector_number: String,
}

impl ImpressionId {
    pub fn try_new(
        set_code: impl Into<SetCode>,
        collector_number: impl Into<String>,
    ) -> Result<Self, FunctionalError> {
        let collector_number = collector_number.into();
        if collector_number.chars().count() > MAX_COLLECTOR_NUMBER_LENGTH {
            return Err(FunctionalError::InvalidCollectorNumber(format!(
                "collector number must be {MAX_COLLECTOR_NUMBER_LENGTH} characters or less (got {})",
                collector_number
            )));
        }

        Ok(ImpressionId {
            set_code: set_code.into(),
            collector_number,
        })
    }

    pub fn new(set_code: impl Into<SetCode>, collector_number: impl Into<String>) -> Self {
        Self::try_new(set_code, collector_number).expect("invalid collector number")
    }

    /// The same Impression with its collector number as the catalog stores it: `012` is `12`,
    /// `000` is `0`.
    pub fn without_leading_zeros(self) -> Self {
        let trimmed = self.collector_number.trim_start_matches('0');
        let collector_number = if trimmed.is_empty() && !self.collector_number.is_empty() {
            "0".to_string()
        } else {
            trimmed.to_string()
        };
        Self {
            collector_number,
            ..self
        }
    }
}

/// Identifies a card **definition** in the catalog: one [`ImpressionId`], in one language. Does
/// not carry the finish — a definition is shared by its normal and foil copies (see [`CopyId`]).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CardId {
    pub impression: ImpressionId,
    pub language_code: LanguageCode,
}

impl CardId {
    pub fn try_new(
        set_code: impl Into<SetCode>,
        collector_number: impl Into<String>,
        language_code: LanguageCode,
    ) -> Result<Self, FunctionalError> {
        Ok(CardId {
            impression: ImpressionId::try_new(set_code, collector_number)?,
            language_code,
        })
    }

    pub fn new(
        set_code: impl Into<SetCode>,
        collector_number: impl Into<String>,
        language_code: LanguageCode,
    ) -> Self {
        Self::try_new(set_code, collector_number, language_code).expect("invalid collector number")
    }
}

impl Display for CardId {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{:>5} {} {}",
            self.impression.collector_number, self.impression.set_code, self.language_code,
        )
    }
}

/// Identifies a physical **copy** of a card: a [`CardId`] plus the finish it was printed in.
/// This is the identity that a collection entry or a trade card actually carries — the finish
/// belongs to the copy someone owns, not to the catalog definition.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CopyId {
    pub card_id: CardId,
    pub foil: bool,
}

impl CopyId {
    pub fn try_new(
        set_code: impl Into<SetCode>,
        collector_number: impl Into<String>,
        language_code: LanguageCode,
        foil: bool,
    ) -> Result<Self, FunctionalError> {
        Ok(CopyId {
            card_id: CardId::try_new(set_code, collector_number, language_code)?,
            foil,
        })
    }

    pub fn new(
        set_code: impl Into<SetCode>,
        collector_number: impl Into<String>,
        language_code: LanguageCode,
        foil: bool,
    ) -> Self {
        Self::try_new(set_code, collector_number, language_code, foil)
            .expect("invalid collector number")
    }
}

impl Display for CopyId {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{:>5} {} {} {}",
            self.card_id.impression.collector_number,
            self.card_id.impression.set_code,
            if self.foil { "⭑" } else { "·" },
            self.card_id.language_code,
        )
    }
}

/// A card's presence in a collection: fully visible to its owner (`Mine`), or reduced to just
/// the seller's name for an individual sale listing (`Owned`, used by `/card/offers`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CollectionEntry {
    Mine {
        quantity: u8,
        /// Price in cents; `None` when the copies have no purchase price (ADR-0023).
        purchase_price: Option<u32>,
        added_at: chrono::DateTime<chrono::Utc>,
        /// `true` if this card is engaged in one of the owner's trades in `ONE_ACCEPTED` or
        /// `FULLY_ACCEPTED` status.
        reserved: bool,
    },
    Owned {
        owner_username: String,
        quantity: u8,
        /// Price in cents, derived from the card's `trend` price guide.
        selling_price: Option<u32>,
        /// `true` if this exact copy is engaged in one of the owner's trades in
        /// `ONE_ACCEPTED` or `FULLY_ACCEPTED` status — it cannot be traded away right now.
        reserved: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub id: CopyId,
    pub set_name: SetName,
    pub name: String,
    pub rarity_code: RarityCode,
    pub collection_entry: CollectionEntry,
    pub scryfall_id: uuid::Uuid,
    pub cardmarket_id: Option<u32>,
    /// `None` while the card's image is pending.
    pub image: Option<CardImage>,
    pub price_guide: Option<PriceGuide>,
}

impl Card {
    #[allow(clippy::too_many_arguments)]
    #[allow(unused)]
    pub fn new(
        set_code: impl Into<SetCode>,
        set_name: impl Into<String>,
        collector_number: impl Into<String>,
        language_code: LanguageCode,
        foil: bool,
        name: impl Into<String>,
        rarity_code: RarityCode,
        quantity: u8,
        purchase_price: u32,
    ) -> Self {
        let set_code: SetCode = set_code.into();
        let set_name = SetName::new(set_code.clone(), set_name);
        Card {
            id: CopyId::new(set_code, collector_number.into(), language_code, foil),
            set_name,
            name: name.into(),
            rarity_code,
            collection_entry: CollectionEntry::Mine {
                quantity,
                purchase_price: Some(purchase_price),
                added_at: chrono::Utc::now(),
                reserved: false,
            },
            scryfall_id: uuid::Uuid::default(),
            cardmarket_id: None,
            image: None,
            price_guide: None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new_full(
        set_code: impl Into<SetCode>,
        set_name: impl Into<String>,
        collector_number: impl Into<String>,
        language_code: LanguageCode,
        foil: bool,
        name: impl Into<String>,
        rarity_code: RarityCode,
        scryfall_id: uuid::Uuid,
        cardmarket_id: Option<u32>,
        collection_entry: CollectionEntry,
    ) -> Self {
        let set_code: SetCode = set_code.into();
        let set_name = SetName::new(set_code.clone(), set_name);
        Card {
            id: CopyId::new(set_code, collector_number.into(), language_code, foil),
            set_name,
            name: name.into(),
            rarity_code,
            collection_entry,
            scryfall_id,
            cardmarket_id,
            image: None,
            price_guide: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::language_code::LanguageCode;

    #[test]
    fn try_new_card_id_with_valid_collector_number_creates_instance() {
        let result = CardId::try_new("FDN", "1234567890", LanguageCode::EN);
        assert!(result.is_ok());
    }

    #[test]
    fn try_new_impression_id_with_too_long_collector_number_returns_error() {
        let result = ImpressionId::try_new("FDN", "12345678901");
        match result {
            Err(FunctionalError::InvalidCollectorNumber(msg)) => {
                assert!(msg.contains("collector number must be 10 characters or less"))
            }
            _ => panic!("Expected InvalidCollectorNumber variant"),
        }
    }

    #[test]
    fn impression_id_without_leading_zeros_strips_them_but_keeps_a_zero_number() {
        let stripped = |number: &str| {
            ImpressionId::new("FDN", number)
                .without_leading_zeros()
                .collector_number
        };

        assert_eq!(stripped("012"), "12");
        assert_eq!(stripped("000"), "0");
        assert_eq!(stripped("H13"), "H13");
        assert_eq!(stripped("12"), "12");
    }

    #[test]
    #[should_panic(expected = "invalid collector number")]
    fn new_impression_id_with_too_long_collector_number_panics() {
        ImpressionId::new("FDN", "12345678901");
    }

    #[test]
    fn card_id_is_an_impression_and_a_language() {
        let card_id = CardId::new("FDN", "12", LanguageCode::FR);
        assert_eq!(card_id.impression, ImpressionId::new("FDN", "12"));
        assert_eq!(card_id.language_code, LanguageCode::FR);
    }

    #[test]
    fn display_card_id() {
        let card_id = CardId::new("FDN", "123", LanguageCode::EN);
        assert_eq!(card_id.to_string(), "  123 FDN EN");
    }

    #[test]
    fn display_card_id_with_collection_number_on_one_digit() {
        let card_id = CardId::new("FDN", "3", LanguageCode::EN);
        assert_eq!(card_id.to_string(), "    3 FDN EN");
    }

    #[test]
    fn try_new_copy_id_with_too_long_collector_number_returns_error() {
        let result = CopyId::try_new("FDN", "12345678901", LanguageCode::EN, true);
        match result {
            Err(FunctionalError::InvalidCollectorNumber(msg)) => {
                assert!(msg.contains("collector number must be 10 characters or less"))
            }
            _ => panic!("Expected InvalidCollectorNumber variant"),
        }
    }

    #[test]
    fn display_copy_id_with_foil() {
        let copy_id = CopyId::new("FDN", "123", LanguageCode::EN, true);
        assert_eq!(copy_id.to_string(), "  123 FDN ⭑ EN");
    }

    #[test]
    fn display_copy_id_with_foil_and_collection_number_on_one_digit() {
        let copy_id = CopyId::new("FDN", "3", LanguageCode::EN, true);
        assert_eq!(copy_id.to_string(), "    3 FDN ⭑ EN");
    }

    #[test]
    fn display_copy_id_without_foil() {
        let copy_id = CopyId::new("FDN", "456", LanguageCode::FR, false);
        assert_eq!(copy_id.to_string(), "  456 FDN · FR");
    }

    #[test]
    fn card_equality_same_values() {
        let card1 = Card::new(
            "ECL",
            "Lorwyn Eclipsed",
            "1",
            LanguageCode::FR,
            false,
            "Goblin Boarders",
            RarityCode::C,
            2,
            1000,
        );

        let card2 = card1.clone();
        assert_eq!(card1, card2);
    }

    #[test]
    fn card_equality_different_values() {
        let card1 = Card::new(
            "ECL",
            "Lorwyn Eclipsed",
            "1",
            LanguageCode::FR,
            false,
            "Goblin Boarders",
            RarityCode::C,
            2,
            1000,
        );

        let card2 = Card::new(
            "FND",
            "Foundations",
            "2",
            LanguageCode::FR,
            true,
            "Goblin Boarders",
            RarityCode::C,
            1,
            2000,
        );

        assert_ne!(card1, card2);
    }
}
