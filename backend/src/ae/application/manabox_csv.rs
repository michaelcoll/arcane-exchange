use crate::application::error::{AppError, InfraError};
use crate::application::exported_card::ExportedCard;
use crate::application::imported_card::ImportedCard;
use crate::domain::card::{Card, CardId, CollectionEntry, CopyId};
use crate::domain::card_import::CardImportLineError;
use crate::domain::collection_entry::EntryCopies;
use crate::domain::error::FunctionalError;
use crate::domain::language_code::LanguageCode;
use crate::domain::rarity_code::RarityCode;
use crate::domain::set_name::{SetCode, SetName};
use chrono::{DateTime, SecondsFormat, Utc};
use csv::{ReaderBuilder, Terminator, Trim, WriterBuilder};
use std::collections::HashMap;
use uuid::Uuid;

/// Result of parsing a ManaBox collection CSV: the cards that could be read, the errors
/// encountered on individual lines (which do not prevent the rest of the file from being
/// parsed), and the number of data lines read (before the "Tokens" set filter and
/// deduplication — used as the source-of-truth count for the import's report).
pub struct ParsedCollection {
    pub cards: Vec<ImportedCard>,
    pub errors: Vec<CardImportLineError>,
    pub source_lines: usize,
}

/// Header of a ManaBox collection export. Columns are read by name, so their order does not
/// matter, but the set must match exactly: a missing or extra column means ManaBox changed its
/// format, and guessing what to do with it is worse than refusing the file.
const COLLECTION_HEADERS: [&str; 20] = [
    "Binder Name",
    "Binder Type",
    "Name",
    "Set code",
    "Set name",
    "Collector number",
    "Foil",
    "Rarity",
    "Quantity",
    "ManaBox ID",
    "Scryfall ID",
    "Purchase price",
    "Misprint",
    "Altered",
    "Signed",
    "Condition",
    "Language",
    "Proxy",
    "Purchase price currency",
    "Added",
];

struct Columns {
    binder_name: usize,
    name: usize,
    set_code: usize,
    set_name: usize,
    collector_number: usize,
    foil: usize,
    rarity: usize,
    quantity: usize,
    scryfall_id: usize,
    purchase_price: usize,
    language: usize,
    proxy: usize,
    added: usize,
}

impl Columns {
    fn from_headers(headers: &[&str]) -> Result<Self, FunctionalError> {
        // A binder export is a collection export without the two "Binder" columns.
        let binder_headers = &COLLECTION_HEADERS[2..];
        if headers.len() == binder_headers.len()
            && binder_headers
                .iter()
                .all(|expected| headers.contains(expected))
        {
            return Err(FunctionalError::BinderExport);
        }

        let missing: Vec<&str> = COLLECTION_HEADERS
            .iter()
            .copied()
            .filter(|expected| !headers.contains(expected))
            .collect();
        // A repeated column is unexpected too: which of the two to read would be a guess.
        let unexpected: Vec<&str> = headers
            .iter()
            .enumerate()
            .filter(|(position, header)| {
                !COLLECTION_HEADERS.contains(header) || headers[..*position].contains(header)
            })
            .map(|(_, header)| *header)
            .collect();
        if !missing.is_empty() || !unexpected.is_empty() {
            return Err(FunctionalError::UnrecognizedFormat {
                missing: missing.into_iter().map(str::to_string).collect(),
                unexpected: unexpected.into_iter().map(str::to_string).collect(),
            });
        }

        // Every expected column is present at this point.
        let index = |name: &str| headers.iter().position(|header| *header == name).unwrap();
        Ok(Self {
            binder_name: index("Binder Name"),
            name: index("Name"),
            set_code: index("Set code"),
            set_name: index("Set name"),
            collector_number: index("Collector number"),
            foil: index("Foil"),
            rarity: index("Rarity"),
            quantity: index("Quantity"),
            scryfall_id: index("Scryfall ID"),
            purchase_price: index("Purchase price"),
            language: index("Language"),
            proxy: index("Proxy"),
            added: index("Added"),
        })
    }
}

pub fn parse_cards(csv: &str) -> Result<ParsedCollection, AppError> {
    let estimated_lines = csv.lines().count();

    if estimated_lines <= 1 {
        return Err(FunctionalError::EmptyFile.into());
    }

    let mut reader = ReaderBuilder::new()
        .has_headers(true)
        .trim(Trim::All)
        .from_reader(csv.as_bytes());

    let headers = reader
        .headers()
        .map_err(|e| FunctionalError::MalformedCsv(e.to_string()))?
        .clone();
    let header_refs: Vec<&str> = headers.iter().collect();
    let columns = Columns::from_headers(&header_refs)?;

    let mut cards = Vec::with_capacity(estimated_lines);
    let mut errors = Vec::new();
    let mut source_lines = 0usize;

    for (index, result) in reader.records().enumerate() {
        let line_number = index + 1 + 1; // +1 because human line numbers start at 1, +1 for the header

        let record = result.map_err(|e| FunctionalError::MalformedCsv(e.to_string()))?;
        let field_refs: Vec<&str> = record.iter().collect();

        source_lines += 1;

        match parse_line(&field_refs, &columns, line_number) {
            Ok(Some(card)) => cards.push(card),
            Ok(None) => {} // proxy or card from a "Tokens" set: silently ignored, not an error
            Err(e) => errors.push(e),
        }
    }

    // Keyed on the full copy identity (finish included): a normal and a foil copy of the same
    // card, in the same binder, must remain two distinct entries, not be summed into one.
    let mut seen: HashMap<(CopyId, Option<String>), ImportedCard> =
        HashMap::with_capacity(cards.len());
    let mut order: Vec<(CopyId, Option<String>)> = Vec::with_capacity(cards.len());
    for imported in cards {
        let key = (imported.card.id.clone(), imported.binder_name.clone());
        if let Some(existing) = seen.get_mut(&key) {
            let CollectionEntry::Mine {
                quantity: existing_quantity,
                purchase_price: existing_purchase_price,
                added_at: existing_added_at,
                ..
            } = existing.card.collection_entry
            else {
                unreachable!("parsed cards always carry a CollectionEntry::Mine");
            };
            let CollectionEntry::Mine {
                quantity: new_quantity,
                purchase_price: new_purchase_price,
                added_at: new_added_at,
                ..
            } = imported.card.collection_entry
            else {
                unreachable!("parsed cards always carry a CollectionEntry::Mine");
            };

            // The merge rule of the Collection entries (ADR-0008), saturating at 255 copies.
            let merged = EntryCopies {
                quantity: u32::from(existing_quantity),
                purchase_price: existing_purchase_price,
                added_at: existing_added_at,
            }
            .merge_saturating(&EntryCopies {
                quantity: u32::from(new_quantity),
                purchase_price: new_purchase_price,
                added_at: new_added_at,
            });

            existing.card.collection_entry = CollectionEntry::Mine {
                // At most `MAX_ENTRY_QUANTITY`, which is `u8::MAX`.
                quantity: u8::try_from(merged.quantity).unwrap_or(u8::MAX),
                purchase_price: merged.purchase_price,
                added_at: merged.added_at,
                reserved: false,
            };
        } else {
            order.push(key.clone());
            seen.insert(key, imported);
        }
    }

    let cards = order
        .into_iter()
        .map(|key| seen.remove(&key).unwrap())
        .collect();

    Ok(ParsedCollection {
        cards,
        errors,
        source_lines,
    })
}

/// Writes `cards` as a ManaBox collection export, one line per card, finish and binder. The
/// columns are those of [`COLLECTION_HEADERS`], so what is written is what [`parse_cards`] reads.
/// What the platform does not store takes the value ManaBox writes most often (`near_mint`,
/// `false`, `EUR`) or stays empty (ManaBox ID).
pub fn write_cards(cards: &[ExportedCard]) -> Result<String, AppError> {
    let mut writer = WriterBuilder::new()
        .terminator(Terminator::CRLF)
        .from_writer(Vec::new());

    writer.write_record(COLLECTION_HEADERS).map_err(csv_error)?;
    for card in cards {
        let record = COLLECTION_HEADERS.map(|header| field_of(card, header));
        writer.write_record(record).map_err(csv_error)?;
    }

    let bytes = writer.into_inner().map_err(|e| csv_error(e.into_error()))?;
    String::from_utf8(bytes).map_err(csv_error)
}

fn csv_error(error: impl std::fmt::Display) -> AppError {
    InfraError::RepositoryError(format!("failed to write the collection export: {error}")).into()
}

/// The value of the `header` column for `card`.
fn field_of(card: &ExportedCard, header: &str) -> String {
    match header {
        "Binder Name" => card.binder_name.clone().unwrap_or_default(),
        "Binder Type" => "binder".to_string(),
        "Name" => card.name.clone(),
        "Set code" => card.set_code.to_string(),
        "Set name" => card.set_name.clone(),
        "Collector number" => card.collector_number.clone(),
        "Foil" => if card.foil { "foil" } else { "normal" }.to_string(),
        "Rarity" => card.rarity_code.manabox_word().to_string(),
        "Quantity" => card.quantity.to_string(),
        "ManaBox ID" => String::new(),
        "Scryfall ID" => card.scryfall_id.to_string(),
        "Purchase price" => card
            .purchase_price
            .map(|cents| format!("{}.{:02}", cents / 100, cents % 100))
            .unwrap_or_default(),
        "Misprint" | "Altered" | "Signed" | "Proxy" => "false".to_string(),
        "Condition" => "near_mint".to_string(),
        "Language" => card.language_code.to_string().to_lowercase(),
        "Purchase price currency" => "EUR".to_string(),
        "Added" => card.added_at.to_rfc3339_opts(SecondsFormat::AutoSi, true),
        other => unreachable!("`{other}` is not a column of COLLECTION_HEADERS"),
    }
}

fn line_error(line: usize, field: &'static str, value: &str) -> CardImportLineError {
    CardImportLineError {
        line,
        field: field.to_string(),
        value: value.to_string(),
    }
}

/// Parses a single CSV record. `Ok(None)` means the line was valid but is a proxy or belongs to
/// a "Tokens" set, and is silently skipped, not an error.
fn parse_line(
    field_refs: &[&str],
    columns: &Columns,
    line_number: usize,
) -> Result<Option<ImportedCard>, CardImportLineError> {
    let raw_proxy = field_refs[columns.proxy];
    match raw_proxy {
        "false" => {}
        "true" => return Ok(None),
        _ => return Err(line_error(line_number, "proxy", raw_proxy)),
    }

    // Trimmed like the `binder` table requires; a blank name means no binder.
    let binder_name = field_refs[columns.binder_name].trim();
    let binder_name = (!binder_name.is_empty()).then(|| binder_name.to_string());

    let name = field_refs[columns.name];
    let raw_set_code = field_refs[columns.set_code];
    let set_code = SetCode::try_new(raw_set_code)
        .map_err(|_| line_error(line_number, "set_code", raw_set_code))?;
    let set_name = SetName {
        code: set_code.clone(),
        name: field_refs[columns.set_name].to_string(),
    };

    if set_name.name.contains("Tokens") {
        return Ok(None);
    }

    let collector_number = field_refs[columns.collector_number];

    let raw_rarity = field_refs[columns.rarity];
    let rarity_code = RarityCode::try_new(raw_rarity)
        .map_err(|_| line_error(line_number, "rarity", raw_rarity))?;

    let raw_language = field_refs[columns.language];
    let language_code: LanguageCode = LanguageCode::try_new(raw_language)
        .map_err(|_| line_error(line_number, "language_code", raw_language))?;
    let foil: bool = field_refs[columns.foil] != "normal";

    let raw_quantity = field_refs[columns.quantity];
    let quantity: u8 = raw_quantity
        .parse()
        .map_err(|_e| line_error(line_number, "quantity", raw_quantity))?;

    let raw_scryfall_id = field_refs[columns.scryfall_id];
    let scryfall_id = Uuid::parse_str(raw_scryfall_id)
        .map_err(|_e| line_error(line_number, "scryfall_id", raw_scryfall_id))?;

    let raw_purchase_price = field_refs[columns.purchase_price];
    let purchase_price = if raw_purchase_price.is_empty() {
        None
    } else {
        let purchase_price_float: f32 = raw_purchase_price
            .parse()
            .map_err(|_e| line_error(line_number, "purchase_price", raw_purchase_price))?;

        Some((purchase_price_float * 100.0).round() as u32)
    };

    let added_at: DateTime<Utc> = {
        let raw = field_refs[columns.added];
        if raw.is_empty() {
            return Err(line_error(line_number, "added_at", raw));
        }
        DateTime::parse_from_rfc3339(raw)
            .map(|dt| dt.with_timezone(&Utc))
            .map_err(|_e| line_error(line_number, "added_at", raw))?
    };

    CardId::try_new(set_code.clone(), collector_number, language_code.clone())
        .map_err(|_| line_error(line_number, "collector_number", collector_number))?;

    let card = Card::new_full(
        set_code,
        set_name.name.clone(),
        collector_number,
        language_code,
        foil,
        name,
        rarity_code,
        scryfall_id,
        CollectionEntry::Mine {
            quantity,
            purchase_price,
            added_at,
            reserved: false,
        },
    );

    Ok(Some(ImportedCard { card, binder_name }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::language_code::LanguageCode;
    use crate::domain::set_name::SetCode;

    #[test]
    fn parse_cards_trims_the_binder_name_and_reads_a_blank_one_as_no_binder() -> Result<(), AppError>
    {
        let csv = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added\n\
                   \"  bulk \",binder,Goblin Boarders,FDN,Foundations,87,normal,common,3,101506,4409a063-bf2a-4a49-803e-3ce6bd474353,0.08,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z\n\
                   \"   \",binder,Repeal,GPT,Guildpact,32,normal,common,2,27563,9e7dd929-4bba-46a6-86c9-b8ed853eb721,0.17,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z";

        let cards = parse_cards(csv)?.cards;

        assert_eq!(cards[0].binder_name, Some("bulk".to_string()));
        assert_eq!(cards[1].binder_name, None);
        Ok(())
    }

    #[test]
    fn import_cards_parses_valid_csv() -> Result<(), AppError> {
        let csv = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added\n\
                   bulk,binder,Goblin Boarders,FDN,Foundations,87,normal,common,3,101506,4409a063-bf2a-4a49-803e-3ce6bd474353,0.08,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z\n\
                   bulk,binder,Repeal,GPT,Guildpact,32,normal,common,2,27563,9e7dd929-4bba-46a6-86c9-b8ed853eb721,0.17,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z\n\
                   bulk,binder,\"Dwynen, Gilt-Leaf Daen\",FDN,Foundations,217,normal,uncommon,2,100086,01c00d7b-7fac-4f8c-a1ea-de2cf4d06627,0.2,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z";

        let parsed = parse_cards(csv)?;
        let cards = parsed.cards;

        assert_eq!(cards.len(), 3);
        assert!(parsed.errors.is_empty());
        assert_eq!(parsed.source_lines, 3);

        assert_eq!(
            cards[0].card.id.card_id.impression.set_code,
            SetCode::new("FDN")
        );
        assert_eq!(cards[0].card.id.card_id.impression.collector_number, "87");
        assert_eq!(cards[0].card.id.card_id.language_code, LanguageCode::FR);
        assert!(!cards[0].card.id.foil);
        assert_eq!(cards[0].binder_name, Some("bulk".to_string()));
        let CollectionEntry::Mine {
            quantity: q0,
            purchase_price: p0,
            ..
        } = cards[0].card.collection_entry
        else {
            panic!("expected CollectionEntry::Mine");
        };
        assert_eq!(q0, 3);
        assert_eq!(p0, Some(8));

        assert_eq!(
            cards[1].card.id.card_id.impression.set_code,
            SetCode::new("GPT")
        );
        assert_eq!(cards[1].card.id.card_id.impression.collector_number, "32");
        assert_eq!(cards[1].card.id.card_id.language_code, LanguageCode::FR);
        assert!(!cards[1].card.id.foil);
        let CollectionEntry::Mine {
            quantity: q1,
            purchase_price: p1,
            ..
        } = cards[1].card.collection_entry
        else {
            panic!("expected CollectionEntry::Mine");
        };
        assert_eq!(q1, 2);
        assert_eq!(p1, Some(17));

        assert_eq!(
            cards[2].card.id.card_id.impression.set_code,
            SetCode::new("FDN")
        );
        assert_eq!(cards[2].card.id.card_id.impression.collector_number, "217");
        assert_eq!(cards[2].card.id.card_id.language_code, LanguageCode::FR);
        assert!(!cards[2].card.id.foil);
        let CollectionEntry::Mine {
            quantity: q2,
            purchase_price: p2,
            ..
        } = cards[2].card.collection_entry
        else {
            panic!("expected CollectionEntry::Mine");
        };
        assert_eq!(q2, 2);
        assert_eq!(p2, Some(20));

        Ok(())
    }

    #[test]
    fn parse_cards_reads_columns_by_header_name_whatever_their_order() -> Result<(), AppError> {
        let csv = "Added,Language,Proxy,Name,Binder Name,Binder Type,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Purchase price currency\n\
                   2026-02-05T20:44:45.815Z,de,false,Repeal,bulk,binder,GPT,Guildpact,32,foil,common,2,27563,9e7dd929-4bba-46a6-86c9-b8ed853eb721,0.17,false,false,true,near_mint,EUR";

        let cards = parse_cards(csv)?.cards;

        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].card.name, "Repeal");
        assert_eq!(
            cards[0].card.id.card_id.impression.set_code,
            SetCode::new("GPT")
        );
        assert_eq!(cards[0].card.id.card_id.impression.collector_number, "32");
        assert_eq!(cards[0].card.id.card_id.language_code, LanguageCode::DE);
        assert!(cards[0].card.id.foil);
        assert_eq!(cards[0].binder_name, Some("bulk".to_string()));
        let CollectionEntry::Mine {
            quantity,
            purchase_price,
            added_at,
            ..
        } = cards[0].card.collection_entry
        else {
            panic!("expected CollectionEntry::Mine");
        };
        assert_eq!(quantity, 2);
        assert_eq!(purchase_price, Some(17));
        assert_eq!(added_at.to_rfc3339(), "2026-02-05T20:44:45.815+00:00");

        Ok(())
    }

    #[test]
    fn import_cards_handles_comma_inside_quoted_field() -> Result<(), AppError> {
        let csv = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added\n\
                   bulk,binder,\"Dwynen, Gilt-Leaf Daen\",FDN,Foundations,217,normal,uncommon,2,100086,01c00d7b-7fac-4f8c-a1ea-de2cf4d06627,0.2,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z";

        let cards = parse_cards(csv)?.cards;

        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].card.name, "Dwynen, Gilt-Leaf Daen");
        assert_eq!(
            cards[0].card.id.card_id.impression.set_code,
            SetCode::new("FDN")
        );
        assert_eq!(cards[0].card.id.card_id.impression.collector_number, "217");

        Ok(())
    }

    #[test]
    fn import_cards_collects_error_for_invalid_set_code_and_keeps_no_card() {
        let csv = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added\n\
                   bulk,binder,\"Eirdu, Carrier of Dawn // Isilu, Carrier of Twilight\",EC,Lorwyn Eclipsed,13,normal,mythic,1,108961,b2d9d5ca-7e15-437a-bdfc-5972b42148fe,12.35,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z";

        let parsed = parse_cards(csv).unwrap();
        assert!(parsed.cards.is_empty());
        assert_eq!(parsed.source_lines, 1);
        assert_eq!(parsed.errors.len(), 1);
        assert_eq!(parsed.errors[0].line, 2);
        assert_eq!(parsed.errors[0].field, "set_code");
    }

    #[test]
    fn import_cards_collects_error_for_invalid_language_code() {
        let csv = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added\n\
                   bulk,binder,\"Brigid, Clachan's Heart // Brigid, Doun's Mind\",ECL,Lorwyn Eclipsed,7,normal,rare,1,110841,cb7d5bbb-4f68-4e38-8bb0-a95af21b24c8,1.75,false,false,false,near_mint,xx,false,EUR,2026-02-05T20:44:45.815Z";

        let parsed = parse_cards(csv).unwrap();
        assert!(parsed.cards.is_empty());
        assert_eq!(parsed.errors.len(), 1);
        assert_eq!(parsed.errors[0].line, 2);
        assert_eq!(parsed.errors[0].field, "language_code");
    }

    #[test]
    fn import_cards_collects_error_for_invalid_quantity_but_keeps_valid_rows() {
        let csv = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added\n\
                   bulk,binder,Stormshriek Feral // Flush Out,TDM,Tarkir: Dragonstorm,15,normal,common,1,104447,0ec92c44-7cf0-48a5-a3ca-bc633496d887,0.11,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z\n\
                   bulk,binder,Stormshriek Feral // Flush Out,TDM,Tarkir: Dragonstorm,16,normal,common,NOT_VALID_NUMBER,104447,0ec92c44-7cf0-48a5-a3ca-bc633496d887,0.11,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z";

        let parsed = parse_cards(csv).unwrap();

        assert_eq!(parsed.cards.len(), 1);
        assert_eq!(parsed.source_lines, 2);
        assert_eq!(parsed.errors.len(), 1);
        assert_eq!(parsed.errors[0].line, 3);
        assert_eq!(parsed.errors[0].field, "quantity");
    }

    #[test]
    fn import_cards_collects_error_for_invalid_float_format() {
        let csv = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added\n\
                   bulk,binder,Stormshriek Feral // Flush Out,TDM,Tarkir: Dragonstorm,15,normal,common,1,104447,0ec92c44-7cf0-48a5-a3ca-bc633496d887,0a11,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z";

        let parsed = parse_cards(csv).unwrap();

        assert!(parsed.cards.is_empty());
        assert_eq!(parsed.errors.len(), 1);
        assert_eq!(parsed.errors[0].line, 2);
        assert_eq!(parsed.errors[0].field, "purchase_price");
    }

    #[test]
    fn import_cards_collects_error_for_too_long_collector_number() {
        let csv = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added\n\
                   bulk,binder,Goblin Boarders,FDN,Foundations,12345678901,normal,common,3,101506,4409a063-bf2a-4a49-803e-3ce6bd474353,0.08,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z";

        let parsed = parse_cards(csv).unwrap();

        assert!(parsed.cards.is_empty());
        assert_eq!(parsed.errors.len(), 1);
        assert_eq!(parsed.errors[0].line, 2);
        assert_eq!(parsed.errors[0].field, "collector_number");
    }

    #[test]
    fn import_cards_handles_empty_csv() {
        let csv = "";

        let result = parse_cards(csv);

        assert!(matches!(
            result,
            Err(AppError::Functional(FunctionalError::EmptyFile))
        ));
    }

    #[test]
    fn parse_cards_rejects_a_binder_export() {
        let csv = "Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added\n\
               Repeal,GPT,Guildpact,32,normal,common,2,27563,9e7dd929-4bba-46a6-86c9-b8ed853eb721,0.17,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z";

        let result = parse_cards(csv);

        assert!(matches!(
            result,
            Err(AppError::Functional(FunctionalError::BinderExport))
        ));
    }

    #[test]
    fn parse_cards_rejects_the_previous_collection_format_without_signed_and_proxy() {
        let csv = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Condition,Language,Purchase price currency,Added\n\
                   bulk,binder,Repeal,GPT,Guildpact,32,normal,common,2,27563,9e7dd929-4bba-46a6-86c9-b8ed853eb721,0.17,false,false,near_mint,fr,EUR,2026-02-05T20:44:45.815Z";

        let result = parse_cards(csv);

        assert!(matches!(
            result,
            Err(AppError::Functional(FunctionalError::UnrecognizedFormat { missing, unexpected }))
                if missing == ["Signed", "Proxy"] && unexpected.is_empty()
        ));
    }

    #[test]
    fn parse_cards_rejects_an_unexpected_column() {
        let csv = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added,Tags\n\
                   bulk,binder,Repeal,GPT,Guildpact,32,normal,common,2,27563,9e7dd929-4bba-46a6-86c9-b8ed853eb721,0.17,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z,";

        let result = parse_cards(csv);

        assert!(matches!(
            result,
            Err(AppError::Functional(FunctionalError::UnrecognizedFormat { missing, unexpected }))
                if missing.is_empty() && unexpected == ["Tags"]
        ));
    }

    #[test]
    fn parse_cards_rejects_a_duplicated_column() {
        let csv = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added,Name\n\
                   bulk,binder,Repeal,GPT,Guildpact,32,normal,common,2,27563,9e7dd929-4bba-46a6-86c9-b8ed853eb721,0.17,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z,Repeal";

        let result = parse_cards(csv);

        assert!(matches!(
            result,
            Err(AppError::Functional(FunctionalError::UnrecognizedFormat { missing, unexpected }))
                if missing.is_empty() && unexpected == ["Name"]
        ));
    }

    #[test]
    fn parse_cards_rejects_a_line_with_fewer_fields_than_the_header() {
        let csv = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added\n\
                   bulk,binder,Repeal,GPT,Guildpact,32,normal,common,2,27563";

        let result = parse_cards(csv);

        assert!(matches!(
            result,
            Err(AppError::Functional(FunctionalError::MalformedCsv(_)))
        ));
    }

    #[test]
    fn import_cards_deduplicates_by_set_code_collector_number_language_foil() {
        let csv = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added\n\
                   bulk,binder,Goblin Boarders,FDN,Foundations,87,normal,common,3,101506,4409a063-bf2a-4a49-803e-3ce6bd474353,0.08,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z\n\
                   bulk,binder,Goblin Boarders,FDN,Foundations,87,normal,common,2,101506,4409a063-bf2a-4a49-803e-3ce6bd474353,0.10,false,false,false,near_mint,fr,false,EUR,2026-03-01T10:00:00.000Z";

        let cards = parse_cards(csv).unwrap().cards;

        assert_eq!(cards.len(), 1);
        assert_eq!(
            cards[0].card.id.card_id.impression.set_code,
            SetCode::new("FDN")
        );
        assert_eq!(cards[0].card.id.card_id.impression.collector_number, "87");
        assert_eq!(cards[0].binder_name, Some("bulk".to_string()));
        let CollectionEntry::Mine {
            quantity,
            purchase_price,
            added_at,
            ..
        } = cards[0].card.collection_entry
        else {
            panic!("expected CollectionEntry::Mine");
        };
        assert_eq!(quantity, 5);
        // weighted average: (3*8 + 2*10) / 5 = (24+20)/5 = 44/5 = 8
        assert_eq!(purchase_price, Some(8));
        // earliest date kept
        assert_eq!(added_at.to_rfc3339(), "2026-02-05T20:44:45.815+00:00");
    }

    #[test]
    fn parse_cards_does_not_merge_normal_and_foil_copies_in_the_same_binder() {
        // `CardId` doesn't carry `foil`, so the dedup key must: a normal and a foil copy of the
        // same card, in the same binder, must remain two distinct entries — not be silently summed into a single entry of quantity 2.
        let csv = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added\n\
                   bulk,binder,Goblin Boarders,FDN,Foundations,87,normal,common,3,101506,4409a063-bf2a-4a49-803e-3ce6bd474353,0.08,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z\n\
                   bulk,binder,Goblin Boarders,FDN,Foundations,87,foil,common,1,101506,4409a063-bf2a-4a49-803e-3ce6bd474353,0.50,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z";

        let cards = parse_cards(csv).unwrap().cards;

        assert_eq!(
            cards.len(),
            2,
            "normal and foil must remain two distinct collection entries"
        );
        let normal = cards
            .iter()
            .find(|c| !c.card.id.foil)
            .expect("a non-foil entry must be present");
        let foil = cards
            .iter()
            .find(|c| c.card.id.foil)
            .expect("a foil entry must be present");

        let CollectionEntry::Mine {
            quantity: normal_qty,
            ..
        } = normal.card.collection_entry
        else {
            panic!("expected CollectionEntry::Mine");
        };
        let CollectionEntry::Mine {
            quantity: foil_qty, ..
        } = foil.card.collection_entry
        else {
            panic!("expected CollectionEntry::Mine");
        };
        assert_eq!(
            normal_qty, 3,
            "quantities must not be summed across finishes"
        );
        assert_eq!(foil_qty, 1);
    }

    #[test]
    fn parse_cards_does_not_merge_rows_with_different_binder_names() {
        let csv = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added\n\
                   bulk,binder,Goblin Boarders,FDN,Foundations,87,normal,common,3,101506,4409a063-bf2a-4a49-803e-3ce6bd474353,0.08,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z\n\
                   My Deck,deck,Goblin Boarders,FDN,Foundations,87,normal,common,2,101506,4409a063-bf2a-4a49-803e-3ce6bd474353,0.10,false,false,false,near_mint,fr,false,EUR,2026-03-01T10:00:00.000Z";

        let cards = parse_cards(csv).unwrap().cards;

        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].binder_name, Some("bulk".to_string()));
        assert_eq!(cards[1].binder_name, Some("My Deck".to_string()));
        let CollectionEntry::Mine { quantity: q0, .. } = cards[0].card.collection_entry else {
            panic!("expected CollectionEntry::Mine");
        };
        let CollectionEntry::Mine { quantity: q1, .. } = cards[1].card.collection_entry else {
            panic!("expected CollectionEntry::Mine");
        };
        assert_eq!(q0, 3);
        assert_eq!(q1, 2);
    }

    #[test]
    fn parse_cards_does_not_merge_named_binder_with_null_binder() {
        let csv = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added\n\
                   bulk,binder,Goblin Boarders,FDN,Foundations,87,normal,common,3,101506,4409a063-bf2a-4a49-803e-3ce6bd474353,0.08,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z\n\
                   ,binder,Goblin Boarders,FDN,Foundations,87,normal,common,2,101506,4409a063-bf2a-4a49-803e-3ce6bd474353,0.10,false,false,false,near_mint,fr,false,EUR,2026-03-01T10:00:00.000Z";

        let cards = parse_cards(csv).unwrap().cards;

        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].binder_name, Some("bulk".to_string()));
        assert_eq!(cards[1].binder_name, None);
    }

    #[test]
    fn parse_cards_maps_empty_binder_name_to_none() {
        let csv = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added\n\
                   ,binder,Goblin Boarders,FDN,Foundations,87,normal,common,3,101506,4409a063-bf2a-4a49-803e-3ce6bd474353,0.08,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z";

        let cards = parse_cards(csv).unwrap().cards;

        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].binder_name, None);
    }

    #[test]
    fn import_cards_collects_error_for_invalid_date_format() {
        let csv = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added\n\
                   bulk,binder,Repeal,GPT,Guildpact,32,normal,common,2,27563,9e7dd929-4bba-46a6-86c9-b8ed853eb721,0.17,false,false,false,near_mint,fr,false,EUR,NOT_A_DATE";

        let parsed = parse_cards(csv).unwrap();

        assert!(parsed.cards.is_empty());
        assert_eq!(parsed.errors.len(), 1);
        assert_eq!(parsed.errors[0].line, 2);
        assert_eq!(parsed.errors[0].field, "added_at");
    }

    #[test]
    fn import_cards_collects_error_for_empty_added_at() {
        let csv = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added\n\
                   bulk,binder,Repeal,GPT,Guildpact,32,normal,common,2,27563,9e7dd929-4bba-46a6-86c9-b8ed853eb721,0.17,false,false,false,near_mint,fr,false,EUR,";

        let parsed = parse_cards(csv).unwrap();

        assert!(parsed.cards.is_empty());
        assert_eq!(parsed.errors.len(), 1);
        assert_eq!(parsed.errors[0].line, 2);
        assert_eq!(parsed.errors[0].field, "added_at");
    }

    #[test]
    fn import_cards_ignores_cards_from_token_sets() {
        let csv = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added\n\
                   bulk,binder,Goblin Boarders,FDN,Foundations,87,normal,common,3,101506,4409a063-bf2a-4a49-803e-3ce6bd474353,0.08,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z\n\
                   bulk,binder,Goblin Token,TFDN,Foundations Tokens,1,normal,common,1,101507,4409a063-bf2a-4a49-803e-3ce6bd474354,0.01,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z";

        let parsed = parse_cards(csv).unwrap();

        assert_eq!(parsed.cards.len(), 1);
        assert_eq!(parsed.cards[0].card.name, "Goblin Boarders");
        assert!(parsed.errors.is_empty());
        assert_eq!(parsed.source_lines, 2);
    }

    #[test]
    fn parse_cards_ignores_proxies_without_reporting_an_error() {
        let csv = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added\n\
                   bulk,binder,Goblin Boarders,FDN,Foundations,87,normal,common,3,101506,4409a063-bf2a-4a49-803e-3ce6bd474353,0.08,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z\n\
                   bulk,binder,Repeal,GPT,Guildpact,32,normal,common,2,27563,9e7dd929-4bba-46a6-86c9-b8ed853eb721,0.17,false,false,false,near_mint,fr,true,EUR,2026-02-05T20:44:45.815Z";

        let parsed = parse_cards(csv).unwrap();

        assert_eq!(parsed.cards.len(), 1);
        assert_eq!(parsed.cards[0].card.name, "Goblin Boarders");
        assert!(parsed.errors.is_empty());
        assert_eq!(parsed.source_lines, 2);
    }

    #[test]
    fn parse_cards_collects_error_for_invalid_proxy_value_but_keeps_valid_rows() {
        let csv = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added\n\
                   bulk,binder,Goblin Boarders,FDN,Foundations,87,normal,common,3,101506,4409a063-bf2a-4a49-803e-3ce6bd474353,0.08,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z\n\
                   bulk,binder,Repeal,GPT,Guildpact,32,normal,common,2,27563,9e7dd929-4bba-46a6-86c9-b8ed853eb721,0.17,false,false,false,near_mint,fr,maybe,EUR,2026-02-05T20:44:45.815Z";

        let parsed = parse_cards(csv).unwrap();

        assert_eq!(parsed.cards.len(), 1);
        assert_eq!(parsed.source_lines, 2);
        assert_eq!(parsed.errors.len(), 1);
        assert_eq!(parsed.errors[0].line, 3);
        assert_eq!(parsed.errors[0].field, "proxy");
        assert_eq!(parsed.errors[0].value, "maybe");
    }

    #[test]
    fn import_cards_reads_an_empty_purchase_price_as_absent() {
        let csv = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added\n\
                   bulk,binder,Goblin Boarders,FDN,Foundations,87,normal,common,3,101506,4409a063-bf2a-4a49-803e-3ce6bd474353,,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z";

        let cards = parse_cards(csv).unwrap().cards;

        assert_eq!(cards.len(), 1);
        let CollectionEntry::Mine { purchase_price, .. } = cards[0].card.collection_entry else {
            panic!("expected CollectionEntry::Mine");
        };
        assert_eq!(purchase_price, None);
    }

    #[test]
    fn import_cards_averages_only_the_priced_duplicates() {
        let csv = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added\n\
                   bulk,binder,Goblin Boarders,FDN,Foundations,87,normal,common,1,101506,4409a063-bf2a-4a49-803e-3ce6bd474353,0.10,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z\n\
                   bulk,binder,Goblin Boarders,FDN,Foundations,87,normal,common,1,101506,4409a063-bf2a-4a49-803e-3ce6bd474353,,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z";

        let cards = parse_cards(csv).unwrap().cards;

        let CollectionEntry::Mine {
            quantity,
            purchase_price,
            ..
        } = cards[0].card.collection_entry
        else {
            panic!("expected CollectionEntry::Mine");
        };
        assert_eq!(quantity, 2);
        assert_eq!(purchase_price, Some(10));
    }

    #[test]
    fn import_cards_is_valid_with_alphanum_collection_number() {
        let csv = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added\n\
               bulk,binder,\"Felothar, Dawn of the Abzan\",PTDM,Tarkir: Dragonstorm Promos,184s,foil,rare,1,105214,09478378-c28b-4334-a0a1-157325ed8e5b,0.76,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z";

        let result = parse_cards(csv);

        let card = Card::new_full(
            "PTDM",
            "Tarkir: Dragonstorm Promos",
            "184s",
            LanguageCode::FR,
            true,
            "Felothar, Dawn of the Abzan",
            RarityCode::R,
            Uuid::parse_str("09478378-c28b-4334-a0a1-157325ed8e5b").unwrap(),
            CollectionEntry::Mine {
                quantity: 1,
                purchase_price: Some(76),
                added_at: DateTime::parse_from_rfc3339("2026-02-05T20:44:45.815Z")
                    .unwrap()
                    .with_timezone(&Utc),
                reserved: false,
            },
        );

        let cards = result.unwrap().cards;
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].card, card);
        assert_eq!(cards[0].binder_name, Some("bulk".to_string()));
    }

    #[test]
    fn import_cards_keeps_two_entries_for_same_card_in_two_binders() {
        let csv = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added\n\
                   bulk,binder,Goblin Boarders,FDN,Foundations,87,normal,common,3,101506,4409a063-bf2a-4a49-803e-3ce6bd474353,0.08,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z\n\
                   My Deck,deck,Goblin Boarders,FDN,Foundations,87,normal,common,1,101506,4409a063-bf2a-4a49-803e-3ce6bd474353,0.08,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z";

        let cards = parse_cards(csv).unwrap().cards;

        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].card.id, cards[1].card.id);
        assert_ne!(cards[0].binder_name, cards[1].binder_name);
    }

    mod export {
        use super::*;
        use crate::application::exported_card::ExportedCard;
        use chrono::TimeZone;

        const HEADER: &str = "Binder Name,Binder Type,Name,Set code,Set name,Collector number,Foil,Rarity,Quantity,ManaBox ID,Scryfall ID,Purchase price,Misprint,Altered,Signed,Condition,Language,Proxy,Purchase price currency,Added";

        fn exported(collector_number: &str) -> ExportedCard {
            ExportedCard {
                binder_name: Some("bulk".to_string()),
                name: "Goblin Boarders".to_string(),
                set_code: SetCode::new("FDN"),
                set_name: "Foundations".to_string(),
                collector_number: collector_number.to_string(),
                language_code: LanguageCode::FR,
                foil: false,
                rarity_code: RarityCode::C,
                quantity: 3,
                scryfall_id: Uuid::parse_str("4409a063-bf2a-4a49-803e-3ce6bd474353").unwrap(),
                purchase_price: Some(8),
                added_at: Utc.with_ymd_and_hms(2026, 2, 5, 20, 44, 45).unwrap()
                    + chrono::Duration::milliseconds(815),
            }
        }

        /// What the parser read, in the shape of what was written.
        fn exported_of(parsed: ImportedCard) -> ExportedCard {
            let CollectionEntry::Mine {
                quantity,
                purchase_price,
                added_at,
                ..
            } = parsed.card.collection_entry
            else {
                panic!("expected CollectionEntry::Mine");
            };
            ExportedCard {
                binder_name: parsed.binder_name,
                name: parsed.card.name,
                set_code: parsed.card.set_name.code,
                set_name: parsed.card.set_name.name,
                collector_number: parsed.card.id.card_id.impression.collector_number,
                language_code: parsed.card.id.card_id.language_code,
                foil: parsed.card.id.foil,
                rarity_code: parsed.card.rarity_code,
                quantity,
                scryfall_id: parsed.card.scryfall_id,
                purchase_price,
                added_at,
            }
        }

        #[test]
        fn write_cards_fixes_the_header_and_a_complete_line() {
            let csv = write_cards(&[exported("87")]).unwrap();

            assert_eq!(
                csv,
                format!(
                    "{HEADER}\r\n\
                     bulk,binder,Goblin Boarders,FDN,Foundations,87,normal,common,3,,4409a063-bf2a-4a49-803e-3ce6bd474353,0.08,false,false,false,near_mint,fr,false,EUR,2026-02-05T20:44:45.815Z\r\n"
                )
            );
        }

        #[test]
        fn write_cards_of_an_empty_collection_is_the_header_alone() {
            assert_eq!(write_cards(&[]).unwrap(), format!("{HEADER}\r\n"));
        }

        #[test]
        fn write_cards_leaves_the_binder_and_the_purchase_price_empty_when_absent() {
            let card = ExportedCard {
                binder_name: None,
                purchase_price: None,
                ..exported("87")
            };

            let csv = write_cards(&[card]).unwrap();

            assert!(csv.contains("\r\n,binder,Goblin Boarders,"));
            assert!(csv.contains(",4409a063-bf2a-4a49-803e-3ce6bd474353,,false,"));
        }

        #[test]
        fn a_written_collection_is_read_back_identically_by_the_import() {
            let languages = [
                LanguageCode::DE,
                LanguageCode::EN,
                LanguageCode::FR,
                LanguageCode::IT,
                LanguageCode::JA,
                LanguageCode::SP,
            ];
            let rarities = [
                RarityCode::C,
                RarityCode::U,
                RarityCode::R,
                RarityCode::M,
                RarityCode::S,
            ];
            let mut cards: Vec<ExportedCard> = languages
                .into_iter()
                .enumerate()
                .map(|(i, language_code)| ExportedCard {
                    language_code,
                    rarity_code: rarities[i % rarities.len()].clone(),
                    foil: i % 2 == 0,
                    ..exported(&format!("{}", 100 + i))
                })
                .collect();
            cards.extend([
                // Same card, normal and foil, in the same binder and in another one.
                ExportedCard {
                    foil: true,
                    purchase_price: Some(123_456),
                    ..exported("87")
                },
                exported("87"),
                ExportedCard {
                    binder_name: Some("Deck de l'été".to_string()),
                    quantity: 255,
                    ..exported("87")
                },
                // No binder, no purchase price.
                ExportedCard {
                    binder_name: None,
                    purchase_price: None,
                    ..exported("88")
                },
                // Commas, quotes and accents in the names.
                ExportedCard {
                    binder_name: Some("Rares, \"foil\" & co".to_string()),
                    name: "Dwynen, \"Gilt-Leaf\" Daen, l'Éléphant".to_string(),
                    set_name: "Édition, \"spéciale\"".to_string(),
                    added_at: Utc.with_ymd_and_hms(2025, 12, 31, 23, 59, 59).unwrap()
                        + chrono::Duration::microseconds(123_456),
                    ..exported("217")
                },
            ]);

            let csv = write_cards(&cards).unwrap();
            let parsed = parse_cards(&csv).unwrap();

            assert!(parsed.errors.is_empty());
            assert_eq!(parsed.source_lines, cards.len());
            let read: Vec<ExportedCard> = parsed.cards.into_iter().map(exported_of).collect();
            assert_eq!(read, cards);
        }
    }
}
