use super::box_math::{BoxRequest, EntryBudgets, Role, Unavailable, expected_net, signed_payoff};
use crate::common::depth::Side;
use crate::common::fees::RateCard;
use crate::common::money::{Money, Price, Quantity, Rounding};
use crate::dhan::feed_packets::Depth;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ReferenceEntry {
    pub(crate) debit: Money,
    pub(crate) gross_edge: Money,
    pub(crate) entry_charges: Money,
    pub(crate) exit_charge_estimate: Money,
    pub(crate) expected_net: Money,
}

pub(crate) fn evaluate_entry_slowly(
    request: &BoxRequest,
    card: &RateCard,
    budgets: &EntryBudgets,
) -> Result<ReferenceEntry, Unavailable> {
    let width_units = request
        .upper_strike_units
        .checked_sub(request.lower_strike_units)
        .ok_or(Unavailable::Overflow)?;
    if width_units <= 0 {
        return Err(Unavailable::StrikesNotAscending);
    }

    let terms = request.legs[0].terms;
    if request.legs.iter().any(|leg| leg.terms != terms) {
        return Err(Unavailable::MismatchedTerms);
    }
    let quantity = Quantity::from_lots(terms.lot_size, request.lot_multiplier)
        .ok_or(Unavailable::UnusableQuantity)?;

    let mut debit = Money::ZERO;
    let mut entry_charges = Money::ZERO;
    let mut exit_charge_estimate = Money::ZERO;

    for (index, role) in Role::ORDER.into_iter().enumerate() {
        let side = role.entry_side(request.direction);
        let turnover = consume_unit_by_unit(&request.legs[index].depth, side, quantity)
            .ok_or(Unavailable::InsufficientDepth(role))?;

        debit = match side {
            Side::Buy => debit.add(turnover),
            Side::Sell => debit.sub(turnover),
        }
        .ok_or(Unavailable::Overflow)?;

        entry_charges = entry_charges
            .add(charge_head_by_head(card, side, turnover).ok_or(Unavailable::UnpricedCharges)?)
            .ok_or(Unavailable::Overflow)?;
        exit_charge_estimate = exit_charge_estimate
            .add(
                charge_head_by_head(card, side.reversed(), turnover)
                    .ok_or(Unavailable::UnpricedCharges)?,
            )
            .ok_or(Unavailable::Overflow)?;
    }

    let gross_edge = signed_payoff(request.direction, width_units, quantity)
        .ok_or(Unavailable::Overflow)?
        .sub(debit)
        .ok_or(Unavailable::Overflow)?;

    Ok(ReferenceEntry {
        debit,
        gross_edge,
        entry_charges,
        exit_charge_estimate,
        expected_net: expected_net(gross_edge, entry_charges, exit_charge_estimate, budgets)
            .ok_or(Unavailable::Overflow)?,
    })
}

fn consume_unit_by_unit(depth: &Depth, side: Side, quantity: Quantity) -> Option<Money> {
    let wanted = quantity.units();
    let mut prices = Vec::with_capacity(wanted as usize);

    for level in depth {
        let resting = match side {
            Side::Buy => level.ask,
            Side::Sell => level.bid,
        };
        if !resting.is_available() {
            continue;
        }
        let price = Price::from_units(resting.price_units?)?;
        for _ in 0..resting.quantity {
            if prices.len() >= wanted as usize {
                break;
            }
            prices.push(price);
        }
    }

    if prices.len() != wanted as usize {
        return None;
    }

    let single = Quantity::from_units(1)?;
    prices.into_iter().try_fold(Money::ZERO, |total, price| {
        total.add(Money::of(price, single)?)
    })
}

fn charge_head_by_head(card: &RateCard, side: Side, turnover: Money) -> Option<Money> {
    let brokerage = card.brokerage_per_order;
    let exchange = turnover.scaled(
        card.exchange_transaction
            .plus(card.investor_protection_fund)?,
        Rounding::Paise,
    )?;
    let securities_board = turnover.scaled(card.securities_board, Rounding::Paise)?;

    let mut total = brokerage;
    total = total.add(exchange)?;
    total = total.add(securities_board)?;
    if side == Side::Sell {
        total =
            total.add(turnover.scaled(card.sell_securities_transaction_tax, Rounding::Rupee)?)?;
    }
    if side == Side::Buy {
        total = total.add(turnover.scaled(card.buy_stamp_duty, Rounding::Paise)?)?;
    }
    let taxable = brokerage.add(exchange)?.add(securities_board)?;
    total.add(taxable.scaled(card.goods_and_services_tax, Rounding::Paise)?)
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/strategy/oracle.rs"]
mod tests;
