use crate::common::money::Money;

pub(crate) fn nearness(net: Money, gate: Money, near_percent: u32) -> Option<i64> {
    if !gate.is_positive() || !net.is_positive() {
        return None;
    }
    let reaches =
        net.units().checked_mul(100)? >= gate.units().checked_mul(i128::from(near_percent))?;
    let basis_points = net.units().checked_mul(10_000)?.checked_div(gate.units())?;
    reaches.then(|| i64::try_from(basis_points).ok()).flatten()
}
