//! The install of a binary registry agent: download, checksum, safe
//! extraction and the rename of a complete directory.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use lott_core::catalog::{InstallEvent, InstallRequest};
use sha2::{Digest, Sha256};

use crate::files::Dirs;
use crate::http::{HttpRequest, Transport, get_following};
use crate::registry_index::{agent_dir, is_valid_id, is_valid_version, normalize_cmd};

/// The limits of an install.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The body limit of the archive: 500 MiB.
    pub download: u64,
    /// The limit of the extracted files in total: 2 GiB.
    pub extracted: u64,
    /// The time without a byte after which the download fails: 30 s.
    pub stall: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            download: 500 * 1024 * 1024,
            extracted: 2 * 1024 * 1024 * 1024,
            stall: Duration::from_secs(30),
        }
    }
}

/// How an install ended without success.
enum Failure {
    Cancelled,
    Failed(String),
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Failure::Failed(error.to_string())
    }
}

fn failed(cause: &str) -> Failure {
    Failure::Failed(cause.to_owned())
}

#[derive(Default)]
struct Shared {
    cancelled: bool,
    finished: bool,
    temp: Option<PathBuf>,
}

/// The cancel of one install. Each change of the disk takes its lock, so a
/// cancel never leaves a complete directory and never races with a write.
#[derive(Default)]
pub struct Cancel {
    shared: Mutex<Shared>,
}

impl Cancel {
    /// Stop the install and remove its temporary directory. It does not wait
    /// for the network. After it returns, no file of the download stays,
    /// unless the install already finished.
    pub fn cancel(&self) {
        let mut shared = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        if shared.finished {
            return;
        }
        shared.cancelled = true;
        if let Some(temp) = shared.temp.take() {
            let _ = fs::remove_dir_all(temp);
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .cancelled
    }

    /// Run `change` with the lock, unless the user cancelled.
    fn guard<T>(
        &self,
        change: impl FnOnce(&mut Shared) -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        let mut shared = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        if shared.cancelled {
            return Err(Failure::Cancelled);
        }
        change(&mut shared)
    }
}

/// Run the install and send each step to `events`. It ends with `Done`,
/// `Failed` or `Cancelled`.
pub(crate) fn run(
    transport: &Arc<dyn Transport>,
    dirs: &Dirs,
    request: &InstallRequest,
    events: &dyn Fn(InstallEvent),
    cancel: &Cancel,
    limits: &Limits,
) {
    let result = install(transport, dirs, request, events, cancel, limits);
    if result.is_err() {
        let mut shared = cancel.shared.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(temp) = shared.temp.take() {
            let _ = fs::remove_dir_all(temp);
        }
        // An empty directory of the agent is not a file of the install.
        let _ = fs::remove_dir(agent_dir(dirs, &request.id));
    }
    events(match result {
        Ok(()) => InstallEvent::Done,
        Err(Failure::Cancelled) => InstallEvent::Cancelled,
        Err(Failure::Failed(cause)) => InstallEvent::Failed { cause },
    });
}

fn private_dir(path: &Path) -> io::Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

enum Chunk {
    Data(Vec<u8>),
    Error(String),
}

fn install(
    transport: &Arc<dyn Transport>,
    dirs: &Dirs,
    request: &InstallRequest,
    events: &dyn Fn(InstallEvent),
    cancel: &Cancel,
    limits: &Limits,
) -> Result<(), Failure> {
    if !is_valid_id(&request.id) || !is_valid_version(&request.version) {
        return Err(failed("unsafe archive"));
    }
    let cmd = normalize_cmd(&request.cmd).ok_or_else(|| failed("unsafe cmd"))?;
    let agent = agent_dir(dirs, &request.id);
    let temp = cancel.guard(|shared| {
        private_dir(&agent)?;
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let temp = agent.join(format!(".tmp-{}-{unique}", std::process::id()));
        private_dir(&temp)?;
        shared.temp = Some(temp.clone());
        Ok(temp)
    })?;

    // Download.
    // The connection and the response head count for the no-byte limit too.
    let (head_sender, head_receiver) = mpsc::channel();
    {
        let transport = Arc::clone(transport);
        let archive = request.archive.clone();
        thread::spawn(move || {
            let head = get_following(
                transport.as_ref(),
                HttpRequest {
                    url: archive,
                    if_none_match: None,
                    total_timeout: None,
                },
            );
            let _ = head_sender.send(head);
        });
    }
    let started = Instant::now();
    let response = loop {
        if cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        match head_receiver.recv_timeout(limits.stall.min(Duration::from_millis(50))) {
            Ok(head) => {
                break head
                    .map_err(|error| Failure::Failed(format!("download failed: {error}")))?;
            }
            Err(RecvTimeoutError::Timeout) => {
                if started.elapsed() >= limits.stall {
                    return Err(failed("download stopped"));
                }
            }
            Err(RecvTimeoutError::Disconnected) => return Err(failed("download stopped")),
        }
    };
    if response.status != 200 {
        return Err(Failure::Failed(format!(
            "download failed: status {}",
            response.status
        )));
    }
    let too_large = || failed("archive is larger than 500 MiB");
    if response.content_length.is_some_and(|n| n > limits.download) {
        return Err(too_large());
    }
    let total = response.content_length;
    let download = temp.join("download");
    let mut file = cancel.guard(|_| {
        Ok(OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&download)?)
    })?;
    let (sender, receiver) = mpsc::sync_channel::<Chunk>(2);
    let mut body = response.body;
    thread::spawn(move || {
        let mut buffer = vec![0u8; 64 * 1024];
        loop {
            match body.read(&mut buffer) {
                Ok(0) => return,
                Ok(n) => {
                    if sender.send(Chunk::Data(buffer[..n].to_vec())).is_err() {
                        return;
                    }
                }
                Err(error) => {
                    let _ = sender.send(Chunk::Error(error.to_string()));
                    return;
                }
            }
        }
    });
    let mut hasher = Sha256::new();
    let mut received = 0u64;
    let mut last = Instant::now();
    let poll = limits.stall.min(Duration::from_millis(50));
    events(InstallEvent::Downloading { received, total });
    loop {
        if cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        match receiver.recv_timeout(poll) {
            Ok(Chunk::Data(data)) => {
                last = Instant::now();
                received += data.len() as u64;
                if received > limits.download {
                    return Err(too_large());
                }
                hasher.update(&data);
                file.write_all(&data)?;
                events(InstallEvent::Downloading { received, total });
            }
            Ok(Chunk::Error(cause)) => {
                return Err(Failure::Failed(format!("download failed: {cause}")));
            }
            Err(RecvTimeoutError::Timeout) => {
                if last.elapsed() >= limits.stall {
                    return Err(failed("download stopped"));
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    file.flush()?;
    drop(file);
    events(InstallEvent::Installing);

    // Checksum.
    if let Some(wanted) = &request.sha256 {
        let actual = hex(&hasher.finalize());
        if !actual.eq_ignore_ascii_case(wanted.trim()) {
            return Err(Failure::Failed(format!(
                "Checksum mismatch for {}",
                request.id
            )));
        }
    }

    // Extraction.
    let out = temp.join("out");
    cancel.guard(|_| Ok(private_dir(&out)?))?;
    let path = request
        .archive
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if path.ends_with(".zip") {
        extract_zip(&download, &out, cancel, limits.extracted)?;
    } else if path.ends_with(".tar.gz") || path.ends_with(".tgz") {
        let reader = flate2::read::GzDecoder::new(File::open(&download)?);
        extract_tar(reader, &out, cancel, limits.extracted)?;
    } else if path.ends_with(".tar.bz2") || path.ends_with(".tbz2") {
        let reader = bzip2::read::BzDecoder::new(File::open(&download)?);
        extract_tar(reader, &out, cancel, limits.extracted)?;
    } else {
        cancel.guard(|_| {
            let dest = out.join(&cmd);
            if let Some(parent) = dest.parent() {
                private_dir(parent)?;
            }
            Ok(fs::rename(&download, dest)?)
        })?;
    }

    // The program.
    cancel.guard(|_| {
        let program = out.join(&cmd);
        if !program.is_file() {
            return Err(Failure::Failed(format!("cmd not found: {}", request.cmd)));
        }
        let mode = fs::metadata(&program)?.permissions().mode();
        fs::set_permissions(&program, fs::Permissions::from_mode(mode | 0o755))?;
        Ok(())
    })?;

    // The directory is complete.
    cancel.guard(|shared| {
        fs::rename(&out, agent.join(&request.version))?;
        let _ = fs::remove_dir_all(&temp);
        shared.temp = None;
        shared.finished = true;
        Ok(())
    })
}

/// The path without `.` parts, or an error for an absolute path and a `..`
/// part.
fn safe_relative(path: &Path) -> Result<PathBuf, Failure> {
    let mut clean = PathBuf::new();
    for part in path.components() {
        match part {
            Component::Normal(name) => clean.push(name),
            Component::CurDir => {}
            _ => return Err(failed("unsafe archive")),
        }
    }
    Ok(clean)
}

/// Whether a link at `rel` can point to `target` without leaving the root.
fn link_stays_inside(start_depth: usize, target: &Path) -> bool {
    let mut depth = start_depth;
    for part in target.components() {
        match part {
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
            Component::ParentDir => {
                if depth == 0 {
                    return false;
                }
                depth -= 1;
            }
            _ => return false,
        }
    }
    true
}

fn ensure_inside(root: &Path, dir: &Path) -> Result<(), Failure> {
    if dir.canonicalize()?.starts_with(root.canonicalize()?) {
        Ok(())
    } else {
        Err(failed("unsafe archive"))
    }
}

fn make_parent(root: &Path, dest: &Path) -> Result<(), Failure> {
    if let Some(parent) = dest.parent() {
        private_dir(parent)?;
        ensure_inside(root, parent)?;
    }
    Ok(())
}

fn too_large_archive() -> Failure {
    failed("archive is too large")
}

fn write_file(
    root: &Path,
    rel: &Path,
    reader: &mut dyn Read,
    mode: u32,
    total: &mut u64,
    limit: u64,
) -> Result<(), Failure> {
    let dest = root.join(rel);
    make_parent(root, &dest)?;
    if dest
        .symlink_metadata()
        .is_ok_and(|meta| meta.file_type().is_symlink())
    {
        fs::remove_file(&dest)?;
    }
    let mut out = File::create(&dest)?;
    let remaining = limit.saturating_sub(*total);
    let written = io::copy(&mut reader.take(remaining + 1), &mut out)?;
    *total += written;
    if *total > limit {
        return Err(too_large_archive());
    }
    fs::set_permissions(&dest, fs::Permissions::from_mode((mode & 0o777) | 0o600))?;
    Ok(())
}

/// Whether the link at `link` resolves to a path inside `root`, with each
/// link on the way resolved in the files as they are now. A target that does
/// not exist yet counts as a plain name.
fn resolves_inside(root: &Path, link: &Path) -> bool {
    let Some(parent) = link.parent().and_then(|p| p.canonicalize().ok()) else {
        return false;
    };
    if !parent.starts_with(root) {
        return false;
    }
    let Ok(first) = fs::read_link(link) else {
        return false;
    };
    let mut current = parent;
    let mut pending: std::collections::VecDeque<std::ffi::OsString> =
        std::collections::VecDeque::new();
    let push = |path: &Path, pending: &mut std::collections::VecDeque<std::ffi::OsString>| {
        let mut parts = Vec::new();
        for part in path.components() {
            match part {
                Component::Normal(name) => parts.push(name.to_owned()),
                Component::CurDir => {}
                Component::ParentDir => parts.push("..".into()),
                _ => return false,
            }
        }
        for part in parts.into_iter().rev() {
            pending.push_front(part);
        }
        true
    };
    if !push(&first, &mut pending) {
        return false;
    }
    let mut hops = 0;
    while let Some(part) = pending.pop_front() {
        if part == ".." {
            if current == root {
                return false;
            }
            current.pop();
            continue;
        }
        let candidate = current.join(&part);
        match candidate.symlink_metadata() {
            Ok(meta) if meta.file_type().is_symlink() => {
                hops += 1;
                let Ok(target) = fs::read_link(&candidate) else {
                    return false;
                };
                if hops > 40 || !push(&target, &mut pending) {
                    return false;
                }
            }
            _ => current = candidate,
        }
    }
    true
}

/// Check each link under `dir` with [`resolves_inside`].
fn links_stay_inside(root: &Path, dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return true;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_symlink() {
            if !resolves_inside(root, &path) {
                return false;
            }
        } else if kind.is_dir() && !links_stay_inside(root, &path) {
            return false;
        }
    }
    true
}

fn make_symlink(root: &Path, rel: &Path, target: &Path) -> Result<(), Failure> {
    let depth = rel.parent().map_or(0, |p| p.components().count());
    if !link_stays_inside(depth, target) {
        return Err(failed("unsafe archive"));
    }
    let dest = root.join(rel);
    make_parent(root, &dest)?;
    let _ = fs::remove_file(&dest);
    std::os::unix::fs::symlink(target, dest)?;
    // A new link can change where an older link leads.
    let canonical = root.canonicalize()?;
    if links_stay_inside(&canonical, root) {
        Ok(())
    } else {
        Err(failed("unsafe archive"))
    }
}

fn extract_tar<R: Read>(
    reader: R,
    root: &Path,
    cancel: &Cancel,
    limit: u64,
) -> Result<(), Failure> {
    let mut archive = tar::Archive::new(reader);
    let mut total = 0u64;
    for entry in archive.entries()? {
        let mut entry = entry?;
        let rel = safe_relative(&entry.path()?)?;
        let kind = entry.header().entry_type();
        let mode = entry.header().mode().unwrap_or(0o644);
        if rel.as_os_str().is_empty() {
            continue;
        }
        if kind.is_dir() {
            cancel.guard(|_| {
                let dir = root.join(&rel);
                private_dir(&dir)?;
                ensure_inside(root, &dir)
            })?;
        } else if kind.is_file() {
            cancel.guard(|_| write_file(root, &rel, &mut entry, mode, &mut total, limit))?;
        } else if kind.is_symlink() {
            let target = entry
                .link_name()?
                .ok_or_else(|| failed("unsafe archive"))?
                .into_owned();
            cancel.guard(|_| make_symlink(root, &rel, &target))?;
        } else if kind.is_hard_link() {
            let target =
                safe_relative(&entry.link_name()?.ok_or_else(|| failed("unsafe archive"))?)?;
            cancel.guard(|_| {
                let source = root.join(target);
                let dest = root.join(&rel);
                make_parent(root, &dest)?;
                ensure_inside(root, source.parent().unwrap_or(root))?;
                if source.is_file() {
                    let _ = fs::remove_file(&dest);
                    fs::hard_link(source, dest)?;
                }
                Ok(())
            })?;
        }
    }
    Ok(())
}

fn extract_zip(file: &Path, root: &Path, cancel: &Cancel, limit: u64) -> Result<(), Failure> {
    let mut archive = zip::ZipArchive::new(File::open(file)?)
        .map_err(|error| Failure::Failed(format!("archive is not valid: {error}")))?;
    let mut total = 0u64;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| Failure::Failed(format!("archive is not valid: {error}")))?;
        let name = entry
            .name()
            .map_err(|error| Failure::Failed(format!("archive is not valid: {error}")))?
            .replace('\\', "/");
        let rel = safe_relative(Path::new(&name))?;
        let mode = entry.unix_mode().unwrap_or(0o644);
        if rel.as_os_str().is_empty() {
            continue;
        }
        if entry.is_dir() {
            cancel.guard(|_| {
                let dir = root.join(&rel);
                private_dir(&dir)?;
                ensure_inside(root, &dir)
            })?;
        } else if entry.is_symlink() {
            let mut target = String::new();
            (&mut entry).take(4096).read_to_string(&mut target)?;
            cancel.guard(|_| make_symlink(root, &rel, Path::new(&target)))?;
        } else if entry.is_file() {
            cancel.guard(|_| write_file(root, &rel, &mut entry, mode, &mut total, limit))?;
        }
    }
    Ok(())
}
