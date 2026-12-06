//! The install of a binary registry agent: download, checksum, formats, safe
//! extraction and the complete install. A fake client replaces the network.

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::Mutex;
use std::sync::mpsc;
use std::time::Duration;

use common::*;
use lott_core::catalog::{CatalogPort, InstallEvent, InstallRequest};
use lott_host::{Cancel, HttpError, Limits, normalize_cmd};

const ARCHIVE: &str = "https://cdn.example/v1/agent.tar.gz";
/// The SHA-256 of the bytes `hello`.
const HELLO_SHA: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";

fn request(archive: &str, cmd: &str, sha256: Option<&str>) -> InstallRequest {
    InstallRequest {
        id: "amp-acp".into(),
        name: "Amp".into(),
        version: "0.13.0".into(),
        archive: archive.into(),
        sha256: sha256.map(str::to_owned),
        cmd: cmd.into(),
    }
}

/// Run the install to its end. Return the events.
fn install(setup: &Setup, request: &InstallRequest, limits: Limits) -> Vec<InstallEvent> {
    let events = Mutex::new(Vec::new());
    setup.catalog(linux()).with_limits(limits).install_blocking(
        request,
        &|event| events.lock().unwrap().push(event),
        &Cancel::default(),
    );
    events.into_inner().unwrap()
}

fn outcome(events: &[InstallEvent]) -> &InstallEvent {
    events.last().expect("the install sent an event")
}

fn failed(cause: &str) -> InstallEvent {
    InstallEvent::Failed {
        cause: cause.to_owned(),
    }
}

fn agents(setup: &Setup) -> std::path::PathBuf {
    setup.cache().join("agents")
}

fn tar_gz(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let entries: Vec<_> = entries.iter().map(|(p, d)| file_entry(p, d)).collect();
    gzip(&tar_of(&entries))
}

// Scenario: agent-catalog > Archive download > Archive that is too large
#[test]
fn archive_over_the_limit_fails_and_leaves_no_file() {
    let setup = Setup::new();
    setup.fake.route(ARCHIVE, |_| {
        Ok(lott_host::HttpResponse {
            status: 200,
            etag: None,
            location: None,
            content_length: None,
            body: Box::new(std::io::Read::take(std::io::repeat(7), 5000)),
        })
    });
    let limits = Limits {
        download: 1000,
        ..Limits::default()
    };

    let events = install(&setup, &request(ARCHIVE, "./agent", None), limits);

    assert_eq!(outcome(&events), &failed("archive is larger than 500 MiB"));
    assert_eq!(files_under(&agents(&setup)), 0);
}

// Scenario: agent-catalog > Archive download > Connection that stops
#[test]
fn download_with_no_byte_for_the_stall_time_fails() {
    let setup = Setup::new();
    let (body, _release) = Stalling::new(vec![1u8; 1024]);
    let body = Mutex::new(Some(body));
    setup.fake.route(ARCHIVE, move |_| {
        Ok(lott_host::HttpResponse {
            status: 200,
            etag: None,
            location: None,
            content_length: None,
            body: Box::new(body.lock().unwrap().take().unwrap()),
        })
    });
    let limits = Limits {
        stall: Duration::from_millis(200),
        ..Limits::default()
    };

    let events = install(&setup, &request(ARCHIVE, "./agent", None), limits);

    assert_eq!(outcome(&events), &failed("download stopped"));
    assert_eq!(files_under(&agents(&setup)), 0);
}

// Scenario: agent-catalog > Download progress > Server gives a length
#[test]
fn progress_events_carry_the_received_bytes_and_the_length() {
    let setup = Setup::new();
    setup
        .fake
        .serve(ARCHIVE, 200, None, &tar_gz(&[("agent", b"x")]));
    let length = tar_gz(&[("agent", b"x")]).len() as u64;

    let events = install(
        &setup,
        &request(ARCHIVE, "./agent", None),
        Limits::default(),
    );

    assert!(events.contains(&InstallEvent::Downloading {
        received: length,
        total: Some(length)
    }));
    let installing = events
        .iter()
        .position(|e| *e == InstallEvent::Installing)
        .unwrap();
    assert_eq!(installing, events.len() - 2);
    assert_eq!(outcome(&events), &InstallEvent::Done);
}

// Scenario: agent-catalog > Download progress > Server gives no length
#[test]
fn progress_without_a_length_has_no_total() {
    let setup = Setup::new();
    let url = "https://cdn.example/v1/agent";
    setup.fake.route(url, |_| {
        Ok(lott_host::HttpResponse {
            status: 200,
            etag: None,
            location: None,
            content_length: None,
            body: Box::new(std::io::Cursor::new(b"hello".to_vec())),
        })
    });

    let events = install(&setup, &request(url, "agent", None), Limits::default());

    assert!(events.contains(&InstallEvent::Downloading {
        received: 5,
        total: None
    }));
    assert!(
        events
            .iter()
            .all(|e| !matches!(e, InstallEvent::Downloading { total: Some(_), .. }))
    );
}

// Scenario: agent-catalog > Network rules > Redirect to plain HTTP
#[test]
fn redirect_to_plain_http_fails_without_a_request_to_it() {
    let setup = Setup::new();
    setup.fake.route(ARCHIVE, |_| {
        Ok(response(
            302,
            None,
            Some("http://cdn.example/a.tar.gz".into()),
            vec![],
        ))
    });

    let events = install(
        &setup,
        &request(ARCHIVE, "./agent", None),
        Limits::default(),
    );

    assert!(matches!(outcome(&events), InstallEvent::Failed { .. }));
    assert!(
        setup
            .fake
            .requests_to("http://cdn.example/a.tar.gz")
            .is_empty()
    );
    assert_eq!(files_under(&agents(&setup)), 0);
}

#[test]
fn more_than_ten_redirects_fail_and_ten_work() {
    for (hops, ok) in [(10, true), (11, false)] {
        let setup = Setup::new();
        for i in 0..=hops {
            let url = if i == 0 {
                "https://cdn.example/agent.tar.gz".to_owned()
            } else {
                format!("https://cdn.example/hop{i}")
            };
            if i == hops {
                setup
                    .fake
                    .serve(&url, 200, None, &tar_gz(&[("agent", b"x")]));
            } else {
                let next = format!("https://cdn.example/hop{}", i + 1);
                setup.fake.route(&url, move |_| {
                    Ok(response(302, None, Some(next.clone()), vec![]))
                });
            }
        }
        let events = install(
            &setup,
            &request("https://cdn.example/agent.tar.gz", "agent", None),
            Limits::default(),
        );
        // The archive format comes from the first address.
        assert_eq!(
            matches!(outcome(&events), InstallEvent::Done),
            ok,
            "{hops} redirects: {events:?}"
        );
    }
}

// Scenario: agent-catalog > Checksum > Wrong checksum
#[test]
fn wrong_checksum_fails_and_deletes_the_download() {
    let setup = Setup::new();
    let url = "https://cdn.example/v1/agent-linux-x86_64";
    setup.fake.serve(url, 200, None, b"hello");

    let events = install(
        &setup,
        &request(url, "./agent", Some(&"0".repeat(64))),
        Limits::default(),
    );

    assert_eq!(outcome(&events), &failed("Checksum mismatch for amp-acp"));
    assert_eq!(files_under(&agents(&setup)), 0);
}

// Scenario: agent-catalog > Checksum > Checksum in upper case
#[test]
fn checksum_in_upper_case_matches() {
    let setup = Setup::new();
    let url = "https://cdn.example/v1/agent-linux-x86_64";
    setup.fake.serve(url, 200, None, b"hello");

    let events = install(
        &setup,
        &request(url, "./agent", Some(&HELLO_SHA.to_uppercase())),
        Limits::default(),
    );

    assert_eq!(outcome(&events), &InstallEvent::Done);
}

// Scenario: agent-catalog > Checksum > No checksum
#[test]
fn no_checksum_installs_without_the_check() {
    let setup = Setup::new();
    let url = "https://cdn.example/v1/agent-linux-x86_64";
    setup.fake.serve(url, 200, None, b"hello");

    let events = install(&setup, &request(url, "./agent", None), Limits::default());

    assert_eq!(outcome(&events), &InstallEvent::Done);
}

// Scenario: agent-catalog > Archive format > Archive format table
#[test]
fn archive_format_comes_from_the_end_of_the_path() {
    let inner = tar_of(&[file_entry("bin/agent", b"x")]);
    let zip = zip_of(&[("bin/agent", b"x")]);
    let table: Vec<(&str, Vec<u8>, bool)> = vec![
        ("/v1/agent.zip", zip.clone(), true),
        ("/v1/agent.tar.gz", gzip(&inner), true),
        ("/v1/agent.tgz", gzip(&inner), true),
        ("/v1/agent.tar.bz2", bzip2(&inner), true),
        ("/v1/agent.tbz2", bzip2(&inner), true),
        // A raw binary: the download is the program.
        ("/v1/agent-linux-x86_64", b"RAW".to_vec(), false),
        ("/v1/agent.tar.xz", b"RAW".to_vec(), false),
        ("/dl?file=agent.zip", b"RAW".to_vec(), false),
    ];
    for (path, body, archive) in table {
        let setup = Setup::new();
        let url = format!("https://cdn.example{path}");
        setup.fake.serve(&url, 200, None, &body);
        let cmd = if archive { "./bin/agent" } else { "./agent" };

        let events = install(&setup, &request(&url, cmd, None), Limits::default());

        assert_eq!(outcome(&events), &InstallEvent::Done, "{path}: {events:?}");
        let program = setup
            .install_dir("amp-acp", "0.13.0")
            .join(cmd.trim_start_matches("./"));
        let expected: &[u8] = if archive { b"x" } else { b"RAW" };
        assert_eq!(fs::read(program).unwrap(), expected, "{path}");
    }
}

// Scenario: agent-catalog > Safe extraction > Entry with a parent part
#[test]
fn entry_with_a_parent_part_fails_and_writes_nothing_outside() {
    for archive in [
        gzip(&tar_of(&[file_entry("../../.bashrc", b"evil")])),
        gzip(&tar_of(&[file_entry("/etc/evil", b"evil")])),
    ] {
        let setup = Setup::new();
        setup.fake.serve(ARCHIVE, 200, None, &archive);

        let events = install(
            &setup,
            &request(ARCHIVE, "./agent", None),
            Limits::default(),
        );

        assert_eq!(outcome(&events), &failed("unsafe archive"));
        assert!(!setup.root.path().join(".bashrc").exists());
        assert!(!setup.cache().join(".bashrc").exists());
        assert_eq!(files_under(&agents(&setup)), 0);
    }
}

// Scenario: agent-catalog > Safe extraction > Entry with a parent part
#[test]
fn zip_entry_with_a_parent_part_fails() {
    let setup = Setup::new();
    let url = "https://cdn.example/v1/agent.zip";
    setup
        .fake
        .serve(url, 200, None, &zip_of(&[("../../.bashrc", b"evil")]));

    let events = install(&setup, &request(url, "./agent", None), Limits::default());

    assert_eq!(outcome(&events), &failed("unsafe archive"));
    assert!(!setup.root.path().join(".bashrc").exists());
}

// Scenario: agent-catalog > Safe extraction > Link that points outside
#[test]
fn symbolic_link_that_points_outside_fails() {
    for target in ["/usr/bin", "../../outside"] {
        let setup = Setup::new();
        let archive = gzip(&tar_of(&[("bin", tar::EntryType::Symlink, b"", target)]));
        setup.fake.serve(ARCHIVE, 200, None, &archive);

        let events = install(
            &setup,
            &request(ARCHIVE, "./agent", None),
            Limits::default(),
        );

        assert_eq!(outcome(&events), &failed("unsafe archive"), "{target}");
    }
}

#[test]
fn link_inside_the_directory_is_allowed_and_other_entry_types_are_skipped() {
    let setup = Setup::new();
    let archive = gzip(&tar_of(&[
        file_entry("real", b"x"),
        ("link", tar::EntryType::Symlink, b"", "real"),
        ("fifo", tar::EntryType::Fifo, b"", ""),
    ]));
    setup.fake.serve(ARCHIVE, 200, None, &archive);

    let events = install(&setup, &request(ARCHIVE, "./link", None), Limits::default());

    assert_eq!(outcome(&events), &InstallEvent::Done, "{events:?}");
    assert!(!setup.install_dir("amp-acp", "0.13.0").join("fifo").exists());
}

#[test]
fn extracted_files_over_the_limit_fail_with_archive_is_too_large() {
    let setup = Setup::new();
    setup
        .fake
        .serve(ARCHIVE, 200, None, &tar_gz(&[("agent", &vec![b'a'; 4000])]));
    let limits = Limits {
        extracted: 1000,
        ..Limits::default()
    };

    let events = install(&setup, &request(ARCHIVE, "./agent", None), limits);

    assert_eq!(outcome(&events), &failed("archive is too large"));
    assert_eq!(files_under(&agents(&setup)), 0);
}

// Scenario: agent-catalog > Program of a binary target > Command path table
#[test]
fn cmd_is_normalized_as_the_table_says() {
    assert_eq!(normalize_cmd("./amp-acp").as_deref(), Some("amp-acp"));
    assert_eq!(normalize_cmd("amp-acp").as_deref(), Some("amp-acp"));
    assert_eq!(
        normalize_cmd(".\\dist-package\\cursor-agent").as_deref(),
        Some("dist-package/cursor-agent")
    );
    assert_eq!(normalize_cmd("/usr/bin/env"), None);
    assert_eq!(normalize_cmd("./../x"), None);
}

// Scenario: agent-catalog > Program of a binary target > Command path table
#[test]
fn unsafe_cmd_fails_before_any_download() {
    for cmd in ["/usr/bin/env", "./../x"] {
        let setup = Setup::new();
        setup
            .fake
            .serve(ARCHIVE, 200, None, &tar_gz(&[("agent", b"x")]));

        let events = install(&setup, &request(ARCHIVE, cmd, None), Limits::default());

        assert_eq!(outcome(&events), &failed("unsafe cmd"), "{cmd}");
        assert!(setup.fake.requests().is_empty());
    }
}

// Scenario: agent-catalog > Program of a binary target > Command path table
#[test]
fn cmd_with_backslashes_finds_the_program_in_a_subdirectory() {
    let setup = Setup::new();
    setup.fake.serve(
        ARCHIVE,
        200,
        None,
        &tar_gz(&[("dist-package/cursor-agent", b"x")]),
    );

    let events = install(
        &setup,
        &request(ARCHIVE, "./dist-package\\cursor-agent", None),
        Limits::default(),
    );

    assert_eq!(outcome(&events), &InstallEvent::Done);
    assert!(
        setup
            .install_dir("amp-acp", "0.13.0")
            .join("dist-package/cursor-agent")
            .is_file()
    );
}

// Scenario: agent-catalog > Program of a binary target > Program is not in the archive
#[test]
fn cmd_that_the_archive_does_not_have_fails_with_the_cmd() {
    let setup = Setup::new();
    setup
        .fake
        .serve(ARCHIVE, 200, None, &tar_gz(&[("README", b"x")]));

    let events = install(
        &setup,
        &request(ARCHIVE, "./agent", None),
        Limits::default(),
    );

    assert_eq!(outcome(&events), &failed("cmd not found: ./agent"));
}

// Scenario: agent-catalog > Raw binary > Raw binary with a name
#[test]
fn raw_binary_is_stored_under_the_cmd_with_the_execute_permission() {
    let setup = Setup::new();
    let url = "https://example.com/v1/sigit-linux-x86_64";
    setup.fake.serve(url, 200, None, b"BIN");

    let events = install(&setup, &request(url, "./sigit", None), Limits::default());

    assert_eq!(outcome(&events), &InstallEvent::Done);
    let program = setup.install_dir("amp-acp", "0.13.0").join("sigit");
    assert_eq!(fs::read(&program).unwrap(), b"BIN");
    assert_ne!(
        fs::metadata(&program).unwrap().permissions().mode() & 0o111,
        0
    );
}

// Scenario: agent-catalog > Complete install or no install > Install that fails
#[test]
fn failed_install_leaves_no_version_directory_and_no_temporary_directory() {
    let setup = Setup::new();
    fs::create_dir_all(setup.install_dir("amp-acp", "0.12.0")).unwrap();
    setup.fake.serve(
        ARCHIVE,
        200,
        None,
        &gzip(&tar_of(&[file_entry("../x", b"evil")])),
    );

    let events = install(
        &setup,
        &request(ARCHIVE, "./agent", None),
        Limits::default(),
    );

    assert_eq!(outcome(&events), &failed("unsafe archive"));
    assert!(!setup.install_dir("amp-acp", "0.13.0").exists());
    let left: Vec<_> = fs::read_dir(agents(&setup).join("amp-acp"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(left, ["0.12.0"]);
}

#[test]
fn install_keeps_the_older_version_beside_the_new_one() {
    let setup = Setup::new();
    fs::create_dir_all(setup.install_dir("amp-acp", "0.12.0")).unwrap();
    setup
        .fake
        .serve(ARCHIVE, 200, None, &tar_gz(&[("agent", b"x")]));

    let events = install(
        &setup,
        &request(ARCHIVE, "./agent", None),
        Limits::default(),
    );

    assert_eq!(outcome(&events), &InstallEvent::Done);
    assert!(
        setup
            .install_dir("amp-acp", "0.13.0")
            .join("agent")
            .exists()
    );
    assert!(setup.install_dir("amp-acp", "0.12.0").exists());
}

// Scenario: agent-catalog > Download progress > Cancel a download
#[test]
fn cancel_removes_every_file_at_once_and_never_leaves_a_complete_directory() {
    let setup = Setup::new();
    let (body, release) = Stalling::new(vec![1u8; 100_000]);
    let body = Mutex::new(Some(body));
    setup.fake.route(ARCHIVE, move |_| {
        Ok(lott_host::HttpResponse {
            status: 200,
            etag: None,
            location: None,
            content_length: None,
            body: Box::new(body.lock().unwrap().take().unwrap()),
        })
    });
    let (sender, receiver) = mpsc::channel();
    let sender = Mutex::new(sender);
    let handle = setup.catalog(linux()).install(
        request(ARCHIVE, "./agent", None),
        Box::new(move |event| {
            let _ = sender.lock().unwrap().send(event);
        }),
    );
    // Wait for the first bytes.
    loop {
        match receiver.recv_timeout(Duration::from_secs(5)).unwrap() {
            InstallEvent::Downloading { received, .. } if received > 0 => break,
            _ => {}
        }
    }

    handle.cancel();

    // The files are gone when `cancel` returns, while the network still waits.
    assert_eq!(files_under(&agents(&setup)), 0);
    drop(release);
    let last = loop {
        match receiver.recv_timeout(Duration::from_secs(5)).unwrap() {
            InstallEvent::Downloading { .. } | InstallEvent::Installing => {}
            other => break other,
        }
    };
    assert_eq!(last, InstallEvent::Cancelled);
    assert!(!setup.install_dir("amp-acp", "0.13.0").exists());
    assert_eq!(files_under(&agents(&setup)), 0);
}

#[test]
fn connection_error_during_the_download_fails_the_install() {
    let setup = Setup::new();
    setup
        .fake
        .route(ARCHIVE, |_| Err(HttpError::Connect("refused".into())));

    let events = install(
        &setup,
        &request(ARCHIVE, "./agent", None),
        Limits::default(),
    );

    assert!(matches!(outcome(&events), InstallEvent::Failed { .. }));
}

// Scenario: agent-catalog > Safe extraction > Link that points outside
#[test]
fn links_that_reach_outside_through_other_links_fail_in_either_order() {
    let chains: [[(&str, &str); 2]; 2] = [
        [("a/x", ".."), ("a/y", "x/../outside")],
        [("a/y", "x/../outside"), ("a/x", "..")],
    ];
    for chain in chains {
        let setup = Setup::new();
        let entries: Vec<_> = chain
            .iter()
            .map(|(name, target)| (*name, tar::EntryType::Symlink, &b""[..], *target))
            .collect();
        setup
            .fake
            .serve(ARCHIVE, 200, None, &gzip(&tar_of(&entries)));

        let events = install(
            &setup,
            &request(ARCHIVE, "./agent", None),
            Limits::default(),
        );

        assert_eq!(outcome(&events), &failed("unsafe archive"), "{chain:?}");
        assert_eq!(files_under(&agents(&setup)), 0);
    }
}

#[test]
fn a_server_that_sends_no_response_head_fails_after_the_stall_time() {
    let setup = Setup::new();
    let (release, wait) = mpsc::channel::<()>();
    let wait = Mutex::new(wait);
    setup.fake.route(ARCHIVE, move |_| {
        let _ = wait.lock().unwrap().recv_timeout(Duration::from_secs(5));
        Err(HttpError::Timeout)
    });
    let limits = Limits {
        stall: Duration::from_millis(200),
        ..Limits::default()
    };

    let events = install(&setup, &request(ARCHIVE, "./agent", None), limits);

    assert_eq!(outcome(&events), &failed("download stopped"));
    assert_eq!(files_under(&agents(&setup)), 0);
    drop(release);
}
