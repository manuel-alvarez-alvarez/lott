//! Shared helpers of the registry tests: a fake HTTP client, a catalog on a
//! temporary directory and archive builders. No test uses the network.
#![allow(dead_code)]

use std::collections::HashMap;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use lott_core::settings::Registry;
use lott_host::{Catalog, Dirs, HttpError, HttpRequest, HttpResponse, Platform, Transport};
use serde_json::{Value, json};
use tempfile::TempDir;

pub const INDEX_URL: &str = "https://registry.example/registry.json";
pub const QUARANTINE_URL: &str = "https://registry.example/quarantine.json";
/// 3 December 2026, 10:00 UTC.
pub const DEC_3: u64 = 1_796_292_000;
pub const HOUR: u64 = 3600;

type Handler = Box<dyn Fn(&HttpRequest) -> Result<HttpResponse, HttpError> + Send + Sync>;

/// A fake HTTP client: one handler for each address, and a log of requests.
#[derive(Default)]
pub struct Fake {
    routes: Mutex<HashMap<String, Handler>>,
    log: Mutex<Vec<HttpRequest>>,
}

impl Transport for Fake {
    fn get(&self, request: &HttpRequest) -> Result<HttpResponse, HttpError> {
        self.log.lock().unwrap().push(request.clone());
        match self.routes.lock().unwrap().get(&request.url) {
            Some(handler) => handler(request),
            None => Err(HttpError::Connect("no route".into())),
        }
    }
}

impl Fake {
    pub fn route(
        &self,
        url: &str,
        handler: impl Fn(&HttpRequest) -> Result<HttpResponse, HttpError> + Send + Sync + 'static,
    ) {
        self.routes
            .lock()
            .unwrap()
            .insert(url.to_owned(), Box::new(handler));
    }

    /// Answer each request to `url` with a status, an `ETag` and a body.
    pub fn serve(&self, url: &str, status: u16, etag: Option<&str>, body: &[u8]) {
        let etag = etag.map(str::to_owned);
        let body = body.to_vec();
        self.route(url, move |_| {
            Ok(response(status, etag.clone(), None, body.clone()))
        });
    }

    pub fn serve_json(&self, url: &str, etag: Option<&str>, body: &Value) {
        self.serve(url, 200, etag, body.to_string().as_bytes());
    }

    pub fn requests(&self) -> Vec<HttpRequest> {
        self.log.lock().unwrap().clone()
    }

    pub fn requests_to(&self, url: &str) -> Vec<HttpRequest> {
        self.requests()
            .into_iter()
            .filter(|r| r.url == url)
            .collect()
    }
}

pub fn response(
    status: u16,
    etag: Option<String>,
    location: Option<String>,
    body: Vec<u8>,
) -> HttpResponse {
    HttpResponse {
        status,
        etag,
        location,
        content_length: Some(body.len() as u64),
        body: Box::new(io::Cursor::new(body)),
    }
}

/// A body that gives `prefix` and then waits until `release` is dropped.
pub struct Stalling {
    prefix: io::Cursor<Vec<u8>>,
    release: std::sync::mpsc::Receiver<()>,
}

impl Stalling {
    pub fn new(prefix: Vec<u8>) -> (Stalling, std::sync::mpsc::Sender<()>) {
        let (sender, release) = std::sync::mpsc::channel();
        (
            Stalling {
                prefix: io::Cursor::new(prefix),
                release,
            },
            sender,
        )
    }
}

impl Read for Stalling {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.prefix.read(buf)?;
        if n > 0 {
            return Ok(n);
        }
        let _ = self.release.recv();
        Ok(0)
    }
}

/// A catalog on a temporary directory with a fake client and a clock that
/// the test sets.
pub struct Setup {
    pub root: TempDir,
    pub fake: Arc<Fake>,
    pub dirs: Dirs,
    pub now: Arc<AtomicU64>,
}

impl Setup {
    pub fn new() -> Setup {
        let root = TempDir::new().unwrap();
        let dirs = Dirs {
            state: root.path().join("state"),
            cache: root.path().join("cache"),
        };
        Setup {
            root,
            fake: Arc::new(Fake::default()),
            dirs,
            now: Arc::new(AtomicU64::new(DEC_3)),
        }
    }

    pub fn catalog(&self, platform: Platform) -> Catalog {
        let now = Arc::clone(&self.now);
        Catalog::with_parts(
            self.fake.clone(),
            self.dirs.clone(),
            platform,
            Arc::new(move || {
                std::time::UNIX_EPOCH + std::time::Duration::from_secs(now.load(Ordering::SeqCst))
            }),
        )
    }

    pub fn set_now(&self, seconds: u64) {
        self.now.store(seconds, Ordering::SeqCst);
    }

    pub fn cache(&self) -> PathBuf {
        self.dirs.cache.clone()
    }

    /// Write a cache file as the program would have written it.
    pub fn write_cache(&self, name: &str, etag: Option<&str>, time: u64, body: &Value) {
        std::fs::create_dir_all(self.cache()).unwrap();
        std::fs::write(
            self.cache().join(name),
            json!({ "etag": etag, "time": time, "body": body }).to_string(),
        )
        .unwrap();
    }

    pub fn read_cache(&self, name: &str) -> Option<Value> {
        let text = std::fs::read_to_string(self.cache().join(name)).ok()?;
        serde_json::from_str(&text).ok()
    }

    pub fn install_dir(&self, id: &str, version: &str) -> PathBuf {
        self.cache().join("agents").join(id).join(version)
    }
}

pub fn registry() -> Registry {
    Registry {
        url: INDEX_URL.into(),
        quarantine_url: QUARANTINE_URL.into(),
        ..Registry::default()
    }
}

pub fn linux() -> Platform {
    Platform {
        key: Some("linux-x86_64".into()),
        npx: true,
        uvx: true,
    }
}

/// The index with these entries.
pub fn index(agents: Vec<Value>) -> Value {
    json!({ "version": "1.0.0", "agents": agents })
}

pub fn npx_agent(id: &str, name: &str, version: &str, package: &str) -> Value {
    json!({
        "id": id, "name": name, "version": version, "description": "d",
        "distribution": { "npx": { "package": package } }
    })
}

pub fn binary_agent(id: &str, version: &str, key: &str, archive: &str, cmd: &str) -> Value {
    json!({
        "id": id, "name": id, "version": version,
        "distribution": { "binary": { key: { "archive": archive, "cmd": cmd } } }
    })
}

/// The count of files under `dir`, `0` when it does not exist.
pub fn files_under(dir: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .filter_map(Result::ok)
        .map(|entry| {
            let path = entry.path();
            if path.is_dir() { files_under(&path) } else { 1 }
        })
        .sum()
}

// Archive builders.

pub fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
    use std::io::Write;
    let mut out = io::Cursor::new(Vec::new());
    let mut writer = zip::ZipWriter::new(&mut out);
    let options = zip::write::SimpleFileOptions::default();
    for (name, data) in files {
        writer.start_file(*name, options).unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap();
    out.into_inner()
}

/// A tar archive. The path goes into the header as it is, also with `..`.
pub fn tar_of(entries: &[(&str, tar::EntryType, &[u8], &str)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (path, kind, data, link) in entries {
        let mut header = tar::Header::new_gnu();
        {
            let name = &mut header.as_gnu_mut().unwrap().name;
            name[..path.len()].copy_from_slice(path.as_bytes());
        }
        header.set_entry_type(*kind);
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        if !link.is_empty() {
            header.set_link_name(link).unwrap();
        }
        header.set_cksum();
        out.extend_from_slice(header.as_bytes());
        out.extend_from_slice(data);
        let padding = (512 - data.len() % 512) % 512;
        out.extend(std::iter::repeat_n(0u8, padding));
    }
    out.extend(std::iter::repeat_n(0u8, 1024));
    out
}

pub fn file_entry<'a>(
    path: &'a str,
    data: &'a [u8],
) -> (&'a str, tar::EntryType, &'a [u8], &'a str) {
    (path, tar::EntryType::Regular, data, "")
}

pub fn gzip(data: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

pub fn bzip2(data: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut encoder = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::fast());
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}
