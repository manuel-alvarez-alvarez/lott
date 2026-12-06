//! The HTTP seam of the registry. A [`Transport`] makes one request and does
//! not follow redirects. [`get_following`] adds the rules of `agent-catalog`:
//! `https` only and at most 10 redirects.

use std::fmt;
use std::io::{self, Read};
use std::time::Duration;

/// The most redirects that one fetch follows.
pub const MAX_REDIRECTS: usize = 10;

/// One request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HttpRequest {
    pub url: String,
    /// The value of the header `If-None-Match`.
    pub if_none_match: Option<String>,
    /// The time limit of the whole request, with its body.
    pub total_timeout: Option<Duration>,
}

/// One response. The body is not read yet.
pub struct HttpResponse {
    pub status: u16,
    pub etag: Option<String>,
    pub location: Option<String>,
    pub content_length: Option<u64>,
    pub body: Box<dyn Read + Send>,
}

/// A request that did not give a response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HttpError {
    Timeout,
    Connect(String),
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HttpError::Timeout => write!(f, "timeout"),
            HttpError::Connect(cause) => write!(f, "{cause}"),
        }
    }
}

/// The HTTP client. A test gives its own, so no test uses the network.
pub trait Transport: Send + Sync {
    /// Send one `GET`. Do not follow a redirect. A status of 4xx or 5xx is a
    /// response, not an error.
    ///
    /// # Errors
    ///
    /// Fails when no response arrives.
    fn get(&self, request: &HttpRequest) -> Result<HttpResponse, HttpError>;
}

/// The client of the program, on `ureq` with `rustls`.
#[derive(Clone, Debug, Default)]
pub struct UreqTransport;

impl Transport for UreqTransport {
    fn get(&self, request: &HttpRequest) -> Result<HttpResponse, HttpError> {
        let mut builder = ureq::get(&request.url)
            .config()
            .max_redirects(0)
            .http_status_as_error(false)
            .https_only(true)
            .timeout_global(request.total_timeout)
            .build();
        if let Some(etag) = &request.if_none_match {
            builder = builder.header("If-None-Match", etag);
        }
        let response = builder.call().map_err(|error| match error {
            ureq::Error::Timeout(_) => HttpError::Timeout,
            other => HttpError::Connect(other.to_string()),
        })?;
        let header = |name: &str| {
            response
                .headers()
                .get(name)
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned)
        };
        let status = response.status().as_u16();
        let etag = header("etag");
        let location = header("location");
        let content_length = header("content-length").and_then(|value| value.parse().ok());
        Ok(HttpResponse {
            status,
            etag,
            location,
            content_length,
            body: Box::new(response.into_body().into_reader()),
        })
    }
}

/// Why a fetch failed.
#[derive(Debug, PartialEq, Eq)]
pub enum FetchError {
    /// An address that is not `https`.
    NotHttps(String),
    TooManyRedirects,
    Http(HttpError),
    Status(u16),
    TooLarge,
    /// The body could not be read.
    Read(String),
    NotAnIndex,
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FetchError::NotHttps(url) => write!(f, "not an https address: {url}"),
            FetchError::TooManyRedirects => write!(f, "too many redirects"),
            FetchError::Http(error) => write!(f, "{error}"),
            FetchError::Status(status) => write!(f, "status {status}"),
            FetchError::TooLarge => write!(f, "body is too large"),
            FetchError::Read(cause) => write!(f, "{cause}"),
            FetchError::NotAnIndex => write!(f, "not a JSON object"),
        }
    }
}

pub(crate) fn is_https(url: &str) -> bool {
    url.len() > 8 && url[..8].eq_ignore_ascii_case("https://")
}

/// The address that `location` gives, from the address `base`.
fn resolve(base: &str, location: &str) -> String {
    if location.contains("://") {
        return location.to_owned();
    }
    let after_scheme = base.find("://").map_or(0, |i| i + 3);
    let origin_end = base[after_scheme..]
        .find('/')
        .map_or(base.len(), |i| after_scheme + i);
    let origin = &base[..origin_end];
    if location.starts_with('/') {
        format!("{origin}{location}")
    } else {
        let dir_end = base[..base.find(['?', '#']).unwrap_or(base.len())]
            .rfind('/')
            .map_or(origin_end, |i| i.max(origin_end));
        format!("{}/{location}", &base[..dir_end])
    }
}

/// Send the request and follow each redirect, with `https` for each address.
/// The result has a status other than a redirect.
///
/// # Errors
///
/// Fails for an address that is not `https`, for more than 10 redirects and
/// when the transport gives no response.
pub fn get_following(
    transport: &dyn Transport,
    mut request: HttpRequest,
) -> Result<HttpResponse, FetchError> {
    // One deadline covers the first request and each redirect.
    let deadline = request
        .total_timeout
        .map(|limit| std::time::Instant::now() + limit);
    for hop in 0..=MAX_REDIRECTS {
        if !is_https(&request.url) {
            return Err(FetchError::NotHttps(request.url));
        }
        if let Some(deadline) = deadline.filter(|_| hop > 0) {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                return Err(FetchError::Http(HttpError::Timeout));
            }
            request.total_timeout = Some(left);
        }
        let response = transport.get(&request).map_err(FetchError::Http)?;
        if matches!(response.status, 301 | 302 | 303 | 307 | 308)
            && let Some(location) = &response.location
        {
            request.url = resolve(&request.url, location);
            continue;
        }
        return Ok(response);
    }
    Err(FetchError::TooManyRedirects)
}

/// The result of a fetch of a small body.
#[derive(Debug, PartialEq, Eq)]
pub enum Fetched {
    NotModified,
    Body {
        bytes: Vec<u8>,
        etag: Option<String>,
    },
}

/// Get a body of at most `limit` bytes. A status of 200 gives the body, and a
/// status of 304 gives [`Fetched::NotModified`].
///
/// # Errors
///
/// Fails for each cause of [`FetchError`].
pub fn fetch_limited(
    transport: &dyn Transport,
    request: HttpRequest,
    limit: u64,
) -> Result<Fetched, FetchError> {
    let mut response = get_following(transport, request)?;
    match response.status {
        304 => return Ok(Fetched::NotModified),
        200 => {}
        status => return Err(FetchError::Status(status)),
    }
    if response.content_length.is_some_and(|length| length > limit) {
        return Err(FetchError::TooLarge);
    }
    let mut bytes = Vec::new();
    (&mut response.body)
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|error: io::Error| FetchError::Read(error.to_string()))?;
    if bytes.len() as u64 > limit {
        return Err(FetchError::TooLarge);
    }
    Ok(Fetched::Body {
        bytes,
        etag: response.etag,
    })
}
