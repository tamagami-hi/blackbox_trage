use super::depth::Side;
use super::money::{Money, Rate, Rounding, sum};

pub(crate) const DHAN_NSE_OPTIONS_UNVERIFIED: &str = "dhan-nse-options-2026-04-01-unverified";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct RateCard {
    pub(crate) version: &'static str,
    pub(crate) brokerage_per_order: Money,
    pub(crate) sell_securities_transaction_tax: Rate,
    pub(crate) exchange_transaction: Rate,
    pub(crate) investor_protection_fund: Rate,
    pub(crate) securities_board: Rate,
    pub(crate) buy_stamp_duty: Rate,
    pub(crate) goods_and_services_tax: Rate,
}

pub(crate) const DHAN_NSE_OPTIONS: RateCard = RateCard {
    version: DHAN_NSE_OPTIONS_UNVERIFIED,
    brokerage_per_order: Money::from_rupees(20),
    sell_securities_transaction_tax: Rate::new(1, 1_000),
    exchange_transaction: Rate::new(3_503, 10_000_000),
    investor_protection_fund: Rate::new(50, 10_000_000),
    securities_board: Rate::new(1, 1_000_000),
    buy_stamp_duty: Rate::new(3, 100_000),
    goods_and_services_tax: Rate::new(18, 100),
};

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
