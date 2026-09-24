use anyhow::Result;

use super::plan::{dispatch_order, entry_intent, exit_order_type};
use super::records::{BoxPhase, LegIntent, Mode, correlation};
use super::synthetic::{entry_book, format_units};
use super::walkthrough::order;
use crate::dhan_api::instruments::segments::ExchangeSegment;
use crate::dhan_api::orders::reply::read_placement;
use crate::dhan_api::orders::request::{Envelope, Kind, Leg, Refusal, place};
use crate::strategy::box_math::ExitReason;
use crate::strategy::depth::Side;

const CLIENT_ID: &str = "DHANCLIENTID";
const INTENT: &str = "0000-00-00-000001";
const TAG: &str = "0000-00-00-000001-e0";

const REPLIES: [(u16, &str); 10] = [
    (200, r#"{"orderId":"112111182198","orderStatus":"PENDING"}"#),
    (200, r#"{"orderId":112111182198,"orderStatus":"TRANSIT"}"#),
    (
        200,
        r#"{"order_id":"112111182198","order_status":"pending"}"#,
    ),
    (
        200,
        r#"{"orderId":"112111182198","orderStatus":"REJECTED","errorMessage":"a broker refusal"}"#,
    ),
    (
        200,
        r#"{"orderId":"112111182198","orderStatus":"SOMETHING_NEW"}"#,
    ),
    (200, r#"{"orderStatus":"PENDING"}"#),
    (200, r#"{"errorType":"","errorCode":"","errorMessage":""}"#),
    (
        400,
        r#"{"errorType":"Input_Exception","errorCode":"DH-SYNTHETIC","errorMessage":"a validation message"}"#,
    ),
    (
        500,
        r#"{"errorType":"Internal_Server_Error","errorCode":"DH-SYNTHETIC","errorMessage":"try again"}"#,
    ),
    (
        502,
        "<html><head><title>502 Bad Gateway</title></head></html>",
    ),
];

pub(crate) fn run() -> Result<()> {
    println!("the POST /orders bodies this build would send for one box");
    println!("  nothing is sent: this prints bytes, it does not reach a broker");
    println!("  the client id is a placeholder, so no operator identity appears here");
    println!("  quantity and price go as JSON numbers per the schema, while Dhan's own");
    println!("  samples send them as strings; only a live call settles which it wants");

    let quotes = entry_book();
    let placed = order(&quotes)?;
    let intent = entry_intent(INTENT.to_owned(), Mode::Paper, &placed);
    let envelope = Envelope {
        segment: ExchangeSegment::NseFno,
        product: intent.product,
        order_type: intent.order_type,
        validity: intent.validity,
    };

    println!(
        "\n{} {} width {} quantity {} in dispatch order, buys first: {}",
        intent.symbol,
        intent.direction.label(),
        format_units(intent.width_units),
        intent.quantity_units,
        intent.buy_first
    );
    for at in dispatch_order(&intent.legs, intent.buy_first) {
        let leg = &intent.legs[at];
        let tag = correlation(&intent.intent, BoxPhase::Entry, 0, at);
        println!(
            "\n  leg {at} {} {} security {} limit {}",
            leg.role.label(),
            leg.side.label(),
            leg.security_id,
            format_units(leg.limit_units)
        );
        let placement = place(CLIENT_ID, &envelope, Kind::Entry, &wire_leg(leg), &tag)
            .map_err(|refusal| anyhow::anyhow!(refusal.describe()))?;
        println!("    {}", serde_json::to_string(&placement)?);
    }

    print_refusals(&envelope);
    print_replies();
    Ok(())
}

fn wire_leg(leg: &LegIntent) -> Leg {
    Leg {
        side: leg.side,
        security_id: leg.security_id,
        limit_units: leg.limit_units,
        quantity_units: leg.quantity_units,
    }
}

fn print_refusals(envelope: &Envelope) {
    let sound = Leg {
        side: Side::Buy,
        security_id: 70_001,
        limit_units: 35_000_000,
        quantity_units: 100,
    };
    let market = Envelope {
        order_type: crate::control::profiles::OrderType::Market,
        ..*envelope
    };
    let attempts: [(&str, Envelope, Kind, Leg, &str); 8] = [
        (
            "a market order on an entry",
            market,
            Kind::Entry,
            sound,
            TAG,
        ),
        (
            "a market order on an exit taken on its merits",
            market,
            Kind::Exit,
            sound,
            TAG,
        ),
        (
            "an index segment",
            Envelope {
                segment: ExchangeSegment::IdxI,
                ..*envelope
            },
            Kind::Entry,
            sound,
            TAG,
        ),
        (
            "a correlation id of 32 characters",
            *envelope,
            Kind::Entry,
            sound,
            "0000000000-0000000000-0000000000",
        ),
        (
            "a correlation id holding a slash",
            *envelope,
            Kind::Entry,
            sound,
            "0000-00-00/000001-e0",
        ),
        (
            "a limit finer than one paise",
            *envelope,
            Kind::Entry,
            Leg {
                limit_units: sound.limit_units + 1,
                ..sound
            },
            TAG,
        ),
        (
            "a limit of a million rupees",
            *envelope,
            Kind::Entry,
            Leg {
                limit_units: 100_000_001_000,
                ..sound
            },
            TAG,
        ),
        (
            "an order for zero units",
            *envelope,
            Kind::Entry,
            Leg {
                quantity_units: 0,
                ..sound
            },
            TAG,
        ),
    ];

    println!("\nwhat the builder refuses before any byte leaves");
    for (what, envelope, kind, leg, tag) in attempts {
        let refused = place(CLIENT_ID, &envelope, kind, &leg, tag)
            .err()
            .map_or_else(|| "nothing, which is wrong".to_owned(), Refusal::describe);
        println!("  {what}: {refused}");
    }

    println!("\nwhat each exit reason actually sends, order type and kind from the reason");
    for reason in [
        ExitReason::EdgeConverged,
        ExitReason::ProfitCapture,
        ExitReason::ExpirySafety,
        ExitReason::Drain,
    ] {
        let exiting = Envelope {
            order_type: exit_order_type(reason, crate::control::profiles::OrderType::Limit, false),
            ..*envelope
        };
        let sent = place(CLIENT_ID, &exiting, Kind::for_exit(reason), &sound, TAG)
            .map(|placement| serde_json::to_string(&placement).unwrap_or_default())
            .unwrap_or_else(|refusal| refusal.describe());
        println!("  {}: {sent}", reason.label());
    }
}

fn print_replies() {
    println!("\nhow a placement reply reads, over handwritten bodies, not captured ones");
    println!("  the documented reply is an orderId with one of TRANSIT, PENDING, REJECTED,");
    println!("  CANCELLED, TRADED or EXPIRED; anything else must not become a fill");
    for (status, body) in REPLIES {
        println!("\n  HTTP {status} {body}");
        println!("    {}", read_placement(status, body).describe());
    }
}
