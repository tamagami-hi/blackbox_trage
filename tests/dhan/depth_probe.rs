use super::*;

#[path = "../support/dhan_socket_mock.rs"]
mod mock;

use crate::dhan::order_stream::Endpoint;

fn probe(url: &str) -> Probe {
    Probe {
        feed_url: format!("{url}{}", mock::FEED_PATH),
        depth_url: format!("{url}{}", mock::DEPTH_PATH),
        order: Endpoint {
            url: format!("{url}/order"),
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

    let Ok(findings) = outcome else {
        panic!("the probe reports row 58 rather than failing: {outcome:?}");
    };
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
    let Row58::Counted(dropped) = &findings.row_58 else {
        panic!("an 805 at six answers row 58: {findings:?}");
    };
    assert!(dropped.first, "{dropped:?}");
    assert_eq!(dropped.ending, Ending::Disconnect(805));
    assert_eq!(findings.row_66, None, "the probe stopped before row 66");
}

#[tokio::test]
async fn with_no_805_the_probe_goes_on_to_the_empty_socket_and_the_first_book() {
    let dhan = mock::dhan_counting_to_five(false).await;

    let outcome = run(&probe(&dhan.url)).await;

    let Ok(findings) = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(
        dhan.opened(),
        6,
        "with no 805 the order update socket does not count, and the probe carries on"
    );
    assert!(dhan.dropped().await.is_empty());
    assert_eq!(findings.row_58, Row58::SixHeld);
    assert_eq!(findings.row_66, Some(Row66::KeptOpen));
    assert!(
        findings.summary().contains("two readings")
            && findings.summary().contains("budget of five is safe"),
        "six held cannot tell the order socket going uncounted from depth sockets outside the \
         five, and the budget is safe either way: {}",
        findings.summary()
    );
}

#[tokio::test]
async fn a_depth_socket_closed_while_empty_is_row_66_not_the_budget() {
    let dhan = mock::dhan(mock::Behaviour {
        sixth_drops_the_first: false,
        closes_a_socket_carrying_nothing_after: Some(Duration::from_millis(40)),
    })
    .await;

    let outcome = run(&probe(&dhan.url)).await;

    let Ok(findings) = outcome else {
        panic!(
            "a socket Dhan closes for carrying nothing must not end the probe as the budget: \
             {outcome:?}"
        );
    };
    assert_eq!(
        findings.row_58,
        Row58::SixHeld,
        "the main feed and the depth sockets carried the contract through the budget holds, so \
         none was closed there"
    );
    let Some(Row66::Closed(dropped)) = &findings.row_66 else {
        panic!("the socket held empty was closed, which answers row 66: {findings:?}");
    };
    assert_eq!(dropped.label, "20-level depth 3");
    assert_eq!(
        dropped.ending,
        Ending::CloseFrame(Some(1000)),
        "the drop is classified by what ended it"
    );
    assert!(!dropped.is_the_budget());
    assert!(
        findings
            .summary()
            .contains("close frame code 1000, not one of Dhan's"),
        "a close frame's code is the close frame's, never Dhan's: {}",
        findings.summary()
    );
    assert_eq!(dhan.closed_empty().await, vec![5]);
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
