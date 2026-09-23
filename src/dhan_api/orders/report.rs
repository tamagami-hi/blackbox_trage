use anyhow::Result;

use super::reads::{OrderState, Reader, TradeRow, locate, read_book, read_trades};
use crate::dhan_api::pacing::Pacer;

const ABSENT_TAG: &str = "0000-00-00-000000-e0";
const SHOWN_ROWS: usize = 4;
const SHOWN_BODY_CHARS: usize = 1_200;

pub(crate) async fn print(reader: &Reader, pacer: &Pacer) -> Result<()> {
    println!("reading today's order and trade books; this places nothing");
    println!("  static IP whitelisting covers order placement only, so these reads need none");
    println!("  every line below is what the account actually returned, not what the page says");

    let book = show_orders(reader, pacer).await;
    show_lookups(reader, pacer, book.first()).await;
    show_trades(reader, pacer, book.first()).await;

    println!("\nabsence is only ever concluded from a whole book");
    println!(
        "  {ABSENT_TAG} against {} row(s): {}",
        book.len(),
        locate(&book, ABSENT_TAG).describe()
    );
    Ok(())
}

async fn show_orders(reader: &Reader, pacer: &Pacer) -> Vec<OrderState> {
    println!("\nGET /orders");
    let Ok((status, body)) = reader.fetch("/orders", pacer).await.inspect_err(|error| {
        println!("  the read failed, so nothing may be concluded: {error}");
    }) else {
        return Vec::new();
    };
    println!("  HTTP {status}, {} bytes", body.len());
    println!("  {}", clipped(&body));
    match read_book(status, &body) {
        Ok(book) if book.is_empty() => {
            println!("  no order carries an id today, which is the expected state before any");
            println!("  order is ever placed; the endpoint, the token and the shape still read");
            book
        }
        Ok(book) => {
            println!("  {} row(s) name an order", book.len());
            for state in book.iter().take(SHOWN_ROWS) {
                println!("    {}", state.describe());
            }
            book
        }
        Err(detail) => {
            println!("  unreadable, so unknown rather than empty: {detail}");
            Vec::new()
        }
    }
}

async fn show_lookups(reader: &Reader, pacer: &Pacer, first: Option<&OrderState>) {
    let Some(state) = first else {
        println!("\nGET /orders/{{id}} and /orders/external/{{tag}} need an order to ask about");
        return;
    };
    println!("\nGET /orders/{}", state.order_id);
    println!(
        "  {}",
        reader.by_order_id(&state.order_id, pacer).await.describe()
    );
    match &state.correlation {
        Some(tag) => {
            println!("\nGET /orders/external/{tag}");
            println!("  {}", reader.by_correlation(tag, pacer).await.describe());
        }
        None => println!("\nthe row carries no correlation id, so the external lookup is untested"),
    }
}

async fn show_trades(reader: &Reader, pacer: &Pacer, first: Option<&OrderState>) {
    println!("\nGET /trades");
    let rows = match reader.fetch("/trades", pacer).await {
        Ok((status, body)) => {
            println!("  HTTP {status}, {} bytes", body.len());
            println!("  {}", clipped(&body));
            read_trades(status, &body).unwrap_or_else(|detail| {
                println!("  unreadable, so unknown rather than empty: {detail}");
                Vec::new()
            })
        }
        Err(error) => {
            println!("  the read failed, so nothing may be concluded: {error}");
            Vec::new()
        }
    };
    for row in rows.iter().take(SHOWN_ROWS) {
        println!("    {}", row.describe());
    }
    report_identity(&rows);

    if let Some(state) = first {
        println!("\nGET /trades/{}", state.order_id);
        match reader.trades_of(&state.order_id, pacer).await {
            Ok(rows) if rows.is_empty() => println!("  no trade rows for that order"),
            Ok(rows) => {
                for row in rows.iter().take(SHOWN_ROWS) {
                    println!("    {}", row.describe());
                }
            }
            Err(detail) => println!("  unreadable, so unknown: {detail}"),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Identity {
    NoRows,
    Unsafe(String),
    Usable(String),
}

pub(crate) fn identity(rows: &[TradeRow]) -> Identity {
    if rows.is_empty() {
        return Identity::NoRows;
    }
    let distinguishable = rows.iter().filter(|row| row.identifies_itself()).count();
    let mut ids: Vec<&str> = rows
        .iter()
        .filter_map(|row| row.trade_id.as_deref())
        .collect();
    let carried = ids.len();
    ids.sort_unstable();
    ids.dedup();
    let counted = format!(
        "{} row(s), {carried} carry a trade id, {} distinct, {distinguishable} distinguishable \
         from their own order id",
        rows.len(),
        ids.len()
    );
    if carried < rows.len() || ids.len() < carried || distinguishable < carried {
        Identity::Unsafe(counted)
    } else {
        Identity::Usable(counted)
    }
}

fn report_identity(rows: &[TradeRow]) {
    println!("\ncan a fill be deduplicated on exchangeTradeId?");
    match identity(rows) {
        Identity::NoRows => {
            println!("  no trade rows today, so the question is still open");
            println!("  the vendor's own sample shows exchangeTradeId equal to exchangeOrderId,");
            println!("  so a fill id that collides with its order is the shape to watch for");
        }
        Identity::Unsafe(counted) => {
            println!("  {counted}");
            println!("  so it is NOT safe to dedupe fills on this field; record this and stop");
        }
        Identity::Usable(counted) => {
            println!("  {counted}");
            println!("  on this sample it is unique and distinct from the order id");
        }
    }
}

fn clipped(body: &str) -> String {
    let flat = body.split_whitespace().collect::<Vec<&str>>().join(" ");
    if flat.chars().count() <= SHOWN_BODY_CHARS {
        return flat;
    }
    format!(
        "{}...",
        flat.chars().take(SHOWN_BODY_CHARS).collect::<String>()
    )
}

#[cfg(test)]
#[path = "../../../tests/dhan_api/orders/report.rs"]
mod tests;
