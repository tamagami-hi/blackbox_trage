use serde::{Deserialize, Serialize};

use super::depth::Side;
use super::money::{Money, Rate, Rounding, sum};

pub(crate) const MICRO_PERCENT_PER_WHOLE: i128 = 100_000_000;

pub(crate) const MAX_MICRO_PERCENT: i64 = 100_000_000;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Tariffs {
    pub(crate) brokerage_per_order_paise: i64,
    pub(crate) sell_securities_transaction_tax: i64,
    pub(crate) exchange_transaction: i64,
    pub(crate) investor_protection_fund: i64,
    pub(crate) securities_board: i64,
    pub(crate) buy_stamp_duty: i64,
    pub(crate) goods_and_services_tax: i64,
}

pub(crate) const PUBLISHED_TARIFFS: Tariffs = Tariffs {
    brokerage_per_order_paise: 2_000,
    sell_securities_transaction_tax: 150_000,
    exchange_transaction: 35_030,
    investor_protection_fund: 500,
    securities_board: 100,
    buy_stamp_duty: 3_000,
    goods_and_services_tax: 18_000_000,
};

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) struct RateCardVersion(u64);

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

const fn mixed(mut hash: u64, value: i128) -> u64 {
    let bytes = (value as u128).to_le_bytes();
    let mut at = 0;
    while at < bytes.len() {
        hash ^= bytes[at] as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
        at += 1;
    }
    hash
}

impl RateCardVersion {
    pub(crate) fn label(self) -> String {
        format!("tariff-{:016x}", self.0)
    }
}

impl std::fmt::Display for RateCardVersion {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "tariff-{:016x}", self.0)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct RateCard {
    pub(crate) version: RateCardVersion,
    pub(crate) brokerage_per_order: Money,
    pub(crate) sell_securities_transaction_tax: Rate,
    pub(crate) exchange_transaction: Rate,
    pub(crate) investor_protection_fund: Rate,
    pub(crate) securities_board: Rate,
    pub(crate) buy_stamp_duty: Rate,
    pub(crate) goods_and_services_tax: Rate,
}

impl RateCard {
    pub(crate) const fn of(tariffs: &Tariffs) -> Self {
        let mut hash = FNV_OFFSET;
        hash = mixed(hash, tariffs.brokerage_per_order_paise as i128);
        hash = mixed(hash, tariffs.sell_securities_transaction_tax as i128);
        hash = mixed(hash, tariffs.exchange_transaction as i128);
        hash = mixed(hash, tariffs.investor_protection_fund as i128);
        hash = mixed(hash, tariffs.securities_board as i128);
        hash = mixed(hash, tariffs.buy_stamp_duty as i128);
        hash = mixed(hash, tariffs.goods_and_services_tax as i128);

        Self {
            version: RateCardVersion(hash),
            brokerage_per_order: Money::from_paise(tariffs.brokerage_per_order_paise),
            sell_securities_transaction_tax: rate(tariffs.sell_securities_transaction_tax),
            exchange_transaction: rate(tariffs.exchange_transaction),
            investor_protection_fund: rate(tariffs.investor_protection_fund),
            securities_board: rate(tariffs.securities_board),
            buy_stamp_duty: rate(tariffs.buy_stamp_duty),
            goods_and_services_tax: rate(tariffs.goods_and_services_tax),
        }
    }
}

const fn rate(micro_percent: i64) -> Rate {
    Rate::new(micro_percent as i128, MICRO_PERCENT_PER_WHOLE)
}

pub(crate) const DHAN_NSE_OPTIONS: RateCard = RateCard::of(&PUBLISHED_TARIFFS);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct LegCharges {
    pub(crate) brokerage: Money,
    pub(crate) securities_transaction_tax: Money,
    pub(crate) exchange_transaction: Money,
    pub(crate) securities_board: Money,
    pub(crate) stamp_duty: Money,
    pub(crate) goods_and_services_tax: Money,
    pub(crate) total: Money,
}

impl LegCharges {
    pub(crate) fn of(card: &RateCard, side: Side, turnover: Money) -> Option<Self> {
        let brokerage = card.brokerage_per_order;

        let securities_transaction_tax = match side {
            Side::Sell => turnover.scaled(card.sell_securities_transaction_tax, Rounding::Rupee)?,
            Side::Buy => Money::ZERO,
        };

        let exchange_transaction = turnover.scaled(
            card.exchange_transaction
                .plus(card.investor_protection_fund)?,
            Rounding::Paise,
        )?;

        let securities_board = turnover.scaled(card.securities_board, Rounding::Paise)?;

        let stamp_duty = match side {
            Side::Buy => turnover.scaled(card.buy_stamp_duty, Rounding::Paise)?,
            Side::Sell => Money::ZERO,
        };

        let goods_and_services_tax = sum([brokerage, exchange_transaction, securities_board])?
            .scaled(card.goods_and_services_tax, Rounding::Paise)?;

        let total = sum([
            brokerage,
            securities_transaction_tax,
            exchange_transaction,
            securities_board,
            stamp_duty,
            goods_and_services_tax,
        ])?;

        Some(Self {
            brokerage,
            securities_transaction_tax,
            exchange_transaction,
            securities_board,
            stamp_duty,
            goods_and_services_tax,
            total,
        })
    }
}

#[cfg(test)]
#[path = "../../tests/strategy/fees.rs"]
mod tests;
