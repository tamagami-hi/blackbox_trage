use super::depth_ws::TOO_MANY_CONNECTIONS;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Ending {
    Disconnect(i16),
    CloseFrame(Option<u16>),
    StreamEnded,
}

impl Ending {
    pub(crate) fn describe(self) -> String {
        match self {
            Self::Disconnect(code) => format!("Dhan's disconnect code {code}"),
            Self::CloseFrame(Some(code)) => {
                format!("a websocket close frame (close frame code {code}, not one of Dhan's)")
            }
            Self::CloseFrame(None) => "a websocket close frame with no code".to_owned(),
            Self::StreamEnded => "the stream ending, with no close frame and no code".to_owned(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Dropped {
    pub(crate) label: String,
    pub(crate) first: bool,
    pub(crate) ending: Ending,
    pub(crate) after_ms: u128,
}

impl Dropped {
    pub(crate) fn is_the_budget(&self) -> bool {
        self.first || self.ending == Ending::Disconnect(TOO_MANY_CONNECTIONS)
    }

    pub(crate) fn describe(&self) -> String {
        format!(
            "the {} socket ended after {}ms by {}",
            self.label,
            self.after_ms,
            self.ending.describe()
        )
    }
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Row58 {
    Counted(Dropped),
    SixHeld,
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Row66 {
    Closed(Dropped),
    KeptOpen,
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct FirstBook {
    pub(crate) label: String,
    pub(crate) bid_ms: Option<u128>,
    pub(crate) ask_ms: Option<u128>,
}

#[derive(Debug)]
pub(crate) struct Findings {
    pub(crate) row_58: Row58,
    pub(crate) row_66: Option<Row66>,
    pub(crate) first_books: Vec<FirstBook>,
}

impl Findings {
    pub(crate) fn summary(&self) -> String {
        let row_58 = match &self.row_58 {
            Row58::Counted(dropped) if dropped.first => format!(
                "row 58: Dhan counts the order update socket; with six open, {}",
                dropped.describe()
            ),
            Row58::Counted(dropped) => format!(
                "row 58: with six open, {}. It was not the first socket, which Dhan says a sixth \
                 drops, so the 805 may be a limit on depth sockets alone",
                dropped.describe()
            ),
            Row58::SixHeld => "row 58: six held, which has two readings: Dhan does not count \
                               the order update socket, OR its depth sockets do not share the main \
                               feed's five"
                .to_owned(),
        };
        let row_66 = match &self.row_66 {
            Some(Row66::Closed(dropped)) => format!(
                "row 66: Dhan closes a depth socket carrying nothing; {}",
                dropped.describe()
            ),
            Some(Row66::KeptOpen) => "row 66: Dhan keeps an empty depth socket open".to_owned(),
            None => "row 66: not answered, because the probe stops at the first 805".to_owned(),
        };
        let books = self
            .first_books
            .iter()
            .map(|book| {
                format!(
                    "{}: first bid {}, first ask {}",
                    book.label,
                    after_subscribe(book.bid_ms),
                    after_subscribe(book.ask_ms)
                )
            })
            .collect::<Vec<String>>()
            .join("; ");
        format!(
            "Paste to the planning agent:\n  {row_58}\n  {row_66}\n  first books after each \
             subscribe: {books}\n  The engine's budget of five is safe whichever reading holds, \
             because it never opens a sixth; relaxing it is the operator's call."
        )
    }
}

fn after_subscribe(at: Option<u128>) -> String {
    at.map_or_else(|| "never arrived".to_owned(), |at| format!("{at}ms"))
}
