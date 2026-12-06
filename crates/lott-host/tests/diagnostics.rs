//! File and reload rules of the `diagnostics` capability in `lott-host`.

use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lott_core::diagnostics::{ClockTime, Direction, EntryKind, WireItem, WireTap};
use lott_core::settings::Overrides;
use lott_host::{Config, Environment, LogFile, SharedLogFile};
use serde_json::{Value, json};

/// 2026-12-06T12:03:04.123Z in Unix epoch time.
fn dec_6_2026_12_03_04_123_utc() -> SystemTime {
    // 2026-12-06 is 20793 days after 1970-01-01.
    // 20793 * 86400 + 12 * 3600 + 3 * 60 + 4 = 1_796_558_584.
    UNIX_EPOCH + Duration::new(1_796_558_584, 123_000_000)
}

fn wire_request(time: SystemTime, text: String) -> WireItem {
    WireItem::Message {
        time,
        local_time: ClockTime::from_utc(time),
        direction: Direction::Send,
        kind: EntryKind::Request,
        method: Some("session/prompt".into()),
        session_update: None,
        request_id: Some("7".into()),
        size: text.len(),
        text,
        ignored: None,
    }
}

struct FailingWriter;

impl Write for FailingWriter {
    fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
        Err(io::Error::other("disk full"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Err(io::Error::other("disk full"))
    }
}

// Scenario: diagnostics > Log file > Time format
#[test]
fn log_file_writes_rfc3339_utc_time_with_milliseconds() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("acp.jsonl");
    let (mut log, fault) = LogFile::open(dir.path(), None, Some(&path), false);
    assert_eq!(fault, None);

    let time = dec_6_2026_12_03_04_123_utc();
    let msg = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}).to_string();
    assert_eq!(log.write_item(&wire_request(time, msg)), None);

    let text = std::fs::read_to_string(&path).unwrap();
    let line: Value = serde_json::from_str(text.trim()).unwrap();
    assert_eq!(line["time"], "2026-12-06T12:03:04.123Z");
    assert_eq!(line["dir"], "send");
    assert_eq!(line["message"]["method"], "initialize");
}

// Scenario: diagnostics > Log file > Large message in the file
#[test]
fn log_file_writes_full_2_mib_message_without_truncation() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("acp.jsonl");
    let (mut log, fault) = LogFile::open(dir.path(), None, Some(&path), false);
    assert_eq!(fault, None);

    let total = 2 * 1024 * 1024;
    let prefix = r#"{"jsonrpc":"2.0","id":7,"method":"session/prompt","params":{"data":""#;
    let suffix = r#""}}"#;
    let padding = "Z".repeat(total - prefix.len() - suffix.len());
    let full = format!("{prefix}{padding}{suffix}");
    assert_eq!(full.len(), total);

    assert_eq!(
        log.write_item(&wire_request(dec_6_2026_12_03_04_123_utc(), full.clone())),
        None
    );

    let written = std::fs::read_to_string(&path).unwrap();
    let parsed: Value = serde_json::from_str(written.trim()).unwrap();
    assert_eq!(
        parsed["message"]["params"]["data"].as_str().unwrap().len(),
        padding.len()
    );
    assert_eq!(parsed["message"].to_string().len(), total);
}

#[test]
fn write_fault_stops_writes_and_reports_one_note() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("acp.jsonl");
    let mut log = LogFile::with_writer(
        dir.path(),
        None,
        path.clone(),
        Box::new(FailingWriter),
        false,
    );

    let item = wire_request(
        dec_6_2026_12_03_04_123_utc(),
        json!({"jsonrpc": "2.0", "method": "session/update"}).to_string(),
    );
    let first_fault = log.write_item(&item);
    assert!(
        first_fault.as_deref().is_some_and(
            |n| n.starts_with(&format!("Cannot write the log file {}:", path.display()))
        ),
        "first fault: {first_fault:?}"
    );

    // Next 10 notifications produce no additional fault notes.
    for _ in 0..10 {
        assert_eq!(log.write_item(&item), None);
    }
}

// Scenario: diagnostics > Log file at a reload > New path at a reload
#[test]
fn config_reload_switches_log_file_path_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("config.toml");
    let a = dir.path().join("a.jsonl");
    let b = dir.path().join("b.jsonl");

    std::fs::write(&config_path, format!("[log]\nfile = {:?}\n", a)).unwrap();
    let loaded = Config::load(
        Some(&config_path),
        Overrides::default(),
        &Environment::default(),
    )
    .expect("config loads");
    let mut config = loaded.config;

    let (shared, fault) = SharedLogFile::open(
        dir.path(),
        None,
        config.settings().log.file.as_deref(),
        false,
    );
    assert_eq!(fault, None);

    let first_msg = json!({"jsonrpc": "2.0", "id": 1, "method": "first"}).to_string();
    assert_eq!(
        shared.record(&wire_request(dec_6_2026_12_03_04_123_utc(), first_msg)),
        None
    );

    // Update config to point to b.jsonl and reload.
    std::fs::write(&config_path, format!("[log]\nfile = {:?}\n", b)).unwrap();
    let _ = config.reload();
    assert_eq!(shared.reload(config.settings().log.file.as_deref()), None);

    let second_msg = json!({"jsonrpc": "2.0", "id": 2, "method": "second"}).to_string();
    assert_eq!(
        shared.record(&wire_request(dec_6_2026_12_03_04_123_utc(), second_msg)),
        None
    );

    let a_content = std::fs::read_to_string(&a).unwrap();
    let b_content = std::fs::read_to_string(&b).unwrap();
    assert!(a_content.contains("\"first\""), "{a_content}");
    assert!(!a_content.contains("\"second\""), "{a_content}");
    assert!(b_content.contains("\"second\""), "{b_content}");
    assert!(!b_content.contains("\"first\""), "{b_content}");
}

#[test]
fn reload_stops_writes_when_removed_reopens_after_fault_and_respects_cli_log() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    std::fs::create_dir(&home).unwrap();

    // Relative and ~/ path resolution + 0600 mode.
    let (mut rel_log, fault) = LogFile::open(
        dir.path(),
        Some(&home),
        Some(&PathBuf::from("rel.jsonl")),
        false,
    );
    assert_eq!(fault, None);
    let mode = std::fs::metadata(dir.path().join("rel.jsonl"))
        .unwrap()
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o600);

    // Removing log.file stops writes.
    assert_eq!(rel_log.reload(None), None);
    let msg = json!({"jsonrpc": "2.0", "id": 1, "method": "after_remove"}).to_string();
    assert_eq!(
        rel_log.write_item(&wire_request(dec_6_2026_12_03_04_123_utc(), msg.clone())),
        None
    );
    assert!(
        std::fs::read_to_string(dir.path().join("rel.jsonl"))
            .unwrap()
            .is_empty()
    );

    // ~/ expands to HOME.
    assert_eq!(rel_log.reload(Some(&PathBuf::from("~/home.jsonl"))), None);
    assert_eq!(
        rel_log.write_item(&wire_request(dec_6_2026_12_03_04_123_utc(), msg.clone())),
        None
    );
    assert!(home.join("home.jsonl").exists());

    // After a fault (missing directory), reload reopens once the directory exists.
    let missing_dir = dir.path().join("later");
    let later_file = missing_dir.join("acp.jsonl");
    let (mut faulted, fault) = LogFile::open(dir.path(), Some(&home), Some(&later_file), false);
    assert!(fault.is_some());
    assert!(!missing_dir.exists(), "must not create parent directory");

    std::fs::create_dir(&missing_dir).unwrap();
    assert_eq!(faulted.reload(Some(&later_file)), None);
    assert_eq!(
        faulted.write_item(&wire_request(dec_6_2026_12_03_04_123_utc(), msg.clone())),
        None
    );
    assert!(
        std::fs::read_to_string(&later_file)
            .unwrap()
            .contains("after_remove")
    );

    // `--log` (`cli_fixed = true`) keeps its file across reload.
    let cli_file = dir.path().join("cli.jsonl");
    let other_file = dir.path().join("other.jsonl");
    let (mut cli_log, fault) = LogFile::open(dir.path(), Some(&home), Some(&cli_file), true);
    assert_eq!(fault, None);
    assert_eq!(cli_log.reload(Some(&other_file)), None);
    assert_eq!(
        cli_log.write_item(&wire_request(dec_6_2026_12_03_04_123_utc(), msg)),
        None
    );
    assert!(
        std::fs::read_to_string(&cli_file)
            .unwrap()
            .contains("after_remove")
    );
    assert!(!other_file.exists());
}
