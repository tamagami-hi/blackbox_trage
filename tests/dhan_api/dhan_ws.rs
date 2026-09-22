use super::*;

use std::pin::Pin;
use std::task::{Context as TaskContext, Poll};

use futures_util::Sink;

use crate::dhan_api::instruments::segments::ExchangeSegment;

struct Recorder {
    sent: Vec<String>,
    fail_after: usize,
}

impl Recorder {
    const fn new(fail_after: usize) -> Self {
        Self {
            sent: Vec::new(),
            fail_after,
        }
    }
}

#[derive(Debug)]
struct Refused;

impl std::fmt::Display for Refused {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("the socket refused the write")
    }
}

impl std::error::Error for Refused {}

impl Sink<Message> for Recorder {
    type Error = Refused;

    fn poll_ready(self: Pin<&mut Self>, _: &mut TaskContext<'_>) -> Poll<Result<(), Refused>> {
        Poll::Ready(Ok(()))
    }

    fn start_send(mut self: Pin<&mut Self>, item: Message) -> Result<(), Refused> {
        if self.sent.len() >= self.fail_after {
            return Err(Refused);
        }
        if let Message::Text(text) = item {
            self.sent.push(text.to_string());
        }
        Ok(())
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut TaskContext<'_>) -> Poll<Result<(), Refused>> {
        Poll::Ready(Ok(()))
    }

    fn poll_close(self: Pin<&mut Self>, _: &mut TaskContext<'_>) -> Poll<Result<(), Refused>> {
        Poll::Ready(Ok(()))
    }
}

fn instruments(segment: ExchangeSegment, count: usize, base: i32) -> Vec<Subscription> {
    (0..count)
        .map(|offset| Subscription {
            segment,
            security_id: (base + offset as i32).to_string(),
        })
        .collect()
}

fn parse(message: &str) -> serde_json::Value {
    serde_json::from_str(message).expect("a subscription request must be valid JSON")
}

#[tokio::test]
async fn the_universe_goes_out_as_ticker_then_full_in_hundreds() {
    let spots = instruments(ExchangeSegment::IdxI, 215, 1);
    let options = instruments(ExchangeSegment::NseFno, 4_730, 100_000);
    let mut socket = Recorder::new(usize::MAX);

    let sent = subscribe(&mut socket, &spots, &options)
        .await
        .map_err(|(error, _)| error)
        .expect("a healthy socket accepts every batch");

    assert_eq!(
        sent.messages, 51,
        "215 spots in 3 messages and 4,730 legs in 48 is the 51 on record"
    );
    assert_eq!(sent.instruments, 4_945);
    assert_eq!(socket.sent.len(), 51);

    let codes: Vec<u64> = socket
        .sent
        .iter()
        .map(|message| parse(message)["RequestCode"].as_u64().unwrap_or(0))
        .collect();
    assert_eq!(
        codes[..3],
        [u64::from(REQUEST_TICKER); 3],
        "spots subscribe in Ticker because ATM needs only a last price"
    );
    assert!(
        codes[3..]
            .iter()
            .all(|code| *code == u64::from(REQUEST_FULL)),
        "option legs must be Full or the touch bid and ask never arrive"
    );

    let sizes: Vec<usize> = socket
        .sent
        .iter()
        .map(|message| {
            parse(message)["InstrumentList"]
                .as_array()
                .map_or(0, Vec::len)
        })
        .collect();
    assert_eq!(sizes[..3], [100, 100, 15]);
    assert_eq!(sizes.iter().sum::<usize>(), 4_945);
    assert!(
        sizes.iter().all(|size| *size <= MAX_PER_MESSAGE),
        "Dhan refuses a message carrying more than 100 instruments"
    );
}

#[tokio::test]
async fn a_request_names_the_segment_and_security_id_dhan_documents() {
    let spots = vec![Subscription {
        segment: ExchangeSegment::NseFno,
        security_id: "65461".to_owned(),
    }];
    let mut socket = Recorder::new(usize::MAX);

    subscribe(&mut socket, &spots, &[])
        .await
        .map_err(|(error, _)| error)
        .expect("one batch is sent");

    let request = parse(&socket.sent[0]);
    assert_eq!(request["RequestCode"], 15);
    assert_eq!(request["InstrumentCount"], 1);
    assert_eq!(request["InstrumentList"][0]["ExchangeSegment"], "NSE_FNO");
    assert_eq!(
        request["InstrumentList"][0]["SecurityId"], "65461",
        "the security id travels as a string, as the protocol example shows"
    );
}

#[tokio::test]
async fn a_failed_write_reports_how_far_the_subscription_actually_got() {
    let spots = instruments(ExchangeSegment::IdxI, 215, 1);
    let options = instruments(ExchangeSegment::NseFno, 4_730, 100_000);
    let mut socket = Recorder::new(4);

    let (error, sent) = subscribe(&mut socket, &spots, &options)
        .await
        .err()
        .expect("a socket that refuses the fifth write must fail the subscription");

    assert_eq!(
        sent.messages, 4,
        "progress must be the messages that were accepted, not the ones intended"
    );
    assert_eq!(sent.instruments, 315);
    assert!(
        format!("{error:#}").contains("request code 21"),
        "the failure must name the mode that stopped, got {error:#}"
    );
}

#[tokio::test]
async fn an_empty_universe_sends_nothing_rather_than_an_empty_request() {
    let mut socket = Recorder::new(usize::MAX);

    let sent = subscribe(&mut socket, &[], &[])
        .await
        .map_err(|(error, _)| error)
        .expect("nothing to send is not a failure");

    assert_eq!(sent.messages, 0);
    assert_eq!(sent.instruments, 0);
    assert!(socket.sent.is_empty());
}

#[test]
fn the_first_frame_has_no_gap_and_the_next_one_is_measured_in_microseconds() {
    assert_eq!(
        frame_gap(None, 4_000),
        None,
        "the first frame of a connection has nothing to measure against"
    );
    assert_eq!(
        frame_gap(Some(4_000), 4_420),
        Some(420),
        "frames arrive a few hundred microseconds apart, which a millisecond clock floors to zero"
    );
    assert_eq!(frame_gap(Some(4_000), 1_004_000), Some(1_000_000));
}

#[test]
fn a_clock_that_appears_to_run_backwards_yields_no_negative_gap() {
    assert_eq!(
        frame_gap(Some(9_000), 8_000),
        Some(0),
        "a gap must never wrap; zero is the honest answer"
    );
}
