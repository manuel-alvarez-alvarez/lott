//! The registry: the cache of the index and of the quarantine list, the
//! consent file and [`Catalog`], the implementation of the catalog port.

use std::sync::Arc;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lott_core::catalog::{
    Approval, CatalogPort, Distribution, IndexLoad, InstallEvent, InstallHandle, InstallRequest,
    RegistryStatus,
};
use lott_core::settings::Registry;
use serde_json::{Map, Value, json};

use crate::Environment;
use crate::files::{Dirs, LottFile};
use crate::http::{FetchError, Fetched, HttpRequest, Transport, UreqTransport, fetch_limited};
use crate::install::{self, Cancel, Limits};
use crate::registry_index::{Platform, agent_dir, is_valid_id, is_valid_version, parse_entries};

/// The time limit of the index request and of the quarantine request.
pub const INDEX_TIMEOUT: Duration = Duration::from_secs(10);
/// The oldest index in hours that `lott` uses without a new request.
pub const MAX_INDEX_AGE_HOURS: u32 = 24;
/// The body limit of the index and of the quarantine list.
pub const INDEX_LIMIT: u64 = 5 * 1024 * 1024;

type Clock = Arc<dyn Fn() -> SystemTime + Send + Sync>;

/// A cache file: the body, the `ETag` and the time of the response.
#[derive(Clone, Debug)]
struct Cache {
    etag: Option<String>,
    /// Seconds since the Unix epoch.
    time: u64,
    body: Value,
}

impl Cache {
    fn read(dirs: &Dirs, file: LottFile) -> Option<Cache> {
        dirs.read(file, |bytes| {
            let value: Value = serde_json::from_slice(bytes).ok()?;
            Some(Some(Cache {
                etag: value.get("etag").and_then(Value::as_str).map(str::to_owned),
                time: value.get("time")?.as_u64()?,
                body: value.get("body")?.clone(),
            }))
        })
    }

    fn write(&self, dirs: &Dirs, file: LottFile) {
        let text = json!({ "etag": self.etag, "time": self.time, "body": self.body });
        // A cache that cannot be written is not a reason to stop.
        let _ = dirs.write(file, text.to_string().as_bytes());
    }
}

fn is_index(body: &Value) -> bool {
    body.get("agents").is_some_and(Value::is_array)
}

fn is_list(body: &Value) -> bool {
    body.is_object()
}

fn seconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The local date `YYYY-MM-DD` of a time.
fn local_date(time: u64) -> String {
    let timestamp = i64::try_from(time)
        .ok()
        .and_then(|secs| jiff::Timestamp::from_second(secs).ok())
        .unwrap_or_default();
    timestamp
        .to_zoned_datetime(jiff::tz::TimeZone::system())
        .date()
        .to_string()
}

/// The registry work of the host: network, cache and installs.
#[derive(Clone)]
pub struct Catalog {
    transport: Arc<dyn Transport>,
    dirs: Dirs,
    platform: Platform,
    clock: Clock,
    limits: Limits,
}

impl Catalog {
    /// The catalog of this process. `None` when no cache directory is known.
    pub fn new(environment: &Environment) -> Option<Catalog> {
        Some(Catalog::with_parts(
            Arc::new(UreqTransport),
            Dirs::locate(environment)?,
            Platform::detect(environment),
            Arc::new(SystemTime::now),
        ))
    }

    /// A catalog with its own client, directories, system and clock.
    pub fn with_parts(
        transport: Arc<dyn Transport>,
        dirs: Dirs,
        platform: Platform,
        clock: Clock,
    ) -> Catalog {
        Catalog {
            transport,
            dirs,
            platform,
            clock,
            limits: Limits::default(),
        }
    }

    /// The same catalog with other install limits.
    #[must_use]
    pub fn with_limits(mut self, limits: Limits) -> Catalog {
        self.limits = limits;
        self
    }

    /// The approvals of `consent.json`.
    pub fn read_consents(&self) -> Vec<Approval> {
        read_consents(&self.dirs)
    }

    /// Refresh one cache file. Send the request, and return the cache that
    /// holds the new body, or `None` when the request failed. A failed request
    /// does not change the file.
    fn refresh(
        &self,
        file: LottFile,
        url: &str,
        cached: Option<&Cache>,
        now: u64,
        valid: fn(&Value) -> bool,
    ) -> Option<Cache> {
        let request = HttpRequest {
            url: url.to_owned(),
            if_none_match: cached.and_then(|c| c.etag.clone()),
            total_timeout: Some(INDEX_TIMEOUT),
        };
        let fetched: Result<Cache, FetchError> =
            fetch_limited(self.transport.as_ref(), request, INDEX_LIMIT).and_then(|f| match f {
                Fetched::NotModified => cached
                    .map(|c| Cache {
                        time: now,
                        ..c.clone()
                    })
                    .ok_or(FetchError::Status(304)),
                Fetched::Body { bytes, etag } => serde_json::from_slice::<Value>(&bytes)
                    .ok()
                    .filter(valid)
                    .map(|body| Cache {
                        etag,
                        time: now,
                        body,
                    })
                    .ok_or(FetchError::NotAnIndex),
            });
        let cache = fetched.ok()?;
        cache.write(&self.dirs, file);
        Some(cache)
    }

    /// Load the index and the quarantine list. It sends a request only when
    /// the cache of the index is missing or older than `max_age_hours`.
    pub fn load_index_blocking(&self, registry: &Registry) -> IndexLoad {
        let now = seconds((self.clock)());
        let index = Cache::read(&self.dirs, LottFile::Registry);
        let quarantine = Cache::read(&self.dirs, LottFile::Quarantine);
        // The index is never older than 24 hours, whatever the setting says.
        let max_age = u64::from(registry.max_age_hours.min(MAX_INDEX_AGE_HOURS)) * 3600;
        let fresh = index
            .as_ref()
            .is_some_and(|c| now.saturating_sub(c.time) <= max_age);
        let (used, quarantine, status) = if fresh {
            (index, quarantine, RegistryStatus::Idle)
        } else {
            let (fresh_index, fresh_quarantine) = thread::scope(|scope| {
                let list = scope.spawn(|| {
                    self.refresh(
                        LottFile::Quarantine,
                        &registry.quarantine_url,
                        quarantine.as_ref(),
                        now,
                        is_list,
                    )
                });
                let index_result = self.refresh(
                    LottFile::Registry,
                    &registry.url,
                    index.as_ref(),
                    now,
                    is_index,
                );
                (index_result, list.join().ok().flatten())
            });
            let quarantine = fresh_quarantine.or(quarantine);
            match (fresh_index, index) {
                (Some(cache), _) => (Some(cache), quarantine, RegistryStatus::Idle),
                (None, Some(old)) => {
                    let date = local_date(old.time);
                    (Some(old), quarantine, RegistryStatus::Cached { date })
                }
                (None, None) => (None, quarantine, RegistryStatus::Unreachable),
            }
        };
        let list: Option<&Map<String, Value>> =
            quarantine.as_ref().and_then(|c| c.body.as_object());
        let entries = used
            .map(|cache| {
                parse_entries(
                    &cache.body,
                    list,
                    &registry.prefer,
                    &self.platform,
                    &self.dirs,
                )
            })
            .unwrap_or_default();
        IndexLoad {
            entries,
            status,
            quarantine_available: list.is_some(),
        }
    }

    /// Download and install, and send each step to `events`. The call returns
    /// when the install ends.
    pub fn install_blocking(
        &self,
        request: &InstallRequest,
        events: &dyn Fn(InstallEvent),
        cancel: &Cancel,
    ) {
        install::run(
            &self.transport,
            &self.dirs,
            request,
            events,
            cancel,
            &self.limits,
        );
    }
}

struct Handle(Arc<Cancel>);

impl InstallHandle for Handle {
    fn cancel(&self) {
        self.0.cancel();
    }
}

impl CatalogPort for Catalog {
    fn load_index(&self, registry: Registry, done: Box<dyn FnOnce(IndexLoad) + Send>) {
        let catalog = self.clone();
        thread::spawn(move || done(catalog.load_index_blocking(&registry)));
    }

    fn install(
        &self,
        request: InstallRequest,
        events: Box<dyn Fn(InstallEvent) + Send>,
    ) -> Box<dyn InstallHandle> {
        let cancel = Arc::new(Cancel::default());
        let catalog = self.clone();
        let worker = Arc::clone(&cancel);
        thread::spawn(move || catalog.install_blocking(&request, &*events, &worker));
        Box::new(Handle(cancel))
    }

    fn prune(&self, id: &str, keep: &str) {
        if !is_valid_id(id) {
            return;
        }
        let Ok(entries) = std::fs::read_dir(agent_dir(&self.dirs, id)) else {
            return;
        };
        for entry in entries.filter_map(Result::ok) {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name != keep && is_valid_version(&name) && entry.path().is_dir() {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    }

    fn save_consents(&self, approvals: &[Approval]) -> bool {
        let list: Vec<Value> = approvals
            .iter()
            .map(|a| json!({ "id": a.id, "version": a.version, "kind": kind_name(a.kind) }))
            .collect();
        let text = json!({ "approvals": list }).to_string();
        self.dirs.write(LottFile::Consent, text.as_bytes()).is_ok()
    }
}

fn kind_name(kind: Distribution) -> &'static str {
    match kind {
        Distribution::Binary => "binary",
        Distribution::Npx => "npx",
        Distribution::Uvx => "uvx",
    }
}

/// The approvals of `consent.json`. A file that is missing or not valid gives
/// no approval.
pub fn read_consents(dirs: &Dirs) -> Vec<Approval> {
    dirs.read(LottFile::Consent, |bytes| {
        let value: Value = serde_json::from_slice(bytes).ok()?;
        Some(
            value
                .get("approvals")?
                .as_array()?
                .iter()
                .filter_map(|item| {
                    let kind = match item.get("kind")?.as_str()? {
                        "binary" => Distribution::Binary,
                        "npx" => Distribution::Npx,
                        "uvx" => Distribution::Uvx,
                        _ => return None,
                    };
                    Some(Approval {
                        id: item.get("id")?.as_str()?.to_owned(),
                        version: item.get("version")?.as_str()?.to_owned(),
                        kind,
                    })
                })
                .collect::<Vec<_>>(),
        )
    })
}
