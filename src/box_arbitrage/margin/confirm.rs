use super::cover::{
    Deeper, at_limits, covered_limits, deepest, ladder, ladders, levels_of, walked_limit,
};
use crate::box_arbitrage::execution::orders::{
    Because, EntryOrder, EntryProposal, ExitOrder, Pricing, ProposedLeg, QuoteRefusal, Refused,
    Refutation, UnwindLeg, UnwindOrder,
};
use crate::box_arbitrage::execution::plan::priced_limit;
use crate::box_arbitrage::strategy::box_math::{
    BOX_LEGS, Forced, LegQuote, evaluate_exit, expected_net, net_debit, plan_exit, signed_payoff,
};
use crate::box_arbitrage::strategy::exit_math::{ClosingLeg, DeepLeg};
use crate::common::depth::{Side, SideSummary, padded, touch, walk, walk_resting};
use crate::common::fees::LegCharges;
use crate::common::money::{Money, Quantity, format_rupees};
use crate::dhan::depth_packets::DeepLevels;
use crate::dhan::feed_packets::{Depth, DepthSide};

const OVERFLOW: &str = "the box overflowed while it was re-priced";

struct Repriced {
    legs: [ProposedLeg; BOX_LEGS],
    debit: Money,
    gross_edge: Money,
    entry_charges: Money,
    exit_charge_estimate: Money,
    expected_net: Money,
}

pub(crate) fn confirm_entry(
    order: EntryOrder,
    quoted: &[Depth; BOX_LEGS],
) -> Result<EntryOrder, Box<QuoteRefusal>> {
    let repriced = match reprice(&order, quoted) {
        Ok(repriced) => repriced,
        Err(detail) => return Err(refused(&order, Some(quoted), &detail)),
    };
    let gate = order.budgets.entry_gate;
    if repriced.expected_net < gate {
        let detail = format!(
            "at Dhan's quote it nets {} against the {} gate, where the feed showed {}",
            format_rupees(repriced.expected_net),
            format_rupees(gate),
            format_rupees(order.proposal.expected_net)
        );
        return Err(refused(&order, Some(quoted), &detail));
    }
    let proposal = EntryProposal {
        legs: repriced.legs,
        debit: repriced.debit,
        gross_edge: repriced.gross_edge,
        entry_charges: repriced.entry_charges,
        exit_charge_estimate: repriced.exit_charge_estimate,
        expected_net: repriced.expected_net,
        ..order.proposal
    };
    Ok(EntryOrder { proposal, ..order })
}

pub(crate) fn refused(
    order: &EntryOrder,
    quoted: Option<&[Depth; BOX_LEGS]>,
    detail: &str,
) -> Box<QuoteRefusal> {
    let legs = &order.proposal.legs;
    let box_key = order.proposal.identity.box_key.clone();
    Box::new(QuoteRefusal {
        refused: Refused::Entry,
        because: Because::Price,
        refutation: Refutation {
            security_ids: order.proposal.identity.security_ids,
            direction: order.proposal.direction,
            generation: order.quoting.generation,
            stale: stale_legs(
                &legs.map(|leg| (leg.side, leg.depth)),
                quoted,
                order.quoting.book_revisions,
            ),
            until_ms: None,
        },
        detail: format!("{box_key} was not sent: {detail}"),
        box_key,
    })
}

pub(crate) fn unread(order: &EntryOrder, until_ms: Option<i64>, detail: &str) -> Box<QuoteRefusal> {
    let mut refusal = refused(order, None, detail);
    refusal.refutation.until_ms = until_ms;
    refusal.because = Because::Unquoted;
    refusal
}

pub(crate) fn unmeasured(order: &EntryOrder, until_ms: i64, detail: &str) -> Box<QuoteRefusal> {
    let mut refusal = refused(order, None, detail);
    refusal.refutation.until_ms = Some(until_ms);
    refusal.because = Because::MarginUnmeasured;
    refusal
}

pub(crate) fn unread_exit(
    order: &ExitOrder,
    until_ms: Option<i64>,
    detail: &str,
) -> Box<QuoteRefusal> {
    let mut refusal = refused_exit(order, None, detail);
    refusal.refutation.until_ms = until_ms;
    refusal.because = Because::Unquoted;
    refusal
}

pub(crate) fn stale_legs(
    feed: &[(Side, Depth); BOX_LEGS],
    quoted: Option<&[Depth; BOX_LEGS]>,
    revisions: [u64; BOX_LEGS],
) -> [Option<u64>; BOX_LEGS] {
    let disagreeing: [bool; BOX_LEGS] = match quoted {
        Some(quoted) => std::array::from_fn(|at| {
            let (side, depth) = &feed[at];
            touch_price(depth, *side) != touch_price(&quoted[at], *side)
        }),
        None => [true; BOX_LEGS],
    };
    let any = disagreeing.contains(&true);
    std::array::from_fn(|at| (disagreeing[at] || !any).then_some(revisions[at]))
}

pub(crate) fn confirm_exit(
    order: ExitOrder,
    quoted: &[Depth; BOX_LEGS],
    deeper: &Deeper,
) -> Result<ExitOrder, Box<QuoteRefusal>> {
    let walked = if order.basis.policy.twenty_level_walk {
        deeper
    } else {
        &[None; BOX_LEGS]
    };
    let ladders = ladders(quoted, walked, &order.basis.terms);
    match reprice_exit(&order, quoted, &ladders) {
        Ok(Some(repriced)) => Ok(repriced),
        Ok(None) => Err(refused_exit(
            &order,
            Some(quoted),
            &format!(
                "at Dhan's quote its {} exit no longer holds",
                order.reason.label()
            ),
        )),
        Err(_) if order.basis.forced != Forced::No => Ok(forced_at_quote(order, quoted, &ladders)),
        Err(detail) => Err(refused_exit(&order, Some(quoted), &detail)),
    }
}

fn forced_at_quote(
    order: ExitOrder,
    quoted: &[Depth; BOX_LEGS],
    ladders: &[DeepLeg; BOX_LEGS],
) -> ExitOrder {
    let quantity = order.basis.position.quantity;
    let closing = std::array::from_fn(|at| {
        let leg = order.closing[at];
        let tick = order.basis.terms[at].tick_size_units;
        let limit = walked_limit(&ladders[at], leg.side, quantity)
            .or_else(|| deepest(levels_of(&ladders[at], leg.side)))
            .unwrap_or(leg.limit_price);
        ClosingLeg {
            limit_price: priced_limit(
                limit,
                leg.side,
                order.order_type,
                order.aggressive_limit_ticks,
                tick,
            )
            .unwrap_or(limit),
            ..leg
        }
    });
    ExitOrder {
        closing,
        quotes: *quoted,
        ..order
    }
}

pub(crate) fn refused_exit(
    order: &ExitOrder,
    quoted: Option<&[Depth; BOX_LEGS]>,
    detail: &str,
) -> Box<QuoteRefusal> {
    let feed = std::array::from_fn(|at| (order.closing[at].side, order.quotes[at]));
    Box::new(QuoteRefusal {
        box_key: order.intent.to_string(),
        refused: Refused::Exit,
        because: Because::Price,
        refutation: Refutation {
            security_ids: order.security_ids,
            direction: order.basis.position.direction,
            generation: order.basis.generation,
            stale: stale_legs(&feed, quoted, order.basis.book_revisions),
            until_ms: None,
        },
        detail: format!("{} stays open: {detail}", order.intent),
    })
}

fn reprice_exit(
    order: &ExitOrder,
    quoted: &[Depth; BOX_LEGS],
    ladders: &[DeepLeg; BOX_LEGS],
) -> Result<Option<ExitOrder>, String> {
    let basis = &order.basis;
    let legs: [LegQuote; BOX_LEGS] = std::array::from_fn(|at| LegQuote {
        depth: quoted[at],
        terms: basis.terms[at],
    });
    let closing = plan_exit(&basis.position, &legs, &order.card)
        .map_err(|reason| format!("Dhan's book cannot close it: {}", reason.label()))?;
    let economics = evaluate_exit(&basis.position, &closing, &basis.policy, basis.forced)
        .map_err(|reason| format!("its exit at Dhan's quote is unpriced: {}", reason.label()))?;
    if economics.reason.is_none() {
        return Ok(None);
    }
    let Some(closing) = limited(order, closing, ladders)? else {
        return Ok(None);
    };
    let mut priced = closing;
    for (leg, terms) in priced.iter_mut().zip(basis.terms) {
        leg.limit_price = priced_limit(
            leg.limit_price,
            leg.side,
            order.order_type,
            order.aggressive_limit_ticks,
            terms.tick_size_units,
        )
        .ok_or(OVERFLOW)?;
    }
    Ok(Some(ExitOrder {
        closing: priced,
        quotes: *quoted,
        closing_credit: economics.closing_credit,
        exit_charge_estimate: economics.exit_charge_estimate,
        net_pnl: economics.net_pnl,
        realisable_net: economics.realisable_net,
        ..order.clone()
    }))
}

fn limited(
    order: &ExitOrder,
    closing: [ClosingLeg; BOX_LEGS],
    ladders: &[DeepLeg; BOX_LEGS],
) -> Result<Option<[ClosingLeg; BOX_LEGS]>, String> {
    let basis = &order.basis;
    let quantity = basis.position.quantity;
    let limits = match (basis.forced, basis.policy.depth_cover) {
        (Forced::No, Some(cover)) => covered_limits(ladders, &closing, quantity, cover)
            .ok_or_else(|| {
                format!(
                    "a leg's book does not hold {cover} times the {} held within Dhan's five \
                     quoted levels, or the 20-level book's twenty with the 20-level exit walk on, \
                     so the merit exit waits for depth (EXT-7)",
                    quantity.units()
                )
            })?,
        _ if basis.policy.twenty_level_walk => std::array::from_fn(|at| {
            walked_limit(&ladders[at], closing[at].side, quantity)
                .unwrap_or(closing[at].limit_price)
        }),
        _ => return Ok(Some(closing)),
    };
    if basis.forced == Forced::No {
        let worst = at_limits(&closing, limits, quantity, &order.card).ok_or(OVERFLOW)?;
        let rechecked = evaluate_exit(&basis.position, &worst, &basis.policy, basis.forced)
            .map_err(|reason| format!("its exit at its limits is unpriced: {}", reason.label()))?;
        if rechecked.reason.is_none() {
            return Ok(None);
        }
    }
    Ok(Some(std::array::from_fn(|at| ClosingLeg {
        limit_price: limits[at],
        ..closing[at]
    })))
}

fn reprice(order: &EntryOrder, quoted: &[Depth; BOX_LEGS]) -> Result<Repriced, String> {
    let proposal = &order.proposal;
    let tick = order.quoting.tick_size_units;
    let mut legs = proposal.legs;
    let mut entry_charges = Money::ZERO;
    let mut exit_charge_estimate = Money::ZERO;
    for (leg, depth) in legs.iter_mut().zip(quoted) {
        let summary = summary_of(depth, leg.side, proposal.quantity, order.quoting.pricing)
            .ok_or_else(|| {
                format!(
                    "Dhan's book for {} cannot fill {} units",
                    leg.role.label(),
                    proposal.quantity.units()
                )
            })?;
        let walked = summary.limit_price(tick).ok_or(OVERFLOW)?;
        leg.limit = priced_limit(
            walked,
            leg.side,
            order.execution.order_type,
            order.execution.aggressive_limit_ticks,
            tick,
        )
        .ok_or(OVERFLOW)?;
        leg.reference_turnover = summary.turnover;
        leg.depth = *depth;
        let charges = |side: Side| {
            LegCharges::of(&order.card, side, summary.turnover).map(|charges| charges.total)
        };
        entry_charges = charges(leg.side)
            .and_then(|total| entry_charges.add(total))
            .ok_or(OVERFLOW)?;
        exit_charge_estimate = charges(leg.side.reversed())
            .and_then(|total| exit_charge_estimate.add(total))
            .ok_or(OVERFLOW)?;
    }
    let debit =
        net_debit(legs.iter().map(|leg| (leg.side, leg.reference_turnover))).ok_or(OVERFLOW)?;
    let gross_edge = signed_payoff(proposal.direction, proposal.width_units, proposal.quantity)
        .and_then(|payoff| payoff.sub(debit))
        .ok_or(OVERFLOW)?;
    let expected_net = expected_net(
        gross_edge,
        entry_charges,
        exit_charge_estimate,
        &order.budgets,
    )
    .ok_or(OVERFLOW)?;
    Ok(Repriced {
        legs,
        debit,
        gross_edge,
        entry_charges,
        exit_charge_estimate,
        expected_net,
    })
}

pub(crate) fn summary_of(
    depth: &Depth,
    side: Side,
    quantity: Quantity,
    pricing: Pricing,
) -> Option<SideSummary> {
    match pricing {
        Pricing::Touch => touch(depth, side, quantity),
        Pricing::Depth { pad_percent } => walk(&padded(depth, pad_percent), side, quantity),
    }
}

pub(crate) fn confirm_unwind(order: UnwindOrder, quoted: &[Depth; BOX_LEGS]) -> UnwindOrder {
    let legs: [UnwindLeg; BOX_LEGS] = std::array::from_fn(|at| {
        let leg = order.legs[at];
        let levels = ladder(&quoted[at], None, leg.side);
        unwind_leg_at(leg, &quoted[at], &levels)
    });
    let reference_credit = net_debit(legs.iter().map(|leg| (leg.side, leg.reference_turnover)))
        .and_then(Money::negated)
        .unwrap_or(order.reference_credit);
    UnwindOrder {
        legs,
        reference_credit,
        ..order
    }
}

fn unwind_leg_at(leg: UnwindLeg, depth: &Depth, levels: &DeepLevels) -> UnwindLeg {
    let Some(quantity) = Quantity::from_units(leg.quantity_units) else {
        return leg;
    };
    let walked = walk_resting(levels, leg.side, quantity)
        .and_then(|walked| Some((walked.limit_price(leg.tick_units)?, walked.turnover)));
    if let Some((limit, turnover)) = walked {
        return UnwindLeg {
            limit: Some(limit),
            reference_turnover: turnover,
            depth: *depth,
            ..leg
        };
    }
    match deepest(levels) {
        Some(limit) => UnwindLeg {
            limit: Some(limit),
            depth: *depth,
            ..leg
        },
        None => leg,
    }
}

fn resting(depth: &Depth, side: Side) -> impl DoubleEndedIterator<Item = DepthSide> + '_ {
    depth.iter().map(move |level| match side {
        Side::Buy => level.ask,
        Side::Sell => level.bid,
    })
}

pub(super) fn touch_price(depth: &Depth, side: Side) -> Option<i64> {
    resting(depth, side)
        .find(DepthSide::is_available)
        .and_then(|found| found.price_units)
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/margin/confirm.rs"]
mod tests;
