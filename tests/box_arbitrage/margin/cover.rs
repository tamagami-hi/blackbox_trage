use super::*;
use crate::box_arbitrage::execution::synthetic::closing_book;
use crate::box_arbitrage::strategy::box_math::{Direction, Role};
use crate::common::depth::Side;
use crate::common::fees::DHAN_NSE_OPTIONS;

fn closing() -> [ClosingLeg; BOX_LEGS] {
    Role::ORDER.map(|role| {
        let side = role.entry_side(Direction::Long).reversed();
        ClosingLeg {
            side,
            turnover: Money::ZERO,
            limit_price: Price::from_units(1).expect("a price"),
            charges: Money::ZERO,
        }
    })
}

#[test]
fn a_cover_the_book_cannot_hold_gives_no_limits() {
    let quantity = Quantity::from_units(100).expect("100");
    let two = NonZeroU32::new(2).expect("2");
    assert!(covered_limits(&closing_book(), &closing(), quantity, two).is_none());
    let one = NonZeroU32::new(1).expect("1");
    assert!(covered_limits(&closing_book(), &closing(), quantity, one).is_some());
    let huge = NonZeroU32::new(u32::MAX).expect("max");
    assert!(
        covered_limits(&closing_book(), &closing(), quantity, huge).is_none(),
        "a cover that overflows the quantity is never met"
    );
}

#[test]
fn the_floor_is_priced_as_if_every_unit_filled_at_its_covered_limit() {
    let quantity = Quantity::from_units(100).expect("100");
    let limit = Price::from_units(35_000_000).expect("350.00");
    let worst =
        at_limits(&closing(), [limit; BOX_LEGS], quantity, &DHAN_NSE_OPTIONS).expect("it prices");
    for leg in worst {
        assert_eq!(leg.limit_price, limit);
        assert_eq!(leg.turnover, Money::of(limit, quantity).expect("35,000"));
        assert!(leg.charges > Money::ZERO);
        assert!(matches!(leg.side, Side::Buy | Side::Sell));
    }
}
