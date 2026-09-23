use crate::dhan_api::instruments::Catalog;
use crate::dhan_api::static_ip::{self, Assertion};
use crate::market::clock;
use crate::pipeline::{Stage, Status};

use std::sync::atomic::Ordering;

use super::views::{
    CachedSession, CatalogView, EventKind, FeedView, LoginDrive, Phase, StaticIpView,
};
use super::{EngineState, truncate};

impl EngineState {
    pub(crate) fn request_login(&self, drive: LoginDrive) {
        self.login_request.store(drive.code(), Ordering::SeqCst);
        self.note(
            EventKind::Login,
            match drive {
                LoginDrive::Cached => {
                    "a start from the cached access token was requested".to_owned()
                }
                _ => format!("a fresh {} login was requested", drive.label()),
            },
        );
        self.login_signal.notify_one();
    }

    pub(crate) async fn wait_for_login_request(&self) {
        self.login_signal.notified().await;
    }

    pub(crate) fn take_login_request(&self) -> Option<LoginDrive> {
        LoginDrive::from_code(self.login_request.swap(0, Ordering::SeqCst))
    }

    pub(crate) fn set_catalog(&self, as_of: &str, catalog: &Catalog) {
        let view = CatalogView::from_catalog(catalog);
        let spots = catalog.spot.len();
        let ladders = catalog.report.band_chains;
        let as_of = as_of.to_owned();
        self.update(move |snapshot, now| {
            snapshot.record(
                EventKind::Catalog,
                format!("{spots} spots over {ladders} ladders for {as_of}"),
                now,
            );
            snapshot.as_of = Some(as_of);
            snapshot.catalog = Some(view);
        });
    }

    pub(crate) fn login_requested(&self) {
        self.update(|snapshot, now| {
            snapshot.login.pending = true;
            snapshot.login.totp_configured = crate::dhan_api::dhan_oauth::totp::is_configured();
            snapshot.login.browser_configured = crate::dhan_api::dhan_oauth::browser_configured();
            snapshot.login.consent_url = None;
            snapshot.login.requested_at_ms = Some(now);
            snapshot.login.attempts += 1;
            snapshot.login.last_error = None;
            snapshot.record(EventKind::Login, "login started", now);
        });
    }

    pub(crate) fn login_window_wait(&self, remaining: Option<String>) {
        self.update(move |snapshot, _| snapshot.login.waiting_for_window = remaining);
    }

    pub(crate) fn login_cached(&self, cached: Option<CachedSession>) {
        self.update(move |snapshot, _| snapshot.login.cached_session = cached);
    }

    pub(crate) fn login_consent(&self, url: &str) {
        let url = url.to_owned();
        self.update(move |snapshot, now| {
            snapshot.login.consent_url = Some(url);
            snapshot.record(EventKind::Login, "consent URL published", now);
        });
    }

    pub(crate) fn login_succeeded(&self) {
        self.update(|snapshot, now| {
            snapshot.login.pending = false;
            snapshot.login.consent_url = None;
            snapshot.login.completed_at_ms = Some(now);
            snapshot.login.last_error = None;
            snapshot.record(EventKind::Login, "login complete", now);
        });
    }

    pub(crate) fn login_failed(&self, detail: impl Into<String>) {
        let detail = truncate(&detail.into());
        self.update(move |snapshot, now| {
            snapshot.login.pending = false;
            snapshot.login.consent_url = None;
            snapshot.login.failures += 1;
            snapshot.login.last_error = Some(detail.clone());
            snapshot.record(EventKind::Problem, format!("login failed: {detail}"), now);
        });
    }

    pub(crate) fn stage_begin(&self, stage: Stage) {
        self.update(move |snapshot, now| {
            snapshot.pipeline.begin(stage, now);
            snapshot.record(EventKind::Phase, format!("{} started", stage.label()), now);
        });
    }

    pub(crate) fn stage_done(&self, stage: Stage, detail: impl Into<String>) {
        let detail = truncate(&detail.into());
        self.update(move |snapshot, now| {
            let already = snapshot.pipeline.status_of(stage) == Status::Done;
            snapshot.pipeline.finish(stage, detail.clone(), now);
            if !already {
                snapshot.record(EventKind::Phase, format!("{} complete", stage.label()), now);
            }
        });
    }

    pub(crate) fn stage_failed(&self, stage: Stage, detail: impl Into<String>) {
        let detail = truncate(&detail.into());
        self.update(move |snapshot, now| {
            snapshot.pipeline.fail(stage, detail.clone(), now);
            snapshot.record(
                EventKind::Problem,
                format!("{} failed: {detail}", stage.label()),
                now,
            );
        });
    }

    pub(crate) fn stage_progress(&self, stage: Stage, detail: impl Into<String>) {
        let detail = truncate(&detail.into());
        self.update(move |snapshot, _| snapshot.pipeline.progress(stage, detail.clone()));
    }

    pub(crate) fn stage_blocked(&self, stage: Stage, detail: impl Into<String>) {
        let detail = truncate(&detail.into());
        self.update(move |snapshot, _| snapshot.pipeline.block(stage, detail.clone()));
    }

    pub(crate) fn static_ip_asserted(&self, assertion: &Assertion) {
        let detail = assertion.describe();
        let whitelisted = assertion.permits_placement();
        let changeable_from = match assertion {
            Assertion::Whitelisted { open_from, .. } => open_from.clone(),
            Assertion::Mismatch { soonest_change, .. } => soonest_change.clone(),
            Assertion::Undeclared { .. } | Assertion::Unreadable { .. } => None,
        };
        let lock_note = changeable_from
            .as_deref()
            .map(|date| static_ip::locked_note(date, clock::now_seconds()));
        let declared = static_ip::declared();
        self.update(move |snapshot, _| {
            snapshot.static_ip = StaticIpView {
                asserted: true,
                whitelisted,
                detail: detail.clone(),
                declared: declared.clone(),
                changeable_from: changeable_from.clone(),
                lock_note: lock_note.clone(),
            };
        });
    }

    pub(crate) fn static_ip_permits_placement(&self) -> bool {
        self.sender.borrow().static_ip.whitelisted
    }

    pub(crate) fn stage_hold(&self, stage: Stage, detail: impl Into<String>) {
        let detail = truncate(&detail.into());
        self.update(move |snapshot, _| snapshot.pipeline.hold(stage, detail.clone()));
    }

    pub(crate) fn execution_blocked(&self, refusal: Option<&'static str>) {
        let detail = refusal.map_or_else(
            || Stage::TradingEngine.reserved_reason().unwrap_or_default(),
            |refusal| refusal,
        );
        if self
            .sender
            .borrow()
            .pipeline
            .detail_of(Stage::TradingEngine)
            == detail
        {
            return;
        }
        self.update(move |snapshot, _| {
            snapshot
                .pipeline
                .block(Stage::TradingEngine, detail.to_owned());
        });
    }

    pub(crate) fn session_reset(&self, day: &str) {
        let day = day.to_owned();
        self.update(move |snapshot, now| {
            snapshot.phase = Phase::Reset;
            snapshot.detail =
                format!("end of day {day}; feed released, universe cleared, resources freed");
            snapshot.as_of = None;
            snapshot.catalog = None;
            snapshot.feed = FeedView::default();
            snapshot.latency.clear();
            snapshot.limits.clear_universe();
            snapshot.pipeline.reset();
            snapshot.login.consent_url = None;
            snapshot.login.waiting_for_window = None;
            snapshot.record(
                EventKind::Phase,
                format!("end-of-day reset for {day}: resources freed"),
                now,
            );
        });
    }
}
