use super::agreement::DeepRead;
use super::confirm::{refused, unread};
use crate::box_arbitrage::execution::orders::{
    Command, EntryOrder, EntryProposal, Pricing, QuoteRefusal,
};
use crate::box_arbitrage::execution::plan::priced_limit;
use crate::box_arbitrage::execution::records::{EntrySources, SourcedLeg};
use crate::box_arbitrage::strategy::box_math::{BOX_LEGS, Role};
use crate::box_arbitrage::watcher::deep_stage::{
    DeepPair, DeepTerms, deep_walk, priced, turnovers,
};
use crate::common::money::{Money, format_rupees};
use crate::dhan::feed_packets::{Depth, DepthLevel};
use crate::market_data::deep::DeepQuote;
use crate::market_data::snapshot::EvaluationSnapshot;

pub(crate) fn skips_quote(command: &Command) -> bool {
    matches!(command, Command::Enter(order)
        if !order.execution.quote_before_orders && order.quoting.twenty_decided)
}

fn five_of(book: &DeepQuote) -> Depth {
    std::array::from_fn(|level| DepthLevel {
        bid: book.bids[level],
        ask: book.asks[level],
    })
}

fn books_of<'snapshot>(
    order: &EntryOrder,
    snapshot: &'snapshot EvaluationSnapshot,
) -> Option<[&'snapshot DeepQuote; BOX_LEGS]> {
    let [a, b, c, d] = Role::ORDER.map(|role| {
        let leg = order.proposal.legs.iter().find(|leg| leg.role == role)?;
        snapshot
            .deep
            .iter()
            .find(|book| book.security_id == leg.security_id && book.live)
    });
    Some([a?, b?, c?, d?])
}

pub(crate) fn confirm_on_twenty(
    order: EntryOrder,
    snapshot: Option<&EvaluationSnapshot>,
) -> Result<(EntryOrder, DeepRead), Box<QuoteRefusal>> {
    let unlisted = "a leg has no live 20-level book, and Dhan's quote before orders is off";
    let Some(snapshot) = snapshot else {
        return Err(unread(&order, None, unlisted));
    };
    let Some(books) = books_of(&order, snapshot) else {
        return Err(unread(&order, None, unlisted));
    };
    let proposal = &order.proposal;
    let pad_percent = match order.quoting.pricing {
        Pricing::Depth { pad_percent } => pad_percent,
        Pricing::Touch => 0,
    };
    let pair = DeepPair {
        legs_at: books.map(|book| book.at),
        direction: proposal.direction,
        width_units: proposal.width_units,
        quantity: proposal.quantity,
    };
    let Ok(walked) = deep_walk(snapshot, pair, pad_percent) else {
        return Err(refused(
            &order,
            None,
            "the 20-level book cannot fill every leg",
        ));
    };
    let terms = DeepTerms {
        card: &order.card,
        pad_percent,
        budgets: &order.budgets,
    };
    let Some(economics) = priced(pair, terms, turnovers(&walked)) else {
        return Err(refused(&order, None, "its 20-level price overflowed"));
    };
    let gate = order.budgets.entry_gate;
    if economics.expected_net < gate {
        let detail = format!(
            "on the 20-level book it nets {} against the {} gate",
            format_rupees(economics.expected_net),
            format_rupees(gate)
        );
        return Err(refused(&order, None, &detail));
    }
    let mut legs = proposal.legs;
    for leg in &mut legs {
        let Some(at) = Role::ORDER.iter().position(|role| *role == leg.role) else {
            return Err(refused(&order, None, "a leg has no role in the box"));
        };
        let tick = order.quoting.tick_size_units;
        let limit = walked[at].limit_price(tick).and_then(|walked| {
            priced_limit(
                walked,
                leg.side,
                order.execution.order_type,
                order.execution.aggressive_limit_ticks,
                tick,
            )
        });
        let Some(limit) = limit else {
            return Err(refused(&order, None, "its 20-level limit overflowed"));
        };
        leg.limit = limit;
        leg.reference_turnover = walked[at].turnover;
        leg.depth = five_of(books[at]);
    }
    let read = DeepRead {
        passed: true,
        net: Some(economics.expected_net),
        turnovers: Some(walked.map(|leg| leg.turnover)),
        ages_us: books.map(|book| book.age_us),
    };
    let proposal = EntryProposal {
        legs,
        debit: economics.debit,
        gross_edge: economics.gross_edge,
        entry_charges: economics.entry_charges,
        exit_charge_estimate: economics.exit_charge_estimate,
        expected_net: economics.expected_net,
        ..order.proposal
    };
    Ok((EntryOrder { proposal, ..order }, read))
}

pub(crate) fn sources_on_twenty(
    (feed_turnovers, feed_net): ([Money; BOX_LEGS], Money),
    read: &DeepRead,
    sent: &EntryOrder,
) -> EntrySources {
    let legs = &sent.proposal.legs;
    EntrySources {
        feed_net_units: feed_net.units(),
        deep_net_units: read.net.map(Money::units),
        deep_passed: Some(read.passed),
        quote_net_units: None,
        legs: std::array::from_fn(|at| {
            let by_role = Role::ORDER
                .iter()
                .position(|role| *role == legs[at].role)
                .unwrap_or(at);
            SourcedLeg {
                feed_turnover_units: feed_turnovers[at].units(),
                deep_turnover_units: Some(legs[at].reference_turnover.units()),
                deep_age_us: read.ages_us[by_role],
                quote_turnover_units: None,
            }
        }),
    }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/margin/twenty.rs"]
mod tests;
