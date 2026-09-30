use super::*;

use crate::box_arbitrage::universe::fixtures;
use crate::market::clock;

fn at_nine_five() -> i64 {
    20_726 * clock::SECONDS_PER_DAY + 9 * 3600 + 5 * 60 - clock::IST_OFFSET_SECONDS
}

fn planned(chains: usize) -> Planned {
    let catalog = fixtures::catalog(chains);
    plan_band(&catalog, &fixtures::spots_at_the_middle_strike(&catalog))
}

#[test]
fn a_day_of_218_chains_fits_one_connection_at_five_strikes_a_side() {
    let Planned::Fits(market, report) = planned(218) else {
        panic!("218 chains of 22 legs are 4,796 instruments, inside the 5,000 of one connection");
    };

    assert_eq!(
        market.contracts(),
        4_796,
        "spots come by REST (FEED-16), so the feed carries the legs alone"
    );
    assert_eq!(market.per_side(), STRIKES_PER_SIDE);
    assert_eq!(report.legs, 4_796);
}

#[test]
fn a_day_that_overflows_at_five_narrows_to_four_and_alerts() {
    let Planned::Narrowed {
        market,
        report,
        wide,
    } = planned(228)
    else {
        panic!("228 chains are 5,016 at ATM ±5, 16 over, so the day is narrowed rather than lost");
    };

    assert_eq!(wide, 5_016);
    assert_eq!(market.contracts(), 4_104, "228 chains of 18 legs at ATM ±4");
    assert_eq!(market.per_side(), FALLBACK_STRIKES_PER_SIDE);

    let notice = built_notice(&Built {
        report: &report,
        per_side: market.per_side(),
        instruments: market.contracts(),
        spots_priced: 228,
        spots_asked: 228,
        wide: Some(wide),
    });
    assert_eq!(
        notice.render(at_nine_five()),
        "PROBLEM · universe · 09:05:00 IST\n\
         the trading universe is built at ATM ±4, because ATM ±5 does not fit one feed \
         connection today\n\
         decided band: ATM ±5, 5016 instruments, 16 over the 5000 per connection\n\
         band: ATM ±4\n\
         spots priced: 228 of 228\n\
         option legs: 4104\n\
         chains: 228 of 228\n\
         subscription: 4104 instruments in 42 messages\n\
         next: every chain trades today on the narrower band; tomorrow's universe is planned at \
         ATM ±5 again (band-4-for-the-day-when-5-overflows-operator-feed-17)"
    );
}

#[test]
fn a_day_that_overflows_even_at_four_builds_nothing_and_alerts() {
    let Planned::Over { wide, narrow } = planned(278) else {
        panic!("278 chains are 5,004 even at ATM ±4, so nothing may be subscribed");
    };

    assert_eq!((wide, narrow), (6_116, 5_004));
    assert_eq!(
        over_notice(wide, narrow).render(at_nine_five()),
        "PROBLEM · universe · 09:05:00 IST\n\
         the universe does not fit one feed connection even at ATM ±4, so nothing is subscribed \
         today\n\
         decided band: ATM ±5, 6116 instruments\n\
         fallback band: ATM ±4, 5004 instruments\n\
         per connection: 5000\n\
         error: at ATM ±4 the universe is still 5004 instruments, 4 over the 5000 one connection \
         holds (±5 was 6116), so nothing is subscribed today \
         (band-4-for-the-day-when-5-overflows-operator-feed-17)\n\
         next: the engine does not build the band again today; fitting a universe this large \
         needs fewer strikes per side or fewer underlyings, which is the operator's decision \
         (FEED-17)"
    );
}
