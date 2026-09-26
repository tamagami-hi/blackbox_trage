use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};

use crate::dhan_api::dhan_oauth::callback::Delivery;

pub(crate) const STYLE_PATH: &str = "/dhan/assets/callback.css";
pub(crate) const SCRIPT_PATH: &str = "/dhan/assets/callback.js";
const STYLE: &str = include_str!("assets/callback.css");
const SCRIPT: &str = include_str!("assets/callback.js");
const CONSOLE_VARIABLE: &str = "BLACKBOX_CONSOLE_URL";
const SECONDS_BEFORE_LEAVING: u8 = 5;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Tone {
    Done,
    Warn,
    Failed,
}

impl Tone {
    const fn attribute(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Warn => "warn",
            Self::Failed => "failed",
        }
    }
}

pub(crate) struct Outcome {
    pub(crate) status: StatusCode,
    pub(crate) tone: Tone,
    pub(crate) headline: &'static str,
    pub(crate) detail: &'static str,
}

pub(crate) const fn outcome(delivery: &Delivery) -> Outcome {
    match delivery {
        Delivery::Accepted => Outcome {
            status: StatusCode::OK,
            tone: Tone::Done,
            headline: "Login received",
            detail: "Dhan handed the login back. The engine is exchanging it for today's token \
                     now; the console shows when it is ready.",
        },
        Delivery::NoLoginPending => Outcome {
            status: StatusCode::CONFLICT,
            tone: Tone::Warn,
            headline: "No login was waiting",
            detail: "The engine was not expecting a Dhan login. Start one from the console and \
                     finish it in the tab that opens.",
        },
        Delivery::Invalid => Outcome {
            status: StatusCode::BAD_REQUEST,
            tone: Tone::Failed,
            headline: "That callback was not valid",
            detail: "Dhan's reply was incomplete, so nothing was used. Finish the login in the \
                     tab the console opened.",
        },
        Delivery::TooManyAttempts => Outcome {
            status: StatusCode::TOO_MANY_REQUESTS,
            tone: Tone::Failed,
            headline: "Too many callbacks",
            detail: "This login has already been answered too often, so the engine stopped \
                     listening. Start a fresh login from the console.",
        },
    }
}

pub(crate) fn console_from(configured: &str) -> Option<String> {
    let parsed = reqwest::Url::parse(configured.trim()).ok()?;
    matches!(parsed.scheme(), "https" | "http").then(|| parsed.to_string())
}

fn console_url() -> Option<String> {
    console_from(&std::env::var(CONSOLE_VARIABLE).ok()?)
}

fn escaped(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\'', "&#39;")
}

pub(crate) fn render(outcome: &Outcome, console: Option<&str>) -> String {
    let target = console.map(escaped).unwrap_or_default();
    let back = if target.is_empty() {
        String::new()
    } else {
        format!("<a class=\"return\" href=\"{target}\">Return to the console</a>")
    };
    format!(
        "<!doctype html>\
<html lang=\"en\">\
<head>\
<meta charset=\"utf-8\">\
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
<meta name=\"robots\" content=\"noindex, nofollow\">\
<title>{headline} · Dhan login</title>\
<link rel=\"stylesheet\" href=\"{STYLE_PATH}\">\
<script src=\"{SCRIPT_PATH}\" defer></script>\
</head>\
<body data-tone=\"{tone}\" data-console=\"{target}\" data-seconds=\"{SECONDS_BEFORE_LEAVING}\">\
<main class=\"card\">\
<p class=\"eyebrow\">blackbox_trage · dhan login</p>\
<div class=\"mark\" aria-hidden=\"true\"></div>\
<h1>{headline}</h1>\
<p class=\"detail\">{detail}</p>\
<div class=\"progress\" aria-hidden=\"true\"><span></span></div>\
<p class=\"next\" data-next aria-live=\"polite\"></p>\
{back}\
</main>\
</body>\
</html>",
        headline = outcome.headline,
        detail = outcome.detail,
        tone = outcome.tone.attribute(),
    )
}

pub(crate) fn page(delivery: &Delivery) -> Response {
    let outcome = outcome(delivery);
    let html = render(&outcome, console_url().as_deref());
    (
        outcome.status,
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
            (header::REFERRER_POLICY, "no-referrer"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        html,
    )
        .into_response()
}

fn asset(content_type: &'static str, body: &'static str) -> Response {
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, "no-cache"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        body,
    )
        .into_response()
}

pub(super) async fn style() -> Response {
    asset("text/css; charset=utf-8", STYLE)
}

pub(super) async fn script() -> Response {
    asset("text/javascript; charset=utf-8", SCRIPT)
}

#[cfg(test)]
#[path = "../../../tests/server/http/callback_page.rs"]
mod tests;
