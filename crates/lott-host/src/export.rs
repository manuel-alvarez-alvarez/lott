//! The write of the export text of a transcript to a file. The capability
//! `transcript` owns the rules.

use std::fs::OpenOptions;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use jiff::civil::DateTime;
use lott_core::ExportRequest;

/// The name of the file that `/export` writes with no path: `lott-<ID>-<YYYYMMDD-HHMMSS>.md`.
/// `<ID>` is the first 8 characters of the session ID, and each character that
/// is not an ASCII letter, a digit, `-` or `_` becomes `_`.
fn default_name(session_id: &str, time: DateTime) -> String {
    let id: String = session_id
        .chars()
        .take(8)
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!(
        "lott-{id}-{:04}{:02}{:02}-{:02}{:02}{:02}.md",
        time.year(),
        time.month(),
        time.day(),
        time.hour(),
        time.minute(),
        time.second()
    )
}

/// The path to write: a relative path starts at the directory of the run, and
/// `~/` starts at the home directory.
fn resolve(path: &str, directory: &Path, home: Option<&Path>) -> PathBuf {
    if let (Some(rest), Some(home)) = (path.strip_prefix("~/"), home) {
        return home.join(rest);
    }
    directory.join(path)
}

/// Write the export text of `request` to its file, with `time` as the local
/// time of the write. Never write over a file. Return the footer message.
pub fn write_export_at(request: &ExportRequest, time: DateTime) -> String {
    let shown = request
        .path
        .clone()
        .unwrap_or_else(|| default_name(&request.session_id, time));
    let path = resolve(&shown, &request.directory, request.home.as_deref());
    let opened = OpenOptions::new().write(true).create_new(true).open(&path);
    match opened {
        Ok(mut file) => match file.write_all(request.text.as_bytes()) {
            Ok(()) => format!("Wrote {shown}"),
            Err(error) => format!("Cannot write {shown}: {error}"),
        },
        Err(error) if error.kind() == ErrorKind::AlreadyExists => "File exists".to_owned(),
        Err(error) => format!("Cannot write {shown}: {error}"),
    }
}

/// Write the export text at the local time of now.
pub fn write_export(request: &ExportRequest) -> String {
    write_export_at(
        request,
        jiff::Timestamp::now()
            .to_zoned_datetime(jiff::tz::TimeZone::system())
            .datetime(),
    )
}

/// The offset of the local time from UTC now, in seconds.
pub fn local_utc_offset() -> i32 {
    jiff::tz::TimeZone::system()
        .to_offset(jiff::Timestamp::now())
        .seconds()
}
