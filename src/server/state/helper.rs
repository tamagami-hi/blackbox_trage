use serde::Serialize;

use super::EngineState;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum HelperState {
    #[default]
    NotConfigured,
    Waiting,
    LoggingIn,
    Ready,
    Failed,
    Refused,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct HelperView {
    pub(crate) configured: bool,
    pub(crate) state: HelperState,
    pub(crate) detail: String,
    pub(crate) client_id: Option<String>,
    pub(crate) expires_at_ms: Option<i64>,
    pub(crate) attempts_today: u32,
}

impl EngineState {
    pub(crate) fn helper_changed(&self, view: HelperView) {
        self.update(move |snapshot, _| snapshot.helper = view);
    }

    pub(crate) fn request_helper_login(&self) {
        self.helper_signal.notify_one();
    }

    pub(crate) async fn wait_for_helper_login(&self) {
        self.helper_signal.notified().await;
    }
}
