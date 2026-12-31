//! The httpOnly refresh-token cookie, emitted directly by the public auth
//! handlers.
//!
//! No cookie middleware lives in this tree (and none is needed): the
//! handlers build `Set-Cookie` and parse `Cookie` themselves. The
//! attributes are the hardening set: HttpOnly (page scripts can never read
//! the credential), Secure, SameSite=Strict, and a Path the HOST pins to
//! the mount base it chose for the public auth router (see the mounting
//! contract on [`crate::presentation::http::public_auth_routes`]) — the
//! cookie never rides any other request path. A session cookie (no
//! Max-Age): closing the browser ends the session.
//!
//! Same-site law for deployers: the browser origin must be SAME-SITE with
//! the API origin or a Strict cookie is silently never sent — sibling
//! subdomains qualify, `localhost` versus `127.0.0.1` does not.
//!
//! Several browser apps on one API host share one cookie, and so one sign-in,
//! unless the host names them ([`RefreshCookies::with_app`]).

use std::collections::HashMap;

use axum::http::{
    header::{self, InvalidHeaderValue},
    uri::Uri,
    HeaderMap, HeaderValue,
};

/// The cookie carrying the refresh token.
const REFRESH_COOKIE_NAME: &str = "sapiens_refresh";

/// Build the `Set-Cookie` header value that arms the refresh cookie under
/// the given path (the host's mount base for the auth router). A remembered
/// session (keep me signed in) passes `Some(max_age_secs)`: the cookie then
/// survives browser restarts for as long as the refresh token lives.
///
/// # Errors
///
/// Returns [`InvalidHeaderValue`] when `value` or `path` holds a byte a header
/// cannot carry (a control character such as a newline). The path comes from
/// host configuration, so a bad one is a deployment error, not a panic.
pub fn try_refresh_cookie_header(
    value: &str,
    path: &str,
    max_age_secs: Option<i64>,
) -> Result<HeaderValue, InvalidHeaderValue> {
    cookie_header(REFRESH_COOKIE_NAME, value, path, max_age_secs)
}

/// The `Set-Cookie` value for the refresh cookie `name`; every refresh cookie
/// gets the same attributes.
fn cookie_header(
    name: &str,
    value: &str,
    path: &str,
    max_age_secs: Option<i64>,
) -> Result<HeaderValue, InvalidHeaderValue> {
    let max_age = max_age_secs.map_or_else(String::new, |secs| format!("; Max-Age={secs}"));
    format!("{name}={value}; Path={path}; HttpOnly; Secure; SameSite=Strict{max_age}").parse()
}

/// Build the `Set-Cookie` header value that clears the refresh cookie.
///
/// # Errors
///
/// Returns [`InvalidHeaderValue`] when `path` holds a byte a header cannot carry.
pub fn try_clear_refresh_cookie_header(path: &str) -> Result<HeaderValue, InvalidHeaderValue> {
    cookie_header(REFRESH_COOKIE_NAME, "", path, Some(0))
}

/// Build the `Set-Cookie` header value that arms the refresh cookie.
///
/// # Panics
///
/// Panics when `value` or `path` holds a byte a header cannot carry.
#[deprecated(note = "panics on a path a header cannot carry; use try_refresh_cookie_header")]
#[allow(
    clippy::expect_used,
    reason = "kept only so callers outside this crate still compile; every caller here uses the fallible twin"
)]
pub fn refresh_cookie_header(value: &str, path: &str, max_age_secs: Option<i64>) -> HeaderValue {
    try_refresh_cookie_header(value, path, max_age_secs)
        .expect("cookie header with caller-supplied path always parses")
}

/// Build the `Set-Cookie` header value that clears the refresh cookie.
///
/// # Panics
///
/// Panics when `path` holds a byte a header cannot carry.
#[deprecated(note = "panics on a path a header cannot carry; use try_clear_refresh_cookie_header")]
#[allow(
    clippy::expect_used,
    reason = "kept only so callers outside this crate still compile; every caller here uses the fallible twin"
)]
pub fn clear_refresh_cookie_header(path: &str) -> HeaderValue {
    try_clear_refresh_cookie_header(path)
        .expect("cookie header with caller-supplied path always parses")
}

/// Read one cookie's value off a `Cookie` header. Refresh tokens are
/// base64url, so the simple `name=value` scan is exact for this cookie.
fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    let prefix = format!("{name}=");
    // An HTTP/2 client may send its cookies in several headers.
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|raw| raw.to_str().ok())
        .flat_map(|raw| raw.split(';'))
        .find_map(|part| part.trim().strip_prefix(&prefix).map(str::to_string))
}

/// Why a host's list of apps is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CookieAppError {
    /// The name does not fit in a cookie name.
    #[error("cookie app name {0:?} must be 1 to 32 characters of a-z, 0-9, '-' and '_'")]
    InvalidName(String),
    /// A browser never sends this as its `Origin`, so the entry could not match.
    #[error("{0:?} is not an exact origin such as https://app.example.com, as a browser sends it")]
    NotAnOrigin(String),
    /// One origin has one cookie.
    #[error("origin {0} already belongs to another app")]
    OriginTaken(String),
}

/// A refresh cookie a request carried.
#[derive(Clone, PartialEq, Eq)]
pub struct PresentedCookie {
    name: String,
    /// The refresh token in it.
    pub token: String,
}

impl PresentedCookie {
    fn read(headers: &HeaderMap, name: &str) -> Option<Self> {
        // Clearing a cookie empties it first: an empty one is no cookie.
        let token = cookie_value(headers, name).filter(|token| !token.is_empty())?;
        Some(Self {
            name: name.to_string(),
            token,
        })
    }
}

/// The refresh cookies of one API host: which browser origins get one, under
/// which name, and the path they are scoped to.
///
/// The app is told by the request's `Origin`, which a page cannot choose, and
/// looked up in this list: nothing in a request names a cookie. Two apps on one
/// origin cannot be told apart and share a cookie.
///
/// **Moving to named apps.** While some origin still uses the default name, that
/// cookie is that app's alone. Once every origin belongs to a named app, a
/// cookie under the default name can only be from before the move: the first app
/// that refreshes with it takes it over under its own name, so the sign-in lives
/// on there, and the other apps sign in once more. A sign-out ends it too, or
/// the next refresh would bring the person back in.
#[derive(Debug, Clone)]
pub struct RefreshCookies {
    path: String,
    /// The cookie name of every allowed origin.
    names: HashMap<String, String>,
}

impl RefreshCookies {
    /// Cookies scoped to `path`, the mount base of the auth router. `origins`
    /// are the browser origins that share the default cookie, `sapiens_refresh`;
    /// leave it empty when every app gets a name.
    ///
    /// # Errors
    /// [`CookieAppError::NotAnOrigin`] for an entry that is not one exact origin.
    pub fn new(path: String, origins: Vec<String>) -> Result<Self, CookieAppError> {
        if let Some(entry) = origins.iter().find(|entry| !is_exact_origin(entry)) {
            return Err(CookieAppError::NotAnOrigin(entry.clone()));
        }
        Ok(Self::unchecked(path, origins))
    }

    /// [`Self::new`] for a list that was never checked: an entry that is not an
    /// exact origin matches no request.
    pub(crate) fn unchecked(path: String, origins: Vec<String>) -> Self {
        let names = origins
            .into_iter()
            .map(|origin| (origin, REFRESH_COOKIE_NAME.to_string()))
            .collect();
        Self { path, names }
    }

    /// Give the app served from `origins` a cookie of its own,
    /// `sapiens_refresh_<app>`.
    ///
    /// # Errors
    /// [`CookieAppError`] for a name that does not fit in a cookie name, an entry
    /// that is not one exact origin, or an origin that another app has.
    pub fn with_app(mut self, app: &str, origins: Vec<String>) -> Result<Self, CookieAppError> {
        let fits = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_');
        if app.is_empty() || app.len() > 32 || !app.chars().all(fits) {
            return Err(CookieAppError::InvalidName(app.to_string()));
        }
        let name = format!("{REFRESH_COOKIE_NAME}_{app}");
        for origin in origins {
            if !is_exact_origin(&origin) {
                return Err(CookieAppError::NotAnOrigin(origin));
            }
            if self.names.get(&origin).is_some_and(|taken| *taken != name) {
                return Err(CookieAppError::OriginTaken(origin));
            }
            self.names.insert(origin, name.clone());
        }
        Ok(self)
    }

    /// Whether the request comes from a browser page this host trusts with a
    /// cookie: its `Origin` is on the list.
    #[must_use]
    pub fn allows(&self, headers: &HeaderMap) -> bool {
        self.listed_name(headers).is_some()
    }

    fn listed_name(&self, headers: &HeaderMap) -> Option<&str> {
        let origin = headers.get(header::ORIGIN)?.to_str().ok()?;
        self.names.get(origin).map(String::as_str)
    }

    /// The name for this request's app; a request from no listed origin is
    /// answered about the default one.
    fn name(&self, headers: &HeaderMap) -> &str {
        self.listed_name(headers).unwrap_or(REFRESH_COOKIE_NAME)
    }

    /// The refresh cookie the request carries for its own app.
    #[must_use]
    pub fn own(&self, headers: &HeaderMap) -> Option<PresentedCookie> {
        PresentedCookie::read(headers, self.name(headers))
    }

    /// Every refresh cookie the request's app may use, the one to refresh with
    /// first: its own, then a cookie from before the apps had names.
    #[must_use]
    pub fn presented(&self, headers: &HeaderMap) -> Vec<PresentedCookie> {
        let named = self.name(headers) != REFRESH_COOKIE_NAME;
        let default_is_free = !self.names.values().any(|name| name == REFRESH_COOKIE_NAME);
        let old = (named && default_is_free)
            .then(|| PresentedCookie::read(headers, REFRESH_COOKIE_NAME))
            .flatten();
        self.own(headers).into_iter().chain(old).collect()
    }

    /// The `Set-Cookie` values that arm the app's cookie with `value` and clear
    /// those of `used` that have another name.
    ///
    /// # Errors
    /// [`InvalidHeaderValue`] when the path holds a byte a header cannot carry.
    pub fn arm(
        &self,
        headers: &HeaderMap,
        value: &str,
        max_age_secs: Option<i64>,
        used: &[PresentedCookie],
    ) -> Result<Vec<HeaderValue>, InvalidHeaderValue> {
        let own = self.name(headers);
        let others = used.iter().filter(|cookie| cookie.name != own);
        std::iter::once(cookie_header(own, value, &self.path, max_age_secs))
            .chain(others.map(|cookie| cookie_header(&cookie.name, "", &self.path, Some(0))))
            .collect()
    }

    /// The `Set-Cookie` values that clear the app's cookie and those of `used`.
    ///
    /// # Errors
    /// [`InvalidHeaderValue`] when the path holds a byte a header cannot carry.
    pub fn clear(
        &self,
        headers: &HeaderMap,
        used: &[PresentedCookie],
    ) -> Result<Vec<HeaderValue>, InvalidHeaderValue> {
        self.arm(headers, "", Some(0), used)
    }
}

/// Whether `entry` is written as a browser writes an `Origin`: scheme, host in
/// lower case and a port only when it is not the scheme's own, nothing after it.
fn is_exact_origin(entry: &str) -> bool {
    let Ok(uri) = entry.parse::<Uri>() else {
        return false;
    };
    let (Some(scheme), Some(host)) = (uri.scheme_str(), uri.host()) else {
        return false;
    };
    let own_port = match scheme {
        "https" => 443,
        "http" => 80,
        _ => return false,
    };
    let port = uri
        .port_u16()
        .filter(|port| *port != own_port)
        .map_or_else(String::new, |port| format!(":{port}"));
    !host.is_empty()
        && !host.contains('*')
        && entry == format!("{scheme}://{}{port}", host.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderMap;

    #[test]
    fn refresh_cookie_carries_the_hardening_attributes() {
        let raw = try_refresh_cookie_header("jwt-value", "/api/v1/auth", None)
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        assert!(raw.starts_with("sapiens_refresh=jwt-value;"));
        assert!(raw.contains("Path=/api/v1/auth"));
        assert!(raw.contains("HttpOnly"));
        assert!(raw.contains("Secure"));
        assert!(raw.contains("SameSite=Strict"));
        assert!(!raw.contains("Max-Age"));
    }

    #[test]
    fn remembered_cookie_carries_the_refresh_lifetime() {
        let raw = try_refresh_cookie_header("jwt-value", "/api/v1/auth", Some(2_592_000))
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        assert!(raw.contains("Max-Age=2592000"));
        for attr in ["HttpOnly", "Secure", "SameSite=Strict", "Path=/api/v1/auth"] {
            assert!(raw.contains(attr), "missing `{attr}`: {raw:?}");
        }
    }

    #[test]
    fn clear_cookie_expires_immediately() {
        let raw = try_clear_refresh_cookie_header("/api/v1/auth")
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        assert!(raw.starts_with("sapiens_refresh=;"));
        assert!(raw.contains("Max-Age=0"));
    }

    #[test]
    fn a_path_a_header_cannot_carry_is_an_error_not_a_panic() {
        assert!(try_refresh_cookie_header("jwt-value", "/api\n/auth", None).is_err());
        assert!(try_clear_refresh_cookie_header("/api\n/auth").is_err());
    }

    #[test]
    fn cookie_value_reads_through_a_cookie_header() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            "other=1; sapiens_refresh=abc.def.ghi; again=2"
                .parse()
                .unwrap(),
        );
        assert_eq!(
            cookie_value(&headers, REFRESH_COOKIE_NAME).as_deref(),
            Some("abc.def.ghi")
        );
        assert_eq!(cookie_value(&headers, "absent"), None);
    }

    #[test]
    fn cookie_value_reads_every_cookie_header() {
        let mut headers = HeaderMap::new();
        headers.append(header::COOKIE, "other=1".parse().unwrap());
        headers.append(header::COOKIE, "sapiens_refresh=abc".parse().unwrap());
        assert_eq!(
            cookie_value(&headers, REFRESH_COOKIE_NAME).as_deref(),
            Some("abc")
        );
    }

    #[test]
    fn a_list_of_apps_takes_plain_names_and_one_app_per_origin() {
        let origin = || vec!["https://a.example".to_string()];
        for name in ["", "Seller", "a b", "a;b", "a=b", &"x".repeat(33)] {
            let refused =
                RefreshCookies::unchecked("/auth".into(), vec![]).with_app(name, origin());
            assert_eq!(
                refused.unwrap_err(),
                CookieAppError::InvalidName(name.to_string())
            );
        }
        let taken = Err(CookieAppError::OriginTaken("https://a.example".into()));
        let shared =
            RefreshCookies::unchecked("/auth".into(), origin()).with_app("seller", origin());
        assert_eq!(shared.map(drop), taken);
        let twice = RefreshCookies::unchecked("/auth".into(), vec![])
            .with_app("console", origin())
            .and_then(|cookies| cookies.with_app("seller", origin()));
        assert_eq!(twice.map(drop), taken);
    }

    #[test]
    fn an_entry_that_no_browser_sends_as_its_origin_is_refused() {
        for exact in [
            "https://app.example.com",
            "http://127.0.0.1:5178",
            "http://localhost:8080",
            "http://[::1]:3000",
            "https://app.example.com:80",
        ] {
            let entry = vec![exact.to_string()];
            assert!(
                RefreshCookies::new("/auth".into(), entry).is_ok(),
                "{exact}"
            );
        }
        for entry in [
            "",
            "*",
            "null",
            "app.example.com",
            "https://",
            "https://*.example.com",
            "https://app.example.com/",
            "https://app.example.com/login",
            "https://app.example.com?a",
            "https://app.example.com:443",
            "http://app.example.com:80",
            "https://app.example.com:",
            "https://App.example.com",
            "HTTPS://app.example.com",
            "https://me@app.example.com",
            " https://app.example.com",
            "https://a.example,https://b.example",
            "ftp://app.example.com",
        ] {
            let refused = Err(CookieAppError::NotAnOrigin(entry.to_string()));
            let list = || vec![entry.to_string()];
            let new = RefreshCookies::new("/auth".into(), list());
            assert_eq!(new.map(drop), refused, "{entry:?}");
            let app = RefreshCookies::unchecked("/auth".into(), vec![]).with_app("a", list());
            assert_eq!(app.map(drop), refused, "{entry:?}");
        }
    }
}
