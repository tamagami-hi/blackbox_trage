use anyhow::{Context, Result, bail};
use reqwest::Url;

const POSTBACK_VARIABLE: &str = "DHAN_POSTBACK_URL";

pub(crate) fn postback_path() -> Result<String> {
    let configured =
        std::env::var(POSTBACK_VARIABLE).with_context(|| format!("Missing {POSTBACK_VARIABLE}"))?;
    Ok(route_of(&parse_public_route(
        POSTBACK_VARIABLE,
        &configured,
    )?))
}

pub(crate) fn parse_public_route(variable: &str, value: &str) -> Result<Url> {
    let raw = value.trim();
    if raw.contains(['{', '}', '*']) {
        bail!("{variable} must not contain route metacharacters");
    }
    let url = Url::parse(raw).map_err(|_| anyhow::anyhow!("{variable} is not a URL"))?;
    if !matches!(url.scheme(), "http" | "https") {
        bail!("{variable} must be http or https");
    }
    if url.host_str().unwrap_or_default().is_empty() {
        bail!("{variable} must name a host");
    }
    if !url.username().is_empty() || url.password().is_some() {
        bail!("{variable} must not carry credentials");
    }
    if url.fragment().is_some() {
        bail!("{variable} must not carry a fragment");
    }
    let path = url.path();
    if path.is_empty() || path == "/" {
        bail!("{variable} needs a path, so the route is its own");
    }
    Ok(url)
}

pub(crate) fn route_of(url: &Url) -> String {
    url.path().trim_end_matches('/').to_owned()
}

#[cfg(test)]
#[path = "../../tests/dhan/postback_route.rs"]
mod tests;
