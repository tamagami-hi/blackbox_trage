pub(crate) const PRICE_UNITS_PER_RUPEE: i128 = 100_000;
pub(crate) const PRICE_UNITS_PER_PAISE: i128 = 1_000;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct Price(i64);

impl Price {
    pub(crate) fn from_units(units: i64) -> Option<Self> {
        (units > 0).then_some(Self(units))
    }

    pub(crate) const fn units(self) -> i64 {
        self.0
    }

    pub(crate) fn round_up_to_tick(self, tick_units: i64) -> Option<Self> {
        if tick_units <= 0 {
            return None;
        }
        let raised = self.0.checked_add(tick_units.checked_sub(1)?)?;
        raised
            .checked_div(tick_units)?
            .checked_mul(tick_units)
            .and_then(Self::from_units)
    }

    pub(crate) fn round_down_to_tick(self, tick_units: i64) -> Option<Self> {
        if tick_units <= 0 {
            return None;
        }
        self.0
            .checked_div(tick_units)?
            .checked_mul(tick_units)
            .and_then(Self::from_units)
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct Quantity(u32);

impl Quantity {
    pub(crate) fn from_units(units: u32) -> Option<Self> {
        (units > 0).then_some(Self(units))
    }

    pub(crate) fn from_lots(lot_size: u32, lot_multiplier: u32) -> Option<Self> {
        lot_size
            .checked_mul(lot_multiplier)
            .and_then(Self::from_units)
    }

    pub(crate) const fn units(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Rounding {
    Paise,
    Rupee,
}

impl Rounding {
    const fn granularity(self) -> i128 {
        match self {
            Self::Paise => PRICE_UNITS_PER_PAISE,
            Self::Rupee => PRICE_UNITS_PER_RUPEE,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Rate {
    numerator: i128,
    denominator: i128,
}

impl Rate {
    pub(crate) const fn new(numerator: i128, denominator: i128) -> Self {
        assert!(numerator >= 0, "a rate cannot be negative");
        assert!(denominator > 0, "a rate cannot divide by zero");
        Self {
            numerator,
            denominator,
        }
    }

    pub(crate) const fn numerator(self) -> i128 {
        self.numerator
    }

    pub(crate) const fn denominator(self) -> i128 {
        self.denominator
    }

    pub(crate) fn plus(self, other: Self) -> Option<Self> {
        let numerator = self
            .numerator
            .checked_mul(other.denominator)?
            .checked_add(other.numerator.checked_mul(self.denominator)?)?;
        Some(Self {
            numerator,
            denominator: self.denominator.checked_mul(other.denominator)?,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct Money(i128);

impl Money {
    pub(crate) const ZERO: Self = Self(0);

    pub(crate) const fn from_units(units: i128) -> Self {
        Self(units)
    }

    pub(crate) const fn from_rupees(rupees: i64) -> Self {
        Self(rupees as i128 * PRICE_UNITS_PER_RUPEE)
    }

    pub(crate) const fn from_paise(paise: i64) -> Self {
        Self(paise as i128 * PRICE_UNITS_PER_PAISE)
    }

    pub(crate) const fn units(self) -> i128 {
        self.0
    }

    pub(crate) fn of(price: Price, quantity: Quantity) -> Option<Self> {
        i128::from(price.units())
            .checked_mul(i128::from(quantity.units()))
            .map(Self)
    }

    pub(crate) fn add(self, other: Self) -> Option<Self> {
        self.0.checked_add(other.0).map(Self)
    }

    pub(crate) fn sub(self, other: Self) -> Option<Self> {
        self.0.checked_sub(other.0).map(Self)
    }

    pub(crate) fn negated(self) -> Option<Self> {
        self.0.checked_neg().map(Self)
    }

    pub(crate) fn magnitude(self) -> Option<Self> {
        self.0.checked_abs().map(Self)
    }

    pub(crate) const fn is_positive(self) -> bool {
        self.0 > 0
    }

    pub(crate) fn scaled(self, rate: Rate, rounding: Rounding) -> Option<Self> {
        let granularity = rounding.granularity();
        let numerator = self.0.checked_mul(rate.numerator())?;
        let divisor = rate.denominator().checked_mul(granularity)?;
        divide_half_away_from_zero(numerator, divisor)?
            .checked_mul(granularity)
            .map(Self)
    }

    pub(crate) fn larger_of(self, other: Self) -> Self {
        if self.0 >= other.0 { self } else { other }
    }
}

pub(crate) fn sum(amounts: impl IntoIterator<Item = Money>) -> Option<Money> {
    amounts
        .into_iter()
        .try_fold(Money::ZERO, |total, amount| total.add(amount))
}

fn divide_half_away_from_zero(numerator: i128, divisor: i128) -> Option<i128> {
    if divisor <= 0 {
        return None;
    }
    let doubled_divisor = divisor.checked_mul(2)?;
    let doubled = numerator.checked_mul(2)?;
    if numerator >= 0 {
        doubled.checked_add(divisor)?.checked_div(doubled_divisor)
    } else {
        doubled.checked_sub(divisor)?.checked_div(doubled_divisor)
    }
}

pub(crate) fn format_units(units: i128) -> String {
    format_rupees(Money::from_units(units))
}

pub(crate) fn format_rupees(amount: Money) -> String {
    let units = amount.units();
    let paise = (units.unsigned_abs() + 500) / 1_000;
    let sign = if units < 0 { "-" } else { "" };
    format!("{sign}{}.{:02}", paise / 100, paise % 100)
}

pub(crate) fn format_inr(amount: Money) -> String {
    let plain = format_rupees(amount);
    let (sign, digits) = plain
        .strip_prefix('-')
        .map_or(("", plain.as_str()), |digits| ("-", digits));
    let (whole, paise) = digits.split_once('.').unwrap_or((digits, "00"));
    format!("{sign}₹{}.{paise}", indian_grouping(whole))
}

fn indian_grouping(whole: &str) -> String {
    if whole.len() <= 3 {
        return whole.to_owned();
    }
    let (mut rest, last) = whole.split_at(whole.len() - 3);
    let mut groups = vec![last];
    while rest.len() > 2 {
        let (head, pair) = rest.split_at(rest.len() - 2);
        groups.push(pair);
        rest = head;
    }
    if !rest.is_empty() {
        groups.push(rest);
    }
    groups.reverse();
    groups.join(",")
}

const PERCENT_DECIMALS: i128 = 100_000;

pub(crate) fn format_rate(rate: Rate) -> String {
    let numerator = rate.numerator();
    let denominator = rate.denominator();
    let exact = numerator
        .checked_mul(100)
        .and_then(|scaled| scaled.checked_mul(PERCENT_DECIMALS))
        .map(|scaled| scaled / denominator);
    match exact {
        Some(percent) => format!(
            "{numerator}/{denominator} ({}.{:05}%)",
            percent / PERCENT_DECIMALS,
            percent % PERCENT_DECIMALS
        ),
        None => format!("{numerator}/{denominator}"),
    }
}

#[cfg(test)]
#[path = "../../tests/common/money.rs"]
mod tests;
