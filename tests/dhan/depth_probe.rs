use super::*;

#[path = "../support/dhan_socket_mock.rs"]
mod mock;

use crate::dhan::order_stream::Endpoint;

fn probe(url: &str) -> Probe {
    Probe {
        feed_url: url.to_owned(),
        depth_url: url.to_owned(),
        order: Endpoint {
            url: url.to_owned(),
            login: r#"{"LoginReq":{"MsgCode":42}}"#.to_owned(),
        },
        security_id: "43492".to_owned(),
        hold: Duration::from_millis(120),
        empty_hold: Duration::from_millis(120),
    }
}

#[tokio::test]
async fn the_probe_stops_at_the_first_805_and_opens_nothing_after_it() {
    let dhan = mock::dhan_counting_to_five(true).await;

    let outcome = run(&probe(&dhan.url)).await;

    assert!(
        outcome.is_ok(),
        "the probe reports row 58 rather than failing: {outcome:?}"
    );
    assert_eq!(
        dhan.opened(),
        6,
        "it opens the main feed, the order socket, three depth sockets and then one more, which is \
         the sixth that answers row 58"
    );
    assert_eq!(
        dhan.opened_after_the_805(),
        0,
        "Dhan's annexure says further requests may result in the user being blocked, so the probe \
         opens nothing after its first 805"
    );
    assert_eq!(dhan.dropped().await, vec![0], "Dhan drops the first socket");
}

#[tokio::test]
async fn with_no_805_the_probe_goes_on_to_the_empty_socket_and_the_first_book() {
    let dhan = mock::dhan_counting_to_five(false).await;

    let outcome = run(&probe(&dhan.url)).await;

    assert!(outcome.is_ok(), "{outcome:?}");
    assert_eq!(
        dhan.opened(),
        6,
        "with no 805 the order update socket does not count, and the probe carries on"
    );
    assert!(dhan.dropped().await.is_empty());
}

#[tokio::test]
async fn a_socket_dhan_drops_before_the_budget_is_reached_stops_the_probe_with_the_reason() {
    let dhan = mock::dhan_counting_to_five(true).await;
    let mut early = probe(&dhan.url);
    early.hold = Duration::from_millis(30);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a port");
    let refusing = format!("ws://{}", listener.local_addr().expect("an address"));
    drop(tokio::spawn(async move {
        while let Ok((tcp, _)) = listener.accept().await {
            if let Ok(mut socket) = tokio_tungstenite::accept_async(tcp).await {
                drop(
                    futures_util::SinkExt::send(
                        &mut socket,
                        Message::Binary(mock::disconnect_packet(805).into()),
                    )
                    .await,
                );
            }
        }
    }));
    early.depth_url = refusing;

    let outcome = run(&early).await;

    let Err(detail) = outcome else {
        panic!("a refusal before the budget is reached must stop the probe: {outcome:?}");
    };
    assert!(
        detail.contains("805") && detail.contains("stops rather than asking again"),
        "{detail}"
    );
}
