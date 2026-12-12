use crate::domain::card::ImpressionId;
use crate::domain::language_code::LanguageCode;

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub enum CardOfferSortField {
    #[default]
    SellingPrice,
}

/// Which offers of an **Impression** to list. An absent language or finish does not filter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardOffersQuery {
    pub impression: ImpressionId,
    pub language_code: Option<LanguageCode>,
    pub foil: Option<bool>,
}
