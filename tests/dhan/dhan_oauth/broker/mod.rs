use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::Mutex as Blocking;

use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};

use super::*;

const CLIENT: &str = "1100000001";
const SEED: &str = "JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP";

static LATCH: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

type Scripted = (u16, Vec<(&'static str, String)>, String);

#[derive(Default)]
struct Fake {
    replies: Blocking<VecDeque<Scripted>>,
    seen: Blocking<Vec<(HeaderMap, String, String)>>,
}

impl Fake {
    fn seen(&self) -> usize {
        self.seen.lock().unwrap().len()
    }
}

async fn answer(
    State(fake): State<Arc<Fake>>,
    uri: Uri,
    headers: HeaderMap,
    body: String,
) -> Response {
    fake.seen
        .lock()
        .unwrap()
        .push((headers, uri.to_string(), body));
    let (status, headers, body) = fake.replies.lock().unwrap().pop_front().unwrap_or((
        500,
        Vec::new(),
        "unscripted".to_owned(),
    ));
    let mut response = (StatusCode::from_u16(status).unwrap(), body).into_response();
    for (name, value) in headers {
        response.headers_mut().insert(name, value.parse().unwrap());
    }
    response
}

async fn serve(replies: Vec<Scripted>) -> (Arc<Fake>, Service) {
    let fake = Arc::new(Fake {
        replies: Blocking::new(replies.into()),
        ..Fake::default()
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let router = Router::new().fallback(answer).with_state(Arc::clone(&fake));
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let service = Service {
        url: format!("http://{address}"),
        cf_client_id: "engine.access".to_owned(),
        cf_client_secret: "cf-secret".to_owned(),
    };
    (fake, service)
}

fn token(expires_in: i64) -> Scripted {
    (
        200,
        vec![("content-type", "application/json".to_owned())],
        format!(
            r#"{{"client_id":"{CLIENT}","access_token":"eyJ.fetched.token","obtained_at":"2026-10-23T08:31:00+05:30","expires_at":"2026-10-24T08:31:00+05:30","expires_in":{expires_in}}}"#
        ),
    )
}

fn refusal(status: u16, error: &str, retry_after: Option<&str>) -> Scripted {
    let mut headers = vec![("content-type", "application/json".to_owned())];
    if let Some(seconds) = retry_after {
        headers.push(("retry-after", seconds.to_owned()));
    }
    (status, headers, format!(r#"{{"error":"{error}"}}"#))
}

fn account() -> Seeded {
    Seeded::checked(Account::Trading, CLIENT, SEED).unwrap()
}

fn fetcher<'held>(
    service: &'held Service,
    account: &'held Seeded,
    store: PathBuf,
    patience: Duration,
) -> Fetcher<'held> {
    Fetcher {
        client: fetch::client(false).unwrap(),
        service,
        account,
        store,
        patience,
    }
}

const NO_REPORT: &(dyn Fn(String) + Sync) = &|_| ();
const ALIVE: &(dyn Fn() -> bool + Sync) = &|| false;

#[tokio::test]
async fn the_request_carries_the_two_access_headers_and_a_current_code_in_the_body_only() {
    let _latch = LATCH.lock().await;
    clear_stop();
    let (fake, service) = serve(vec![token(86_000)]).await;
    let account = account();
    let before = clock::now_seconds();

    let reply = fetch::fetch_once(&fetch::client(false).unwrap(), &service, &account, before).await;

    assert!(matches!(reply, Reply::Token(_)));
    let seen = fake.seen.lock().unwrap();
    let (headers, uri, body) = &seen[0];
    assert_eq!(
        uri,
        fetch::TOKEN_PATH,
        "no query: never a code or a secret in the URL"
    );
    assert_eq!(headers["cf-access-client-id"], "engine.access");
    assert_eq!(headers["cf-access-client-secret"], "cf-secret");
    assert!(
        headers["user-agent"]
            .to_str()
            .unwrap()
            .starts_with("blackbox-trage/")
    );
    let sent: serde_json::Value = serde_json::from_str(body).unwrap();
    assert_eq!(sent["client_id"], CLIENT);
    assert_eq!(
        sent["totp"],
        crate::otp::code_at(&account.seed, before.unsigned_abs()),
        "the code comes from the token API seed"
    );
    assert_eq!(
        sent.as_object().unwrap().len(),
        2,
        "only the two fields are sent"
    );
}

#[tokio::test]
async fn a_redirect_is_never_followed() {
    let _latch = LATCH.lock().await;
    let (fake, service) = serve(vec![(
        302,
        vec![(
            "location",
            "https://team.cloudflareaccess.com/login?x=1".to_owned(),
        )],
        String::new(),
    )])
    .await;

    let reply = fetch::fetch_once(
        &fetch::client(false).unwrap(),
        &service,
        &account(),
        clock::now_seconds(),
    )
    .await;

    assert!(matches!(reply, Reply::Stop(_)));
    assert_eq!(fake.seen(), 1);
}

#[tokio::test]
async fn a_reply_over_64_kib_is_not_read() {
    let _latch = LATCH.lock().await;
    let (_, service) = serve(vec![(200, Vec::new(), "x".repeat(70 * 1024))]).await;
    let reply = fetch::fetch_once(
        &fetch::client(false).unwrap(),
        &service,
        &account(),
        clock::now_seconds(),
    )
    .await;
    assert!(matches!(reply, Reply::Unavailable(detail) if detail.contains("64 KiB")));
}

#[tokio::test]
async fn a_fetched_token_is_cached_privately_and_read_back_for_its_client_only() {
    let _latch = LATCH.lock().await;
    clear_stop();
    let directory = tempfile::tempdir().unwrap();
    let store = directory.path().join("sessions").join("broker_dhan.json");
    let (_, service) = serve(vec![token(86_000)]).await;
    let account = account();

    let session = fetcher(&service, &account, store.clone(), NO_TOKEN_PATIENCE)
        .fetch(NO_REPORT, ALIVE)
        .await
        .unwrap();

    assert_eq!(session.access_token, "eyJ.fetched.token");
    let now = clock::now_seconds();
    assert!(load(&store, CLIENT, now).is_some());
    assert!(
        load(&store, "2200000002", now).is_none(),
        "another client's token is never used"
    );
    assert!(
        load(&store, CLIENT, now + 86_000 - REFRESH_MARGIN_SECONDS + 1).is_none(),
        "a token with under five minutes left is fetched again"
    );
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(
        std::fs::metadata(&store).unwrap().permissions().mode() & 0o777,
        0o600
    );
}

#[tokio::test]
async fn a_refusal_stops_the_fetch_until_a_login_is_requested() {
    let _latch = LATCH.lock().await;
    clear_stop();
    let directory = tempfile::tempdir().unwrap();
    let (fake, service) = serve(vec![refusal(401, "unauthorized", None), token(86_000)]).await;
    let account = account();
    let fetcher = fetcher(
        &service,
        &account,
        directory.path().join("t.json"),
        NO_TOKEN_PATIENCE,
    );

    assert!(fetcher.fetch(NO_REPORT, ALIVE).await.is_err());
    let again = fetcher.fetch(NO_REPORT, ALIVE).await.err().unwrap();
    assert!(format!("{again:#}").contains("until a login is requested"));
    assert_eq!(fake.seen(), 1, "a 401 must never be retried in a loop");

    clear_stop();
    assert!(fetcher.fetch(NO_REPORT, ALIVE).await.is_ok());
    assert_eq!(fake.seen(), 2);
    clear_stop();
}

#[tokio::test]
async fn a_used_code_is_replaced_by_the_next_steps_code() {
    let _latch = LATCH.lock().await;
    clear_stop();
    let directory = tempfile::tempdir().unwrap();
    let (fake, service) = serve(vec![
        refusal(409, "code_already_used", Some("1")),
        token(86_000),
    ])
    .await;
    let account = account();

    let fetched = fetcher(
        &service,
        &account,
        directory.path().join("t.json"),
        NO_TOKEN_PATIENCE,
    )
    .fetch(NO_REPORT, ALIVE)
    .await;

    assert!(fetched.is_ok());
    assert_eq!(fake.seen(), 2);
}

#[tokio::test]
async fn no_token_yet_past_the_patience_gives_up_for_the_engine_to_alert() {
    let _latch = LATCH.lock().await;
    clear_stop();
    let directory = tempfile::tempdir().unwrap();
    let (fake, service) = serve(vec![refusal(503, "no_token_yet", Some("60"))]).await;
    let account = account();
    let reports = Blocking::new(Vec::new());
    let report = |detail: String| reports.lock().unwrap().push(detail);

    let error = fetcher(
        &service,
        &account,
        directory.path().join("t.json"),
        Duration::from_secs(30),
    )
    .fetch(&report, ALIVE)
    .await
    .err()
    .unwrap();

    assert!(format!("{error:#}").contains("no token from the broker login service"));
    assert_eq!(fake.seen(), 1);
    assert_eq!(
        reports.lock().unwrap().len(),
        1,
        "the wait is reported on the console"
    );
    assert!(
        stopped().is_none(),
        "no token yet is not a refusal: the engine tries again"
    );
}

#[tokio::test]
async fn a_killed_engine_asks_for_nothing() {
    let _latch = LATCH.lock().await;
    clear_stop();
    let directory = tempfile::tempdir().unwrap();
    let (fake, service) = serve(vec![token(86_000)]).await;
    let account = account();
    let killed: &(dyn Fn() -> bool + Sync) = &|| true;

    let fetched = fetcher(
        &service,
        &account,
        directory.path().join("t.json"),
        NO_TOKEN_PATIENCE,
    )
    .fetch(NO_REPORT, killed)
    .await;

    assert!(fetched.is_err());
    assert_eq!(fake.seen(), 0);
}

#[test]
fn the_morning_wait_ends_by_the_instrument_download_and_later_waits_thirty_minutes() {
    let day = clock::ist_day_number(clock::now_seconds());
    let at = |hour: i64, minute: i64| {
        day * clock::SECONDS_PER_DAY - clock::IST_OFFSET_SECONDS + hour * 3600 + minute * 60
    };
    assert_eq!(patience_at(at(8, 30)), Duration::from_secs(15 * 60));
    assert_eq!(patience_at(at(8, 44)), Duration::from_secs(60));
    assert_eq!(patience_at(at(7, 0)), NO_TOKEN_PATIENCE);
    assert_eq!(patience_at(at(9, 0)), NO_TOKEN_PATIENCE);
}
