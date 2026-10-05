use super::confirm::refused;
use crate::box_arbitrage::execution::orders::{EntryOrder, QuoteRefusal};
use crate::box_arbitrage::strategy::box_math::BOX_LEGS;
use crate::common::depth::Side;
use crate::common::money::{Money, format_rupees};
use crate::dhan::feed_packets::Depth;
use crate::dhan::quotes::{Quotes, Traded};

pub(crate) fn traded_for(quotes: &Quotes, ids: [i32; BOX_LEGS]) -> [Option<Traded>; BOX_LEGS] {
    ids.map(|id| quotes.traded.get(&id).copied())
}

fn rupees(price_units: i64) -> String {
    format_rupees(Money::from_units(i128::from(price_units)))
}

pub(crate) fn unproven(
    order: &EntryOrder,
    traded: &[Option<Traded>; BOX_LEGS],
    now_s: i64,
) -> Option<String> {
    let seconds = order.execution.trade_proof_seconds;
    let ticks = order.execution.trade_proof_ticks;
    if seconds.is_none() && ticks.is_none() {
        return None;
    }
    let tick = order.quoting.tick_size_units;
    for (leg, trade) in order.proposal.legs.iter().zip(traded) {
        let role = leg.role.label();
        let Some(trade) = trade else {
            return Some(format!("Dhan's quote gave no last trade for its {role}"));
        };
        if let Some(seconds) = seconds {
            let Some(at_s) = trade.last_trade_at_s else {
                return Some(format!("its {role} shows no trade at all"));
            };
            let age = now_s.saturating_sub(at_s);
            if age > i64::from(seconds) {
                return Some(format!(
                    "its {role} last traded {age}s ago, beyond the {seconds}s trade proof"
                ));
            }
        }
        if let Some(ticks) = ticks {
            let Some(last) = trade.last_price_units else {
                return Some(format!("its {role} has no last traded price"));
            };
            if tick <= 0 {
                return Some(format!("its {role} has no tick size to measure by"));
            }
            let limit = leg.limit.units();
            let away = limit.abs_diff(last);
            if away > u64::from(ticks) * tick.unsigned_abs() {
                let side = match leg.side {
                    Side::Buy => "buy",
                    Side::Sell => "sell",
                };
                return Some(format!(
                    "its {role} {side} limit {} sits {} ticks from its last trade at {}, beyond \
                     the {ticks}-tick trade proof",
                    rupees(limit),
                    away.div_ceil(tick.unsigned_abs()),
                    rupees(last)
                ));
            }
        }
    }
    None
}

pub(crate) fn unproven_refusal(
    order: &EntryOrder,
    quoted: &[Depth; BOX_LEGS],
    detail: &str,
    now_ms: i64,
) -> Box<QuoteRefusal> {
    let mut refusal = refused(
        order,
        Some(quoted),
        &format!("at Dhan's quote no trade proves its levels: {detail}"),
    );
    if let Some(seconds) = order.execution.trade_proof_seconds {
        refusal.refutation.until_ms = Some(now_ms + i64::from(seconds) * 1_000);
    }
    refusal
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/margin/proof.rs"]
mod tests;
