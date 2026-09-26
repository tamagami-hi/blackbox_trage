use crate::dhan::orders::reply::{Stated, Status};
use crate::dhan::orders::updates::{OrderUpdate, Source};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct Priced {
    filled_units: u32,
    average_units: i64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct DerivedFill {
    pub(crate) fill_id: String,
    pub(crate) quantity_units: u32,
    pub(crate) price_units: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Observation {
    pub(crate) fill: Option<DerivedFill>,
    pub(crate) ended: Option<Status>,
    pub(crate) unpriced: bool,
    pub(crate) conflict: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Trail {
    priced: Priced,
    highest: [Option<u32>; Source::COUNT],
    ended: Option<(Status, u32)>,
    reported: bool,
    flagged: Option<String>,
}

impl Trail {
    pub(crate) fn observe(&mut self, update: &OrderUpdate) -> Observation {
        if self.flagged.is_some() && update.source != Source::Read {
            return Observation::default();
        }
        let Some(filled) = update.filled_units else {
            return Observation {
                unpriced: terminal(&update.stated).is_some() && !self.reported,
                ..Observation::default()
            };
        };
        if let Some(requested) = update.quantity_units
            && filled > requested
        {
            return self.flag(format!(
                "the {} reports {filled} filled of an order for {requested}",
                update.source.label()
            ));
        }
        let slot = update.source.slot();
        if let Some(highest) = self.highest[slot]
            && filled < highest
        {
            if update.source != Source::Read {
                return Observation::default();
            }
            return self.flag(format!(
                "the {} went from {highest} filled back to {filled}",
                update.source.label()
            ));
        }
        self.highest[slot] = Some(self.highest[slot].map_or(filled, |seen| seen.max(filled)));
        if self.flagged.is_some() {
            if filled < self.priced.filled_units {
                return Observation {
                    conflict: self.flagged.clone(),
                    ..Observation::default()
                };
            }
            self.flagged = None;
        }
        if filled < self.priced.filled_units {
            return Observation::default();
        }

        let mut seen = Observation::default();
        let average = update.average_price_units.filter(|average| *average > 0);
        if filled == self.priced.filled_units {
            if filled > 0
                && let Some(average) = average
                && average != self.priced.average_units
            {
                return self.flag(format!(
                    "the {} prices the same {filled} filled at {average} where {} was derived",
                    update.source.label(),
                    self.priced.average_units
                ));
            }
        } else if let Some(average) = average {
            let Some(fill) = derive(self.priced, filled, average, &update.order_id) else {
                return self.flag(format!(
                    "the averages up to {filled} filled give no positive price for the rise"
                ));
            };
            self.priced = Priced {
                filled_units: filled,
                average_units: average,
            };
            seen.fill = Some(fill);
        } else {
            seen.unpriced = true;
        }

        if let Some(status) = terminal(&update.stated) {
            if status == Status::Traded
                && update
                    .quantity_units
                    .is_some_and(|requested| requested != filled)
            {
                return self.flag(format!(
                    "the {} calls the order traded at {filled} filled",
                    update.source.label()
                ));
            }
            match self.ended {
                None => self.ended = Some((status, filled)),
                Some(ended) if ended == (status, filled) => {}
                Some((earlier, at)) => {
                    return self.flag(format!(
                        "the {} ends the order {} at {filled} filled where it had ended {} at {at}",
                        update.source.label(),
                        status.label(),
                        earlier.label()
                    ));
                }
            }
        }
        if let Some((status, at)) = self.ended
            && !self.reported
        {
            if at == self.priced.filled_units {
                self.reported = true;
                seen.ended = Some(status);
            } else {
                seen.unpriced = true;
            }
        }
        seen
    }

    fn flag(&mut self, detail: String) -> Observation {
        self.flagged = Some(detail.clone());
        Observation {
            conflict: Some(detail),
            ..Observation::default()
        }
    }
}

fn derive(before: Priced, filled: u32, average: i64, order_id: &str) -> Option<DerivedFill> {
    let quantity = filled.checked_sub(before.filled_units)?;
    let rise = i128::from(quantity);
    let turnover = i128::from(average)
        .checked_mul(i128::from(filled))?
        .checked_sub(
            i128::from(before.average_units).checked_mul(i128::from(before.filled_units))?,
        )?;
    if rise == 0 || turnover <= 0 {
        return None;
    }
    let price = turnover.checked_add(rise / 2)?.checked_div(rise)?;
    Some(DerivedFill {
        fill_id: format!("{order_id}:{filled}"),
        quantity_units: quantity,
        price_units: i64::try_from(price).ok().filter(|price| *price > 0)?,
    })
}

pub(crate) const fn terminal(stated: &Stated) -> Option<Status> {
    match stated {
        Stated::Known(
            status @ (Status::Traded | Status::Cancelled | Status::Rejected | Status::Expired),
        ) => Some(*status),
        _ => None,
    }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/execution/fills.rs"]
mod tests;
