use std::{fs, path::Path};

use anyhow::{Context, Result, bail};

use super::segments::{ExchangeSegment, derivative_segment, spot_segment};
use crate::market::parse_iso_date;

pub(crate) const STRIKE_SCALE: f64 = 100_000.0;

const MAX_PRICE: f64 = 100_000_000.0;
const MAX_LOT_SIZE: f64 = 1_000_000.0;
const MAX_FREEZE_QUANTITY: f64 = 1_000_000_000.0;
const PAISE_TO_PRICE_UNITS: f64 = 1_000.0;
const PAISE_PER_RUPEE: f64 = 100.0;
const MIN_TICK_UNITS: i64 = 100;
const MAX_TICK_UNITS: i64 = 1_000_000;

pub(crate) fn to_strike_units(price: f64) -> i64 {
    (price * STRIKE_SCALE).round() as i64
}

pub(crate) fn to_price_units(price: f64) -> Option<i64> {
    (price.is_finite() && price > 0.0 && price <= MAX_PRICE).then(|| to_strike_units(price))
}

pub(crate) fn to_quoted_price_units(price: f64) -> Option<i64> {
    to_price_units(price)?;
    Some(((price * PAISE_PER_RUPEE).round() * PAISE_TO_PRICE_UNITS) as i64)
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) enum OptionType {
    Call,
    Put,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) enum ChainKind {
    Index,
    Stock,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) enum SpotKind {
    Index,
    Equity,
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) struct UnderlyingKey {
    pub(crate) segment: ExchangeSegment,
    pub(crate) symbol: String,
}

impl UnderlyingKey {
    pub(crate) fn new(segment: ExchangeSegment, symbol: impl Into<String>) -> Self {
        Self {
            segment,
            symbol: symbol.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OptionContract {
    pub(crate) segment: ExchangeSegment,
    pub(crate) security_id: String,
    pub(crate) underlying_symbol: String,
    pub(crate) underlying_security_id: String,
    pub(crate) expiry: String,
    pub(crate) strike_units: i64,
    pub(crate) option_type: OptionType,
    pub(crate) lot_size: u32,
    pub(crate) tick_size_units: i64,
    pub(crate) freeze_quantity: u32,
    pub(crate) kind: ChainKind,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SpotRow {
    pub(crate) segment: ExchangeSegment,
    pub(crate) security_id: String,
    pub(crate) exchange_id: String,
    pub(crate) underlying_symbol: String,
    pub(crate) symbol_name: String,
    pub(crate) series: String,
    pub(crate) kind: SpotKind,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct InstrumentMaster {
    pub(crate) options: Vec<OptionContract>,
    pub(crate) spots: Vec<SpotRow>,
    pub(crate) report: ParseReport,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ParseReport {
    pub(crate) total_rows: usize,
    pub(crate) option_rows: usize,
    pub(crate) spot_rows: usize,
    pub(crate) ignored_instrument: usize,
    pub(crate) skipped_bad_security_id: usize,
    pub(crate) skipped_bad_expiry: usize,
    pub(crate) skipped_bad_strike: usize,
    pub(crate) skipped_bad_option_type: usize,
    pub(crate) skipped_missing_underlying: usize,
    pub(crate) skipped_bad_lot_size: usize,
    pub(crate) skipped_bad_tick_size: usize,
    pub(crate) unstated_freeze_quantity: usize,
    pub(crate) skipped_unsupported_segment: usize,
    pub(crate) skipped_duplicate: usize,
}

const COLUMNS: &[(&str, &[&str])] = &[
    ("EXCH_ID", &["EXCHANGE", "EXCH"]),
    ("SEGMENT", &["SEGMENT_NAME"]),
    ("SECURITY_ID", &["SECURITYID"]),
    ("INSTRUMENT", &["INSTRUMENT_NAME"]),
    ("UNDERLYING_SYMBOL", &["UNDERLYING", "SEM_UNDERLYING"]),
    ("UNDERLYING_SECURITY_ID", &["UNDERLYINGSECURITYID"]),
    ("SERIES", &["SEM_SERIES"]),
    ("SYMBOL_NAME", &["TRADING_SYMBOL", "SEM_TRADING_SYMBOL"]),
    ("SM_EXPIRY_DATE", &["EXPIRY_DATE", "SEM_EXPIRY_DATE"]),
    ("STRIKE_PRICE", &["SEM_STRIKE_PRICE"]),
    ("OPTION_TYPE", &["SEM_OPTION_TYPE"]),
    ("LOT_SIZE", &["SEM_LOT_UNITS"]),
    ("TICK_SIZE", &["SEM_TICK_SIZE"]),
    ("SM_FREEZE_QTY", &["FREEZE_QTY", "SEM_FREEZE_QTY"]),
];

struct Header {
    exchange_id: Option<usize>,
    segment: Option<usize>,
    security_id: Option<usize>,
    instrument: Option<usize>,
    underlying_symbol: Option<usize>,
    underlying_security_id: Option<usize>,
    series: Option<usize>,
    symbol_name: Option<usize>,
    expiry: Option<usize>,
    strike_price: Option<usize>,
    option_type: Option<usize>,
    lot_size: Option<usize>,
    tick_size: Option<usize>,
    freeze_quantity: Option<usize>,
}

pub(crate) fn load_instrument_master(path: impl AsRef<Path>) -> Result<InstrumentMaster> {
    let path = path.as_ref();
    let text = fs::read_to_string(path)
        .with_context(|| format!("failed to read instrument master: {}", path.display()))?;

    parse_instrument_master(&text)
        .with_context(|| format!("failed to parse instrument master: {}", path.display()))
}

pub(crate) fn parse_instrument_master(text: &str) -> Result<InstrumentMaster> {
    let mut lines = text.lines().filter(|line| !line.trim().is_empty());
    let header_line = lines.next().context("instrument master is empty")?;
    let header = Header::locate(&split_csv_line(header_line));

    let security_id_at = header
        .security_id
        .context("instrument master has no SECURITY_ID column")?;

    let mut master = InstrumentMaster::default();
    let mut seen = std::collections::HashSet::new();

    for line in lines {
        let cells = split_csv_line(line);
        master.report.total_rows += 1;

        let instrument = header.field(&cells, header.instrument);
        let Some(class) = classify(instrument) else {
            master.report.ignored_instrument += 1;
            continue;
        };

        let security_id = cells.get(security_id_at).map(String::as_str).unwrap_or("");
        if !is_valid_security_id(security_id) {
            master.report.skipped_bad_security_id += 1;
            continue;
        }

        let exchange_id = header.field(&cells, header.exchange_id);
        let segment_code = header.field(&cells, header.segment);
        let underlying_symbol = header.field(&cells, header.underlying_symbol);

        match class {
            Class::Option(kind) => {
                let Ok(segment) = derivative_segment(exchange_id, segment_code) else {
                    master.report.skipped_unsupported_segment += 1;
                    continue;
                };
                if !seen.insert((segment, security_id.to_owned())) {
                    master.report.skipped_duplicate += 1;
                    continue;
                }

                let expiry = header.field(&cells, header.expiry);
                if parse_iso_date(expiry).is_err() {
                    master.report.skipped_bad_expiry += 1;
                    continue;
                }
                let Some(strike_units) = parse_strike(header.field(&cells, header.strike_price))
                else {
                    master.report.skipped_bad_strike += 1;
                    continue;
                };
                let Some(option_type) = parse_option_type(header.field(&cells, header.option_type))
                else {
                    master.report.skipped_bad_option_type += 1;
                    continue;
                };
                if underlying_symbol.is_empty() {
                    master.report.skipped_missing_underlying += 1;
                    continue;
                }
                let Some(lot_size) = parse_lot_size(header.field(&cells, header.lot_size)) else {
                    master.report.skipped_bad_lot_size += 1;
                    continue;
                };
                let Some(tick_size_units) = parse_tick_size(header.field(&cells, header.tick_size))
                else {
                    master.report.skipped_bad_tick_size += 1;
                    continue;
                };
                let freeze_quantity =
                    parse_freeze_quantity(header.field(&cells, header.freeze_quantity));
                if freeze_quantity.is_none() {
                    master.report.unstated_freeze_quantity += 1;
                }

                master.options.push(OptionContract {
                    segment,
                    security_id: security_id.to_owned(),
                    underlying_symbol: underlying_symbol.to_owned(),
                    underlying_security_id: header
                        .field(&cells, header.underlying_security_id)
                        .to_owned(),
                    expiry: expiry.to_owned(),
                    strike_units,
                    option_type,
                    lot_size,
                    tick_size_units,
                    freeze_quantity: freeze_quantity.unwrap_or(0),
                    kind,
                });
                master.report.option_rows += 1;
            }
            Class::Spot(kind) => {
                let Ok(segment) = spot_segment(exchange_id, segment_code, instrument) else {
                    master.report.skipped_unsupported_segment += 1;
                    continue;
                };
                if !seen.insert((segment, security_id.to_owned())) {
                    master.report.skipped_duplicate += 1;
                    continue;
                }

                master.spots.push(SpotRow {
                    segment,
                    security_id: security_id.to_owned(),
                    exchange_id: exchange_id.to_owned(),
                    underlying_symbol: underlying_symbol.to_owned(),
                    symbol_name: header.field(&cells, header.symbol_name).to_owned(),
                    series: header.field(&cells, header.series).to_owned(),
                    kind,
                });
                master.report.spot_rows += 1;
            }
        }
    }

    if master.options.is_empty() {
        bail!(
            "instrument master yielded no option contracts from {} rows; the layout has probably changed",
            master.report.total_rows
        );
    }
    Ok(master)
}

enum Class {
    Option(ChainKind),
    Spot(SpotKind),
}

fn classify(instrument: &str) -> Option<Class> {
    match instrument {
        "OPTIDX" => Some(Class::Option(ChainKind::Index)),
        "OPTSTK" => Some(Class::Option(ChainKind::Stock)),
        "INDEX" => Some(Class::Spot(SpotKind::Index)),
        "EQUITY" => Some(Class::Spot(SpotKind::Equity)),
        _ => None,
    }
}

pub(crate) fn security_id_of(value: &str) -> Option<i32> {
    let parsed = value.parse::<i32>().ok()?;
    (parsed > 0 && parsed.to_string() == value).then_some(parsed)
}

fn is_valid_security_id(value: &str) -> bool {
    security_id_of(value).is_some()
}

fn parse_strike(value: &str) -> Option<i64> {
    to_price_units(value.trim().parse::<f64>().ok()?)
}

fn parse_tick_size(value: &str) -> Option<i64> {
    let paise = value.trim().parse::<f64>().ok()?;
    if !paise.is_finite() || paise <= 0.0 {
        return None;
    }
    let units = (paise * PAISE_TO_PRICE_UNITS).round() as i64;
    (MIN_TICK_UNITS..=MAX_TICK_UNITS)
        .contains(&units)
        .then_some(units)
}

fn parse_freeze_quantity(value: &str) -> Option<u32> {
    let quantity = value.trim().parse::<f64>().ok()?;
    (quantity.is_finite()
        && quantity > 0.0
        && quantity.fract() == 0.0
        && quantity <= MAX_FREEZE_QUANTITY)
        .then_some(quantity as u32)
}

fn parse_option_type(value: &str) -> Option<OptionType> {
    match value.trim().to_ascii_uppercase().as_str() {
        "CE" | "CALL" => Some(OptionType::Call),
        "PE" | "PUT" => Some(OptionType::Put),
        _ => None,
    }
}

fn parse_lot_size(value: &str) -> Option<u32> {
    let size = value.trim().parse::<f64>().ok()?;
    (size.is_finite() && size > 0.0 && size.fract() == 0.0 && size <= MAX_LOT_SIZE)
        .then_some(size as u32)
}

impl Header {
    fn locate(header: &[String]) -> Self {
        let normalized: Vec<String> = header.iter().map(|name| normalize_column(name)).collect();
        let find = |names: &(&str, &[&str])| -> Option<usize> {
            std::iter::once(names.0)
                .chain(names.1.iter().copied())
                .find_map(|name| {
                    let want = normalize_column(name);
                    normalized.iter().position(|actual| *actual == want)
                })
        };

        let resolved: Vec<Option<usize>> = COLUMNS.iter().map(find).collect();
        Self {
            exchange_id: resolved[0],
            segment: resolved[1],
            security_id: resolved[2],
            instrument: resolved[3],
            underlying_symbol: resolved[4],
            underlying_security_id: resolved[5],
            series: resolved[6],
            symbol_name: resolved[7],
            expiry: resolved[8],
            strike_price: resolved[9],
            option_type: resolved[10],
            lot_size: resolved[11],
            tick_size: resolved[12],
            freeze_quantity: resolved[13],
        }
    }

    fn field<'row>(&self, cells: &'row [String], at: Option<usize>) -> &'row str {
        at.and_then(|at| cells.get(at))
            .map(|cell| cell.trim())
            .unwrap_or("")
    }
}

fn normalize_column(name: &str) -> String {
    name.trim()
        .to_ascii_uppercase()
        .chars()
        .map(|character| match character {
            ' ' | '-' => '_',
            other => other,
        })
        .collect()
}

fn split_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut characters = line.chars().peekable();

    while let Some(character) = characters.next() {
        match character {
            '"' if in_quotes && characters.peek() == Some(&'"') => {
                current.push('"');
                characters.next();
            }
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => fields.push(std::mem::take(&mut current)),
            other => current.push(other),
        }
    }
    fields.push(current);
    fields
}

#[cfg(test)]
#[path = "../../../tests/dhan_api/instruments/master.rs"]
mod tests;
