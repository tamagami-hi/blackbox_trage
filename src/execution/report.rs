use anyhow::{Result, bail};

use super::book::Book;
use super::boxes::BoxRecord;
use super::journal::{Damage, Journal, frame, journal_path, replay};
use super::legs::LegRecord;
use super::paper::FILL_MODEL;
use super::synthetic::{DAY, format_units};
use super::walkthrough::{abort, establish, settle};
use crate::strategy::money::format_rupees;

const CUT_BYTES: usize = 12;

pub(crate) async fn run() -> Result<()> {
    println!("paper execution walkthrough, fill model {FILL_MODEL}");
    println!("  every record is written and fsynced before the leg it authorises is dispatched");
    println!("  the fill model applies no latency and no haircut, so it is optimistic");
    println!("  the journal for this run is a scratch file; no operator data is touched");
    println!(
        "  the production path would be {}",
        journal_path(&crate::market::ist_today().unwrap_or_else(|_| DAY.to_owned())).display()
    );

    let scratch = tempfile::tempdir()?;
    let path = scratch.path().join("execution-walkthrough.jsonl");
    let (mut journal, opened) = Journal::open(path.clone()).await?;
    if !opened.records.is_empty() {
        bail!("a scratch journal cannot start with records on it");
    }
    println!("  this run writes to {}", journal.path().display());

    let mut book = Book::default();
    let established = establish(&mut journal, &mut book).await?;
    let settled = settle(&mut journal, &mut book).await?;
    abort(&mut journal, &mut book).await?;

    print_book(&book);
    replay_the_file(&path, &book).await?;
    print_torn_tail(&path).await?;

    if !established || !settled {
        bail!("the walkthrough did not both establish and settle the box");
    }
    Ok(())
}

fn print_book(book: &Book) {
    println!("\nbook after the walkthrough");
    for held in book.iter() {
        println!(
            "  {} {} {} {}",
            held.intent(),
            held.entry.mode.label(),
            held.state.label(),
            held.entry.box_key
        );
        if let Some(resolved) = held.resolved_at_ms {
            println!(
                "    resolved {} ms after the intent was durable",
                resolved - held.opened_at_ms
            );
        }
        for leg in &held.legs {
            print_leg("entry", leg);
        }
        if let Some(attempt) = &held.exit {
            for leg in &attempt.legs {
                print_leg("exit ", leg);
            }
        }
    }

    let reservations = book.reservations();
    let ledger = book.realised();
    println!(
        "  margin held by {} box(es), total {}",
        reservations.len(),
        reservations
            .committed_total()
            .map_or_else(|| "overflowed".to_owned(), format_rupees)
    );
    println!(
        "  realised gains {} losses {}",
        format_rupees(ledger.realised_gains),
        format_rupees(ledger.realised_losses)
    );
    println!(
        "  open and monitorable: {}",
        joined(book.open().map(BoxRecord::intent))
    );
    println!(
        "  unresolved and not monitorable: {}",
        joined(book.unresolved().map(BoxRecord::intent))
    );
}

fn print_leg(phase: &str, leg: &LegRecord) {
    println!(
        "    {phase} {:<5} {:<4} limit {} filled {}/{} remaining {} turnover {} status {}",
        leg.intent.role.label(),
        leg.intent.side.label(),
        format_units(leg.intent.limit_units),
        leg.filled_units,
        leg.intent.quantity_units,
        leg.remaining_units(),
        format_rupees(leg.turnover),
        leg.status().label()
    );
}

fn joined<'names>(names: impl Iterator<Item = &'names str>) -> String {
    let collected: Vec<&str> = names.collect();
    if collected.is_empty() {
        "none".to_owned()
    } else {
        collected.join(", ")
    }
}

async fn replay_the_file(path: &std::path::Path, live: &Book) -> Result<()> {
    let bytes = tokio::fs::read(path).await?;
    let outcome = match replay(&bytes) {
        Ok(outcome) => outcome,
        Err(damage) => bail!("the journal will not replay: {}", damage.describe()),
    };
    let rebuilt = match Book::replay(&outcome.records) {
        Ok(rebuilt) => rebuilt,
        Err(refusal) => bail!(
            "the replayed journal is inconsistent: {}",
            refusal.describe()
        ),
    };
    println!(
        "\nreplayed {} records from {} bytes, torn tail: {}",
        outcome.records.len(),
        outcome.accepted_bytes,
        outcome
            .torn_tail
            .as_ref()
            .map_or_else(|| "none".to_owned(), Damage::describe)
    );
    if !same_shape(live, &rebuilt) {
        bail!("the replayed book does not match the one built as the records were written");
    }
    println!("  the replayed book matches the live one on state, fills and margin held");
    if let Some(first) = outcome.records.first() {
        println!("  first framed line: {}", frame(first)?.trim_end());
    }
    Ok(())
}

async fn print_torn_tail(path: &std::path::Path) -> Result<()> {
    let mut bytes = tokio::fs::read(path).await?;
    let whole = bytes.len();
    bytes.truncate(whole.saturating_sub(CUT_BYTES));
    let outcome = match replay(&bytes) {
        Ok(outcome) => outcome,
        Err(damage) => bail!(
            "a cut tail should not fail the whole file: {}",
            damage.describe()
        ),
    };
    println!(
        "\ncutting the last {CUT_BYTES} bytes leaves {} records and reports: {}",
        outcome.records.len(),
        outcome
            .torn_tail
            .as_ref()
            .map_or_else(|| "nothing, which is wrong".to_owned(), Damage::describe)
    );
    if outcome.torn_tail.is_none() {
        bail!("a cut journal tail was not detected");
    }
    Ok(())
}

fn same_shape(live: &Book, rebuilt: &Book) -> bool {
    let left: Vec<_> = live.iter().collect();
    let right: Vec<_> = rebuilt.iter().collect();
    left.len() == right.len()
        && left.iter().zip(&right).all(|(one, two)| {
            one.intent() == two.intent()
                && one.state == two.state
                && one.position == two.position
                && one.reserved == two.reserved
                && one.legs.iter().zip(&two.legs).all(same_leg)
        })
        && live.realised() == rebuilt.realised()
        && live.reservations().committed_total() == rebuilt.reservations().committed_total()
}

fn same_leg((one, two): (&LegRecord, &LegRecord)) -> bool {
    one.filled_units == two.filled_units
        && one.turnover == two.turnover
        && one.status() == two.status()
}
