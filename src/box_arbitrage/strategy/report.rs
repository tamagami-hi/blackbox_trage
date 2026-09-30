use anyhow::{Result, bail};

use super::box_math::{
    BOX_LEGS, BoxRequest, ClosingLeg, Direction, EntryBudgets, EntryEconomics, ExitEconomics,
    ExitPolicy, ExitReason, FloorBasis, Forced, LegQuote, OpenBox, evaluate_entry, evaluate_exit,
    expected_net, plan_exit, realised_net,
};
use super::oracle::evaluate_entry_slowly;
use crate::common::depth::Side;
use crate::common::fees::{DHAN_NSE_OPTIONS, LegCharges, RateCard};
use crate::common::money::{Money, Price, Quantity, Rate, format_rate, format_rupees};
use crate::dhan::feed_packets::{Depth, DepthLevel, DepthSide};
use crate::market_data::ContractTerms;

const EXAMPLE_LOT_SIZE: u32 = 100;
const EXAMPLE_TICK_UNITS: i64 = 5_000;
const EXAMPLE_FREEZE_QUANTITY: u32 = 90_000;
const EXAMPLE_LEVEL_QUANTITIES: [u32; 2] = [60, 40];

pub(crate) fn print() -> Result<()> {
    let card = DHAN_NSE_OPTIONS;
    print_rate_card(&card);
    print_worked_leg(&card)?;
    print_plan_entry_fixture();
    print_plan_exit_fixture()?;

    let legs = example_legs();
    for direction in [Direction::Long, Direction::Short] {
        let economics = print_walked_entry(&card, &legs, direction)?;
        if economics.authorises_entry(reference_budgets().entry_gate) {
            print_walked_exit(&card, &legs, &economics)?;
        } else {
            println!("  the gate refused this direction, so there is no position to monitor");
        }
    }
    Ok(())
}

fn print_rate_card(card: &RateCard) {
    println!("rate card {}", card.version);
    println!(
        "  unverified against a Dhan contract note; do not price an order from these rates yet"
    );
    println!(
        "  brokerage per order  {}",
        format_rupees(card.brokerage_per_order)
    );
    println!(
        "  sell STT             {}",
        format_rate(card.sell_securities_transaction_tax)
    );
    println!(
        "  exchange             {}",
        format_rate(card.exchange_transaction)
    );
    println!(
        "  protection fund      {}",
        format_rate(card.investor_protection_fund)
    );
    println!(
        "  securities board     {}",
        format_rate(card.securities_board)
    );
    println!(
        "  buy stamp duty       {}",
        format_rate(card.buy_stamp_duty)
    );
    println!(
        "  GST on brokerage, exchange and board  {}",
        format_rate(card.goods_and_services_tax)
    );
}

fn print_worked_leg(card: &RateCard) -> Result<()> {
    let turnover = Money::from_rupees(10_000);
    println!(
        "\nworked leg, 100 units at 100.00, turnover {}",
        format_rupees(turnover)
    );
    for side in [Side::Buy, Side::Sell] {
        let Some(charges) = LegCharges::of(card, side, turnover) else {
            bail!("the worked leg could not be priced");
        };
        println!(
            "  {:<4} brokerage {} STT {} exchange {} board {} stamp {} GST {} total {}",
            side.label(),
            format_rupees(charges.brokerage),
            format_rupees(charges.securities_transaction_tax),
            format_rupees(charges.exchange_transaction),
            format_rupees(charges.securities_board),
            format_rupees(charges.stamp_duty),
            format_rupees(charges.goods_and_services_tax),
            format_rupees(charges.total)
        );
    }
    Ok(())
}

fn reference_budgets() -> EntryBudgets {
    EntryBudgets {
        entry_slippage: Money::from_rupees(250),
        exit_slippage: Money::from_rupees(250),
        safety_buffer: Money::from_rupees(150),
        entry_gate: Money::from_rupees(1_200),
    }
}

fn print_plan_entry_fixture() {
    let budgets = reference_budgets();
    let gross_edge = Money::from_paise(236_250);
    let entry_charges = Money::from_rupees(176);
    let exit_charge_estimate = Money::from_rupees(248);

    println!("\nplan fixture, charges stated by the plan rather than derived from the rate card");
    match expected_net(gross_edge, entry_charges, exit_charge_estimate, &budgets) {
        Some(net) => println!(
            "  gross {} charges {}+{} allowances {}+{} buffer {} => net {} against gate {}: {}",
            format_rupees(gross_edge),
            format_rupees(entry_charges),
            format_rupees(exit_charge_estimate),
            format_rupees(budgets.entry_slippage),
            format_rupees(budgets.exit_slippage),
            format_rupees(budgets.safety_buffer),
            format_rupees(net),
            format_rupees(budgets.entry_gate),
            verdict(net >= budgets.entry_gate)
        ),
        None => println!("  the fixture overflowed"),
    }
}

fn print_walked_entry(
    card: &RateCard,
    legs: &[LegQuote; BOX_LEGS],
    direction: Direction,
) -> Result<EntryEconomics> {
    let budgets = reference_budgets();
    let request = BoxRequest {
        legs,
        lower_strike_units: price_units(24_000),
        upper_strike_units: price_units(24_500),
        direction,
        lot_multiplier: 1,
    };

    let economics = match evaluate_entry(&request, card, &budgets) {
        Ok(economics) => economics,
        Err(reason) => bail!("the walked entry is unavailable: {}", reason.label()),
    };
    print_entry(&economics, &budgets);

    let reference = match evaluate_entry_slowly(&request, card, &budgets) {
        Ok(reference) => reference,
        Err(reason) => bail!("the slow oracle is unavailable: {}", reason.label()),
    };
    if reference.debit != economics.debit
        || reference.gross_edge != economics.gross_edge
        || reference.entry_charges != economics.entry_charges
        || reference.exit_charge_estimate != economics.exit_charge_estimate
        || reference.expected_net != economics.expected_net
    {
        bail!("the five-level walk and the unit-by-unit oracle disagree");
    }
    println!("  the unit-by-unit oracle agrees on every total");
    Ok(economics)
}

fn print_entry(economics: &EntryEconomics, budgets: &EntryBudgets) {
    println!(
        "\nwalked {} box, width {} on {} units, rate card {}",
        economics.direction.label(),
        format_units(economics.width_units),
        economics.quantity.units(),
        economics.rate_card_version
    );
    for leg in &economics.legs {
        println!(
            "  {:<5} {:<4} levels {} turnover {} limit {} charges {} exit estimate {}",
            leg.role.label(),
            leg.side.label(),
            leg.summary.levels_used(),
            format_rupees(leg.summary.turnover),
            format_units(leg.limit_price.units()),
            format_rupees(leg.entry_charges.total),
            format_rupees(leg.exit_charge_estimate.total)
        );
    }
    println!(
        "  debit {} gross {} charges {}+{} net {} against gate {}: {}",
        format_rupees(economics.debit),
        format_rupees(economics.gross_edge),
        format_rupees(economics.entry_charges),
        format_rupees(economics.exit_charge_estimate),
        format_rupees(economics.expected_net),
        format_rupees(budgets.entry_gate),
        verdict(economics.authorises_entry(budgets.entry_gate))
    );
}

fn print_plan_exit_fixture() -> Result<()> {
    let Some(quantity) = Quantity::from_units(1) else {
        bail!("the exit fixture quantity is unusable");
    };
    let policy = reference_exit_policy();
    let position = OpenBox {
        direction: Direction::Long,
        width_units: price_units(2_000),
        quantity,
        filled_debit: Money::ZERO,
        gross_edge_at_entry: Money::from_rupees(2_000),
        expected_net_at_entry: Money::from_rupees(1_200),
        entry_charges_incurred: Money::from_rupees(300),
    };

    println!(
        "\nplan exit fixture, entry gross 2000.00, entry net 1200.00, entry charges 300.00, no \
         closing charges"
    );
    for remaining in [800_i64, 500, 200] {
        let Some(closing) = closing_legs(2_000 - remaining) else {
            bail!("the exit fixture could not be priced");
        };
        let economics = match evaluate_exit(&position, &closing, &policy, Forced::No) {
            Ok(economics) => economics,
            Err(reason) => bail!("the exit fixture is unavailable: {}", reason.label()),
        };
        print_exit("  ", &economics);
    }
    Ok(())
}

fn print_walked_exit(
    card: &RateCard,
    legs: &[LegQuote; BOX_LEGS],
    economics: &EntryEconomics,
) -> Result<()> {
    let budgets = reference_budgets();
    let Some(position) = OpenBox::established(economics, &budgets) else {
        bail!("the established box could not be priced");
    };
    let closing = match plan_exit(&position, legs, card) {
        Ok(closing) => closing,
        Err(reason) => bail!("the closing walk is unavailable: {}", reason.label()),
    };

    println!(
        "  established at debit {} entry net {} (no entry allowance after the fill)",
        format_rupees(position.filled_debit),
        format_rupees(position.expected_net_at_entry)
    );

    let settled = match evaluate_exit(&position, &closing, &reference_exit_policy(), Forced::No) {
        Ok(settled) => settled,
        Err(reason) => bail!("the walked exit is unavailable: {}", reason.label()),
    };
    let incurred = match position
        .entry_charges_incurred
        .add(settled.exit_charge_estimate)
    {
        Some(incurred) => incurred,
        None => bail!("the incurred charges overflowed"),
    };
    let Some(realised) = realised_net(position.filled_debit, settled.closing_credit, incurred)
    else {
        bail!("the realised result overflowed");
    };
    println!(
        "  realised if it closed here {} on charges {}, with no buffer and no allowance deducted",
        format_rupees(realised),
        format_rupees(incurred)
    );

    for basis in [FloorBasis::RealisableNet, FloorBasis::Net] {
        let policy = ExitPolicy {
            floor_basis: basis,
            ..reference_exit_policy()
        };
        let exit = match evaluate_exit(&position, &closing, &policy, Forced::No) {
            Ok(exit) => exit,
            Err(reason) => bail!("the walked exit is unavailable: {}", reason.label()),
        };
        print_exit(
            match basis {
                FloorBasis::RealisableNet => "  realisable floor ",
                FloorBasis::Net => "  net floor        ",
            },
            &exit,
        );
    }
    Ok(())
}

fn print_exit(prefix: &str, economics: &ExitEconomics) {
    println!(
        "{prefix}X {} gross {} net {} realisable {} floor {} R {} C {} threshold {} target {} exit \
         charges {} => {}",
        format_rupees(economics.closing_credit),
        format_rupees(economics.gross_pnl),
        format_rupees(economics.net_pnl),
        format_rupees(economics.realisable_net),
        format_rupees(economics.floor_net),
        format_rupees(economics.remaining_edge),
        format_rupees(economics.captured_edge),
        format_rupees(economics.convergence_threshold),
        format_rupees(economics.profit_target),
        format_rupees(economics.exit_charge_estimate),
        economics.reason.map_or("HOLD", ExitReason::label)
    );
}

pub(crate) fn reference_exit_policy() -> ExitPolicy {
    ExitPolicy {
        convergence_floor: Money::from_rupees(200),
        convergence_fraction: Rate::new(20, 100),
        profit_capture_fraction: Rate::new(75, 100),
        minimum_capture_fraction: Rate::new(75, 100),
        minimum_exit_net: Money::from_rupees(600),
        exit_slippage: Money::from_rupees(250),
        floor_basis: FloorBasis::RealisableNet,
        depth_cover: None,
        twenty_level_walk: false,
    }
}

pub(crate) fn closing_legs(closing_credit_rupees: i64) -> Option<[ClosingLeg; BOX_LEGS]> {
    let sold = Money::from_rupees(closing_credit_rupees + 500);
    let nominal = Price::from_units(price_units(100))?;
    Some([
        ClosingLeg {
            side: Side::Sell,
            turnover: sold,
            limit_price: nominal,
            charges: Money::ZERO,
        },
        ClosingLeg {
            side: Side::Buy,
            turnover: Money::from_rupees(300),
            limit_price: nominal,
            charges: Money::ZERO,
        },
        ClosingLeg {
            side: Side::Sell,
            turnover: Money::ZERO,
            limit_price: nominal,
            charges: Money::ZERO,
        },
        ClosingLeg {
            side: Side::Buy,
            turnover: Money::from_rupees(200),
            limit_price: nominal,
            charges: Money::ZERO,
        },
    ])
}

fn verdict(passes: bool) -> &'static str {
    if passes { "passes" } else { "fails" }
}

const fn price_units(rupees: i64) -> i64 {
    rupees * 100_000
}

fn format_units(units: i64) -> String {
    crate::common::money::format_units(i128::from(units))
}

pub(crate) fn example_legs() -> [LegQuote; BOX_LEGS] {
    let terms = ContractTerms {
        lot_size: EXAMPLE_LOT_SIZE,
        tick_size_units: EXAMPLE_TICK_UNITS,
        freeze_quantity: EXAMPLE_FREEZE_QUANTITY,
    };
    [
        leg(terms, [349, 348], [350, 351]),
        leg(terms, [100, 99], [101, 102]),
        leg(terms, [329, 328], [330, 331]),
        leg(terms, [104, 103], [105, 106]),
    ]
}

fn leg(terms: ContractTerms, bids: [i64; 2], asks: [i64; 2]) -> LegQuote {
    let mut depth = Depth::default();
    for (level, entry) in depth.iter_mut().take(2).enumerate() {
        *entry = DepthLevel {
            bid: DepthSide {
                price_units: Some(price_units(bids[level])),
                quantity: EXAMPLE_LEVEL_QUANTITIES[level],
                orders: 1,
            },
            ask: DepthSide {
                price_units: Some(price_units(asks[level])),
                quantity: EXAMPLE_LEVEL_QUANTITIES[level],
                orders: 1,
            },
        };
    }
    LegQuote { depth, terms }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/strategy/report.rs"]
mod tests;
