use std::collections::{BTreeSet, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::mpsc;

use super::orders::Command;
use crate::common::money::Money;
use crate::dhan::orders::updates::OrderUpdate;

#[derive(Debug)]
pub(crate) struct Ticketed {
    pub(crate) ticket: u64,
    pub(crate) command: Command,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Sent {
    Queued(u64),
    Full,
    Closed,
}

#[derive(Clone, Debug)]
enum Flight {
    Entry { box_key: Arc<str>, margin: Money },
    Exit(Arc<str>),
    Unwind(Arc<str>),
    Untracked,
}

impl Flight {
    fn of(command: &Command) -> Self {
        match command {
            Command::Enter(order) => Self::Entry {
                box_key: Arc::from(order.proposal.identity.box_key.as_str()),
                margin: order.margin.amount,
            },
            Command::Exit(order) => Self::Exit(Arc::clone(&order.intent)),
            Command::Unwind(order) => Self::Unwind(Arc::clone(&order.intent)),
            Command::RequestUnwind(_)
            | Command::RequestExit(_)
            | Command::BrokerUpdate(_)
            | Command::Verify(_)
            | Command::Rewind(..)
            | Command::Retry(_)
            | Command::RetryPaused(_)
            | Command::MarginRefused(_)
            | Command::QuoteRefused(_) => Self::Untracked,
        }
    }
}

#[derive(Debug, Default)]
struct Ledger {
    issued: u64,
    pending: VecDeque<(u64, Flight)>,
    dropped: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct InFlight {
    pub(crate) entries: BTreeSet<Arc<str>>,
    pub(crate) exits: BTreeSet<Arc<str>>,
    pub(crate) unwinds: BTreeSet<Arc<str>>,
    pub(crate) margin: Option<Money>,
    pub(crate) commands: usize,
    pub(crate) dropped: u64,
}

impl Default for InFlight {
    fn default() -> Self {
        Self {
            entries: BTreeSet::new(),
            exits: BTreeSet::new(),
            unwinds: BTreeSet::new(),
            margin: Some(Money::ZERO),
            commands: 0,
            dropped: 0,
        }
    }
}

impl InFlight {
    pub(crate) fn holds_entry(&self, box_key: &str) -> bool {
        self.entries.contains(box_key)
    }

    pub(crate) fn holds_underlying(&self, symbol: &str) -> bool {
        self.entries.iter().any(|key| names_underlying(key, symbol))
    }

    pub(crate) fn holds_exit(&self, intent: &str) -> bool {
        self.exits.contains(intent)
    }

    pub(crate) fn holds_unwind(&self, intent: &str) -> bool {
        self.unwinds.contains(intent)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct CommandLine {
    sender: mpsc::Sender<Ticketed>,
    ledger: Arc<Mutex<Ledger>>,
}

impl CommandLine {
    pub(crate) fn new(capacity: usize) -> (Self, mpsc::Receiver<Ticketed>) {
        let (sender, queue) = mpsc::channel(capacity);
        (
            Self {
                sender,
                ledger: Arc::new(Mutex::new(Ledger::default())),
            },
            queue,
        )
    }

    pub(crate) fn send(&self, command: Command) -> Sent {
        let flight = Flight::of(&command);
        let mut ledger = self.ledger.lock().unwrap_or_else(PoisonError::into_inner);
        let ticket = ledger.issued + 1;
        match self.sender.try_send(Ticketed { ticket, command }) {
            Ok(()) => {
                ledger.issued = ticket;
                ledger.pending.push_back((ticket, flight));
                Sent::Queued(ticket)
            }
            Err(mpsc::error::TrySendError::Full(_)) => {
                ledger.dropped += 1;
                Sent::Full
            }
            Err(mpsc::error::TrySendError::Closed(_)) => Sent::Closed,
        }
    }

    pub(crate) fn in_flight(&self, processed: u64) -> InFlight {
        let mut ledger = self.ledger.lock().unwrap_or_else(PoisonError::into_inner);
        while ledger
            .pending
            .front()
            .is_some_and(|(ticket, _)| *ticket <= processed)
        {
            ledger.pending.pop_front();
        }
        let mut view = InFlight {
            commands: ledger.pending.len(),
            dropped: ledger.dropped,
            ..InFlight::default()
        };
        for (_, flight) in &ledger.pending {
            match flight {
                Flight::Entry { box_key, margin } => {
                    view.entries.insert(Arc::clone(box_key));
                    view.margin = view.margin.and_then(|total| total.add(*margin));
                }
                Flight::Exit(intent) => {
                    view.exits.insert(Arc::clone(intent));
                }
                Flight::Unwind(intent) => {
                    view.unwinds.insert(Arc::clone(intent));
                }
                Flight::Untracked => {}
            }
        }
        view
    }
}

#[derive(Clone, Debug)]
pub(crate) struct UpdateLine {
    sender: mpsc::UnboundedSender<Box<OrderUpdate>>,
}

impl UpdateLine {
    pub(crate) fn new() -> (Self, mpsc::UnboundedReceiver<Box<OrderUpdate>>) {
        let (sender, updates) = mpsc::unbounded_channel();
        (Self { sender }, updates)
    }

    pub(crate) fn send(&self, update: OrderUpdate) -> Result<(), String> {
        self.sender
            .send(Box::new(update))
            .map_err(|_| "the executioner has stopped taking broker updates".to_owned())
    }
}

#[cfg(test)]
pub(crate) fn detached() -> CommandLine {
    let (line, queue) = CommandLine::new(1);
    drop(queue);
    line
}

pub(crate) fn names_underlying(box_key: &str, symbol: &str) -> bool {
    box_key
        .split_once('|')
        .is_some_and(|(underlying, _)| underlying == symbol)
}

pub(crate) type Pair<'key> = (&'key str, &'key str, i64, i64);

pub(crate) fn pair_of(box_key: &str) -> Option<Pair<'_>> {
    let mut parts = box_key.split('|');
    let symbol = parts.next()?;
    let expiry = parts.next()?;
    let lower = parts.next()?.parse().ok()?;
    let upper = parts.next()?.parse().ok()?;
    Some((symbol, expiry, lower, upper))
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/execution/line.rs"]
mod tests;
