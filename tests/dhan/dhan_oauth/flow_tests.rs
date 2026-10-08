use reqwest::Url;

use crate::dhan::fixtures::idle;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

use super::types::DhanCredentials;
use super::{callback::callback_token, server_callbacks, session, types::Config};

async fn mock_broker() -> (String, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        for (request_line, body) in [
            (
                "POST /app/generate-consent?client_id=100001 HTTP/1.1",
                r#"{"consentAppId":"test-consent","consentAppStatus":"GENERATED","status":"success"}"#,
            ),
            (
                "GET /app/consumeApp-consent?tokenId=callback%2Btoken HTTP/1.1",
                r#"{"dhanClientId":"100001","accessToken":"test-access-token","expiryTime":"2099-01-01T05:30:00"}"#,
            ),
        ] {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buffer = [0; 4096];
            let size = socket.read(&mut buffer).await.unwrap();
            let request = std::str::from_utf8(&buffer[..size]).unwrap();
            assert!(request.starts_with(request_line));
            assert!(request.contains("app_id: test-app\r\n"));
            assert!(request.contains("app_secret: test-secret\r\n"));
            let reply = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(reply.as_bytes()).await.unwrap();
        }
    });
    (base, task)
}

#[tokio::test]
async fn complete_browser_consent_persists_and_reuses_matching_session() {
    let config = Config::new("100001", "test-app", "test-secret").unwrap();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sessions/oauth.json");
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    assert!(session::load(&path, &config, now).unwrap().is_none());
    let (base, broker) = mock_broker().await;

    let login_url = server_callbacks::generate_consent(&config, &base, &idle())
        .await
        .unwrap();
    let parsed = Url::parse(&login_url).unwrap();
    assert_eq!(parsed.host_str(), Some("auth.dhan.co"));
    assert_eq!(parsed.path(), "/login/consentApp-login");
    assert_eq!(parsed.query(), Some("consentAppId=test-consent"));
    let token_id = callback_token(
        "tokenId=callback%2Btoken",
        &Url::parse("https://algogon.xyz/dhan/callback").unwrap(),
    )
    .unwrap();
    let authenticated = server_callbacks::exchange_token(&config, &token_id, &base, &idle())
        .await
        .unwrap();
    session::save(&path, &authenticated).unwrap();
    let credentials = DhanCredentials::from(authenticated);
    assert_eq!(credentials.client_id, "100001");
    assert_eq!(credentials.access_token, "test-access-token");
    broker.await.unwrap();

    let reused = session::load(&path, &config, now).unwrap().unwrap();
    assert_eq!(reused.access_token, "test-access-token");
    assert_eq!(reused.client_id, "100001");
    assert_eq!(reused.expires_at, 4_070_908_800);
    assert!(
        session::load(&path, &config, reused.expires_at)
            .unwrap()
            .is_none()
    );
    let wrong_account = Config::new("100002", "test-app", "test-secret").unwrap();
    assert!(session::load(&path, &wrong_account, now).unwrap().is_none());
    let wrong_app = Config::new("100001", "another-app", "test-secret").unwrap();
    assert!(session::load(&path, &wrong_app, now).unwrap().is_none());
    let credentials = DhanCredentials::from(reused);
    assert_eq!(credentials.client_id, "100001");
    assert_eq!(credentials.access_token, "test-access-token");
}

#[test]
fn no_path_drives_the_sidecar_while_the_broker_automated_login_switch_is_off() {
    use super::{Automation, automation_for};
    use crate::server::state::LoginDrive;

    let endpoint = || Some("http://127.0.0.1:9999".to_owned());
    for drive in [LoginDrive::Scheduled, LoginDrive::Automated] {
        let refused = automation_for(drive, false, endpoint());
        let Automation::Skipped(reason) = refused else {
            panic!("{drive:?} drove the sidecar with the switch off");
        };
        assert!(
            reason.contains("broker automated login switch is off"),
            "{drive:?} was skipped for the wrong reason: {reason}"
        );
        assert_eq!(
            automation_for(drive, true, endpoint()),
            Automation::Drive("http://127.0.0.1:9999".to_owned()),
            "{drive:?} must drive the sidecar once the switch is on"
        );
    }
}

#[test]
fn a_manual_login_and_a_missing_sidecar_are_told_apart() {
    use super::{Automation, automation_for};
    use crate::server::state::LoginDrive;

    for drive in [LoginDrive::Manual, LoginDrive::Cached] {
        for permitted in [false, true] {
            let outcome = automation_for(drive, permitted, Some("http://unused".to_owned()));
            let Automation::Skipped(reason) = outcome else {
                panic!("{drive:?} must never drive the sidecar");
            };
            assert!(reason.contains("manual login"), "{reason}");
        }
    }
    for drive in [LoginDrive::Scheduled, LoginDrive::Automated] {
        let outcome = automation_for(drive, true, None);
        let Automation::Skipped(reason) = outcome else {
            panic!("there is no sidecar to drive");
        };
        assert!(reason.contains("DHAN_BROWSER_URL"), "{reason}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_login_window_wait_cut_short_by_a_console_login_is_not_left_on_show() {
    let engine = crate::server::state::EngineState::new();
    {
        let waiting = super::waited(
            &engine,
            "18h 17m".to_owned(),
            super::Duration::from_secs(3_600),
        );
        tokio::pin!(waiting);
        assert!(
            tokio::time::timeout(super::Duration::from_millis(10), &mut waiting)
                .await
                .is_err()
        );
        assert_eq!(
            engine.snapshot().login.waiting_for_window.as_deref(),
            Some("18h 17m")
        );
    }
    assert_eq!(
        engine.snapshot().login.waiting_for_window,
        None,
        "a login from the console drops the cycle mid-wait; a wait left on show kept the engine \
         reporting itself not ready all day, which froze the console's engine flow"
    );
}

#[test]
fn a_login_dropped_midway_leaves_no_login_in_progress() {
    let engine = crate::server::state::EngineState::new();
    let started = super::LoginInFlight::started(&engine);
    assert!(engine.snapshot().login.pending);
    drop(started);
    assert!(
        !engine.snapshot().login.pending,
        "a kill switch, the day's reset or another console login drops the cycle mid-login; the \
         flag left set read as a login in progress until the next one finished"
    );
}

#[tokio::test]
async fn a_login_is_not_attempted_while_the_kill_switch_is_engaged() {
    let engine = crate::server::state::EngineState::new();
    engine.switch_in_memory(crate::control::Switch::Kill, true);
    let pacer = crate::dhan::pacing::Pacer::new(
        crate::dhan::pacing::Ceilings::documented().expect("the documented ceilings"),
    )
    .0;

    let Err(error) =
        super::login(&engine, crate::server::state::LoginDrive::Scheduled, &pacer).await
    else {
        panic!("a login went ahead with the kill switch engaged");
    };

    assert!(format!("{error:#}").contains("kill switch"), "{error:#}");
    assert!(
        !engine.snapshot().login.pending,
        "a refused login left a login in progress"
    );
}
