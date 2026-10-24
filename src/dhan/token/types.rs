use serde::{Deserialize, Serialize};

pub(super) const EXPIRY_MARGIN_SECONDS: i64 = 60;

#[derive(Clone)]
pub(crate) struct DhanCredentials {
    pub(crate) client_id: String,
    pub(crate) access_token: String,
}

pub(crate) fn is_valid_token(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_graphic())
}

#[derive(Serialize, Deserialize)]
pub(crate) struct DhanSession {
    pub(super) client_id: String,
    pub(super) access_token: String,
    pub(super) expires_at: i64,
    pub(super) obtained_at: i64,
}

impl From<DhanSession> for DhanCredentials {
    fn from(session: DhanSession) -> Self {
        Self {
            client_id: session.client_id,
            access_token: session.access_token,
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/dhan/token/types.rs"]
mod tests;
