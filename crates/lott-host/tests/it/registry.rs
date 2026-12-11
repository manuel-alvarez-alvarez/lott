//! The host rules of the registry in `agent-catalog`: the index request, the
//! cache, the quarantine list, the format of the index and the choice of a
//! distribution. A fake client replaces the network.

use crate::common;

use std::ffi::OsString;
use std::fs;

use crate::common::*;
use lott_core::catalog::{
    Approval, CatalogPort, Distribution, RegistryAvailability, RegistryEntry, RegistryStatus,
};
use lott_core::settings::Overrides;
use lott_host::{Config, Environment, HttpError, Platform, platform_key};
use serde_json::json;

fn ids(entries: &[RegistryEntry]) -> Vec<&str> {
    entries.iter().map(|e| e.id.as_str()).collect()
}

fn amp_index() -> serde_json::Value {
    index(vec![npx_agent("amp-acp", "Amp", "0.13.0", "amp@0.13.0")])
}

// Scenario: agent-catalog > Network rules > Plain HTTP address in the configuration
#[test]
fn plain_http_registry_address_gives_a_note_and_the_default_address() {
    let dir = tempfile::TempDir::new().unwrap();
    let path = dir.path().join(".config/lott/config.toml");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(
        &path,
        "[registry]\nurl = \"http://mirror.example/registry.json\"\n\
         quarantine_url = \"http://mirror.example/q.json\"\n",
    )
    .unwrap();
    let env: Environment = [("HOME", dir.path().as_os_str())].into_iter().collect();
    let loaded = Config::load(None, Overrides::default(), &env).unwrap();

    let notes: Vec<&str> = loaded.notes.iter().map(|n| n.text.as_str()).collect();
    assert!(
        notes.iter().any(|n| n.starts_with("registry.url")),
        "{notes:?}"
    );
    assert!(
        notes
            .iter()
            .any(|n| n.starts_with("registry.quarantine_url")),
        "{notes:?}"
    );
    let settings = loaded.config.settings();
    assert!(settings.registry.url.starts_with("https://"));
    assert!(!settings.registry.url.contains("mirror.example"));
    assert!(!settings.registry.quarantine_url.contains("mirror.example"));
}

// Scenario: agent-catalog > Registry index request > Slow registry server
#[test]
fn registry_that_times_out_without_a_cache_is_not_reachable() {
    let setup = Setup::new();
    setup.fake.route(INDEX_URL, |_| Err(HttpError::Timeout));
    setup
        .fake
        .route(QUARANTINE_URL, |_| Err(HttpError::Timeout));

    let load = setup.catalog(linux()).load_index_blocking(&registry());

    assert_eq!(load.status, RegistryStatus::Unreachable);
    assert!(load.entries.is_empty());
    let requests = setup.fake.requests_to(INDEX_URL);
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0].total_timeout,
        Some(std::time::Duration::from_secs(10))
    );
}

// Scenario: agent-catalog > Registry index request > Body that is too large
#[test]
fn index_body_of_6_mib_fails_and_writes_no_cache() {
    let setup = Setup::new();
    setup.fake.route(INDEX_URL, |_| {
        Ok(lott_host::HttpResponse {
            status: 200,
            etag: None,
            location: None,
            content_length: None,
            body: Box::new(std::io::repeat(b' ').take(6 * 1024 * 1024)),
        })
    });
    use std::io::Read;

    let load = setup.catalog(linux()).load_index_blocking(&registry());

    assert_eq!(load.status, RegistryStatus::Unreachable);
    assert!(!setup.cache().join("registry.json").exists());
}

// Scenario: agent-catalog > Registry index request > Body that is not an index
#[test]
fn index_body_that_is_not_an_object_with_agents_fails() {
    let setup = Setup::new();
    setup.fake.serve(INDEX_URL, 200, None, b"[]");

    let load = setup.catalog(linux()).load_index_blocking(&registry());

    assert_eq!(load.status, RegistryStatus::Unreachable);
    assert!(!setup.cache().join("registry.json").exists());
}

#[test]
fn status_500_and_object_without_agents_fail_the_request() {
    for (status, body) in [(500, amp_index().to_string()), (200, "{}".to_owned())] {
        let setup = Setup::new();
        setup.fake.serve(INDEX_URL, status, None, body.as_bytes());
        let load = setup.catalog(linux()).load_index_blocking(&registry());
        assert_eq!(load.status, RegistryStatus::Unreachable, "{status}");
    }
}

// Scenario: agent-catalog > Time of the index request > Fresh cache
#[test]
fn cache_of_2_hours_sends_no_request_and_lists_its_agents() {
    let setup = Setup::new();
    setup.write_cache("registry.json", None, DEC_3 - 2 * HOUR, &amp_index());

    let load = setup.catalog(linux()).load_index_blocking(&registry());

    assert!(setup.fake.requests().is_empty());
    assert_eq!(ids(&load.entries), ["amp-acp"]);
    assert_eq!(load.status, RegistryStatus::Idle);
}

// Scenario: agent-catalog > Time of the index request > Old cache
#[test]
fn cache_of_25_hours_sends_one_index_request() {
    let setup = Setup::new();
    setup.write_cache("registry.json", None, DEC_3 - 25 * HOUR, &amp_index());
    setup.fake.serve_json(INDEX_URL, None, &amp_index());
    setup.fake.serve_json(QUARANTINE_URL, None, &json!({}));

    setup.catalog(linux()).load_index_blocking(&registry());

    assert_eq!(setup.fake.requests_to(INDEX_URL).len(), 1);
}

// Scenario: agent-catalog > Index cache > Not modified
#[test]
fn status_304_keeps_the_body_and_the_next_start_sends_no_request() {
    let setup = Setup::new();
    setup.write_cache(
        "registry.json",
        Some("\"abc\""),
        DEC_3 - 25 * HOUR,
        &amp_index(),
    );
    setup.fake.serve(INDEX_URL, 304, None, b"");
    setup.fake.serve_json(QUARANTINE_URL, None, &json!({}));
    let catalog = setup.catalog(linux());

    let load = catalog.load_index_blocking(&registry());

    let requests = setup.fake.requests_to(INDEX_URL);
    assert_eq!(requests[0].if_none_match.as_deref(), Some("\"abc\""));
    assert_eq!(ids(&load.entries), ["amp-acp"]);
    setup.set_now(DEC_3 + HOUR);
    let again = catalog.load_index_blocking(&registry());
    assert_eq!(setup.fake.requests_to(INDEX_URL).len(), 1);
    assert_eq!(ids(&again.entries), ["amp-acp"]);
    let stored = setup.read_cache("registry.json").unwrap();
    assert_eq!(stored["time"], DEC_3);
    assert_eq!(stored["etag"], "\"abc\"");
}

// Scenario: agent-catalog > Index cache > New index
#[test]
fn status_200_writes_the_index_and_its_etag_to_the_cache() {
    let setup = Setup::new();
    setup
        .fake
        .serve_json(INDEX_URL, Some("\"def\""), &amp_index());
    setup.fake.serve_json(QUARANTINE_URL, None, &json!({}));

    setup.catalog(linux()).load_index_blocking(&registry());

    let stored = setup.read_cache("registry.json").unwrap();
    assert_eq!(stored["etag"], "\"def\"");
    assert_eq!(stored["body"], amp_index());
}

#[test]
fn failed_request_does_not_change_the_cache_file() {
    let setup = Setup::new();
    setup.write_cache(
        "registry.json",
        Some("\"abc\""),
        DEC_3 - 30 * HOUR,
        &amp_index(),
    );
    let before = fs::read(setup.cache().join("registry.json")).unwrap();
    setup.fake.serve(INDEX_URL, 500, None, b"oops");

    setup.catalog(linux()).load_index_blocking(&registry());

    assert_eq!(
        fs::read(setup.cache().join("registry.json")).unwrap(),
        before
    );
}

// Scenario: agent-catalog > Registry that is not reachable > Offline with a cache
#[test]
fn offline_with_a_cache_uses_it_and_shows_its_date() {
    let setup = Setup::new();
    setup.write_cache("registry.json", None, DEC_3, &amp_index());
    setup.set_now(DEC_3 + 25 * HOUR);
    setup.fake.route(INDEX_URL, |_| Err(HttpError::Timeout));

    let load = setup.catalog(linux()).load_index_blocking(&registry());

    assert_eq!(
        load.status,
        RegistryStatus::Cached {
            date: "2026-12-03".into()
        }
    );
    assert_eq!(ids(&load.entries), ["amp-acp"]);
}

// Scenario: agent-catalog > Registry that is not reachable > Offline without a cache
#[test]
fn offline_without_a_cache_is_not_reachable_and_has_no_registry_entry() {
    let setup = Setup::new();
    setup
        .fake
        .route(INDEX_URL, |_| Err(HttpError::Connect("down".into())));

    let load = setup.catalog(linux()).load_index_blocking(&registry());

    assert_eq!(load.status, RegistryStatus::Unreachable);
    assert!(load.entries.is_empty());
}

// Scenario: agent-catalog > Tolerant index format > Unknown keys
#[test]
fn unknown_keys_of_the_index_and_of_an_entry_are_ignored() {
    let setup = Setup::new();
    let mut agent = npx_agent("amp-acp", "Amp", "0.13.0", "amp@0.13.0");
    agent["preview"] = json!(true);
    let mut body = index(vec![agent]);
    body["extensions"] = json!([]);
    setup.write_cache("registry.json", None, DEC_3, &body);

    let load = setup.catalog(linux()).load_index_blocking(&registry());

    assert_eq!(ids(&load.entries), ["amp-acp"]);
}

// Scenario: agent-catalog > Tolerant index format > Entry that is not complete
#[test]
fn incomplete_entries_are_skipped_and_the_valid_entry_loads() {
    let setup = Setup::new();
    let body = index(vec![
        json!({"id": "no-version", "name": "N", "distribution": {"npx": {"package": "p"}}}),
        json!({"id": "empty", "name": "E", "version": "1.0.0", "distribution": {}}),
        json!({"id": "no-name", "version": "1.0.0", "distribution": {"npx": {"package": "p"}}}),
        json!({"id": "Bad_Id", "name": "B", "version": "1.0.0", "distribution": {"npx": {"package": "p"}}}),
        npx_agent("amp-acp", "Amp", "0.13.0", "amp@0.13.0"),
        npx_agent("amp-acp", "Second", "9.9.9", "other"),
    ]);
    setup.write_cache("registry.json", None, DEC_3, &body);

    let load = setup.catalog(linux()).load_index_blocking(&registry());

    assert_eq!(ids(&load.entries), ["amp-acp"]);
    assert_eq!(load.entries[0].name, "Amp");
}

// Scenario: agent-catalog > Tolerant index format > Version that is not a version
#[test]
fn version_with_path_parts_is_skipped() {
    let setup = Setup::new();
    let body = index(vec![
        npx_agent("evil", "Evil", "../../x", "p"),
        npx_agent("evil-two", "Evil", "1.0", "p"),
        npx_agent("evil-three", "Evil", "1.0.0-beta", "p"),
    ]);
    setup.write_cache("registry.json", None, DEC_3, &body);

    let load = setup.catalog(linux()).load_index_blocking(&registry());

    assert!(load.entries.is_empty());
}

// Scenario: agent-catalog > Usable distribution > Unknown kind only
#[test]
fn entry_with_an_unknown_kind_only_is_skipped() {
    let setup = Setup::new();
    let body = index(vec![json!({
        "id": "dock", "name": "Dock", "version": "1.0.0",
        "distribution": {"docker": {"image": "x"}}
    })]);
    setup.write_cache("registry.json", None, DEC_3, &body);

    let load = setup.catalog(linux()).load_index_blocking(&registry());

    assert!(load.entries.is_empty());
}

// Scenario: agent-catalog > Usable distribution > One usable kind of two
#[test]
fn unusable_npx_is_ignored_and_binary_is_used() {
    let setup = Setup::new();
    let body = index(vec![json!({
        "id": "both", "name": "Both", "version": "1.0.0",
        "distribution": {
            "npx": {"args": ["x"]},
            "binary": {"linux-x86_64": {"archive": "https://a.example/b.tar.gz", "cmd": "./b"},
                       "darwin-aarch64": {"archive": 5}}
        }
    })]);
    setup.write_cache("registry.json", None, DEC_3, &body);

    let load = setup.catalog(linux()).load_index_blocking(&registry());

    assert_eq!(ids(&load.entries), ["both"]);
    let plan = load.entries[0].plan.as_ref().unwrap();
    assert_eq!(plan.kind, Distribution::Binary);
}

// Scenario: agent-catalog > Quarantine list > Quarantine list from the server
#[test]
fn quarantine_list_marks_the_entry_and_is_cached() {
    let setup = Setup::new();
    setup.fake.serve_json(
        INDEX_URL,
        None,
        &index(vec![npx_agent("fast-agent", "Fast", "1.0.0", "fast")]),
    );
    setup.fake.serve_json(
        QUARANTINE_URL,
        None,
        &json!({"fast-agent": "Broken wheel", "other": 7}),
    );

    let load = setup.catalog(linux()).load_index_blocking(&registry());

    assert_eq!(load.entries[0].quarantine.as_deref(), Some("Broken wheel"));
    assert!(load.quarantine_available);
    assert_eq!(
        setup.read_cache("quarantine.json").unwrap()["body"],
        json!({"fast-agent": "Broken wheel", "other": 7})
    );
}

#[test]
fn reason_that_is_not_a_string_reads_as_no_reason_given() {
    let setup = Setup::new();
    setup.write_cache(
        "registry.json",
        None,
        DEC_3 - 30 * HOUR,
        &index(vec![npx_agent("fast-agent", "Fast", "1.0.0", "fast")]),
    );
    setup.fake.serve(INDEX_URL, 304, None, b"");
    setup
        .fake
        .serve_json(QUARANTINE_URL, None, &json!({"fast-agent": 5}));

    let load = setup.catalog(linux()).load_index_blocking(&registry());

    assert_eq!(
        load.entries[0].quarantine.as_deref(),
        Some("no reason given")
    );
}

// Scenario: agent-catalog > Quarantine list > Quarantine server fails with a cache
#[test]
fn quarantine_server_error_uses_the_cached_list() {
    let setup = Setup::new();
    setup.write_cache(
        "quarantine.json",
        None,
        DEC_3 - 30 * HOUR,
        &json!({"fast-agent": "Broken wheel"}),
    );
    setup.fake.serve_json(
        INDEX_URL,
        None,
        &index(vec![npx_agent("fast-agent", "Fast", "1.0.0", "fast")]),
    );
    setup.fake.serve(QUARANTINE_URL, 500, None, b"");

    let load = setup.catalog(linux()).load_index_blocking(&registry());

    assert_eq!(load.entries[0].quarantine.as_deref(), Some("Broken wheel"));
    assert!(load.quarantine_available);
}

// Scenario: agent-catalog > Quarantine list that is not available > No quarantine list
#[test]
fn no_quarantine_list_quarantines_nothing_and_says_so() {
    let setup = Setup::new();
    setup.fake.serve_json(INDEX_URL, None, &amp_index());
    setup
        .fake
        .route(QUARANTINE_URL, |_| Err(HttpError::Timeout));

    let load = setup.catalog(linux()).load_index_blocking(&registry());

    assert!(!load.quarantine_available);
    assert_eq!(load.entries[0].quarantine, None);
}

fn two_kinds() -> serde_json::Value {
    json!({
        "id": "both", "name": "Both", "version": "1.0.0",
        "distribution": {
            "npx": {"package": "both@1.0.0"},
            "binary": {"linux-x86_64": {"archive": "https://a.example/b.tar.gz", "cmd": "./b"}}
        }
    })
}

fn kind_of(
    setup: &Setup,
    platform: Platform,
    prefer: Option<Vec<Distribution>>,
) -> Option<Distribution> {
    let mut settings = registry();
    if let Some(prefer) = prefer {
        settings.prefer = prefer;
    }
    setup.write_cache("registry.json", None, DEC_3, &index(vec![two_kinds()]));
    let load = setup.catalog(platform).load_index_blocking(&settings);
    load.entries[0].plan.as_ref().map(|p| p.kind)
}

// Scenario: agent-catalog > Distribution choice > Binary first
#[test]
fn binary_comes_first_with_the_default_preference() {
    assert_eq!(
        kind_of(&Setup::new(), linux(), None),
        Some(Distribution::Binary)
    );
}

// Scenario: agent-catalog > Distribution choice > No target for this platform
#[test]
fn npx_is_used_when_the_binary_has_no_target_for_this_platform() {
    let setup = Setup::new();
    let body = index(vec![json!({
        "id": "both", "name": "Both", "version": "1.0.0",
        "distribution": {
            "npx": {"package": "both@1.0.0"},
            "binary": {"windows-x86_64": {"archive": "https://a.example/b.zip", "cmd": "b.exe"}}
        }
    })]);
    setup.write_cache("registry.json", None, DEC_3, &body);
    let load = setup.catalog(linux()).load_index_blocking(&registry());
    assert_eq!(
        load.entries[0].plan.as_ref().unwrap().kind,
        Distribution::Npx
    );
}

// Scenario: agent-catalog > Distribution choice > Order from the configuration
#[test]
fn registry_prefer_decides_the_order() {
    assert_eq!(
        kind_of(
            &Setup::new(),
            linux(),
            Some(vec![Distribution::Npx, Distribution::Binary])
        ),
        Some(Distribution::Npx)
    );
}

// Scenario: agent-catalog > Platform key > Platform key table
#[test]
fn platform_key_of_each_system_of_the_table() {
    let table = [
        ("macos", "aarch64", false, Some("darwin-aarch64")),
        ("macos", "x86_64", false, Some("darwin-x86_64")),
        ("linux", "aarch64", false, Some("linux-aarch64")),
        ("linux", "x86_64", false, Some("linux-x86_64")),
        ("linux", "aarch64", true, Some("linux-aarch64-musl")),
        ("linux", "x86_64", true, Some("linux-x86_64-musl")),
        ("freebsd", "x86_64", false, None),
        ("linux", "riscv64", false, None),
    ];
    for (os, arch, musl, key) in table {
        assert_eq!(platform_key(os, arch, musl).as_deref(), key, "{os} {arch}");
    }
}

// Scenario: agent-catalog > Platform key > Musl system without a musl target
#[test]
fn musl_system_cannot_use_the_target_without_musl() {
    let setup = Setup::new();
    let platform = Platform {
        key: platform_key("linux", "x86_64", true),
        npx: false,
        uvx: false,
    };
    setup.write_cache(
        "registry.json",
        None,
        DEC_3,
        &index(vec![binary_agent(
            "amp",
            "1.0.0",
            "linux-x86_64",
            "https://a.example/a.zip",
            "a",
        )]),
    );
    let load = setup.catalog(platform).load_index_blocking(&registry());
    assert_eq!(
        load.entries[0].availability,
        RegistryAvailability::Unavailable(vec!["no build for linux-x86_64-musl".into()])
    );
}

#[test]
fn detect_with_gives_the_key_and_the_runners_found_in_path() {
    let dir = tempfile::TempDir::new().unwrap();
    let npx = dir.path().join("npx");
    fs::write(&npx, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&npx, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let env: Environment = [("PATH", dir.path().as_os_str())].into_iter().collect();

    let platform = Platform::detect_with(&env, "linux", "aarch64", true);

    assert_eq!(platform.key.as_deref(), Some("linux-aarch64-musl"));
    assert!(platform.npx);
    assert!(!platform.uvx);
}

// Scenario: agent-catalog > Entry that cannot run here > Two reasons in the order of the setting
#[test]
fn reasons_follow_the_order_of_registry_prefer() {
    let setup = Setup::new();
    let platform = Platform {
        key: Some("linux-aarch64-musl".into()),
        npx: false,
        uvx: true,
    };
    setup.write_cache("registry.json", None, DEC_3, &index(vec![two_kinds()]));
    let mut settings = registry();
    settings.prefer = vec![Distribution::Binary, Distribution::Npx, Distribution::Uvx];

    let load = setup.catalog(platform).load_index_blocking(&settings);

    assert_eq!(
        load.entries[0].availability,
        RegistryAvailability::Unavailable(vec![
            "no build for linux-aarch64-musl".into(),
            "needs npx".into()
        ])
    );
    assert!(load.entries[0].plan.is_none());
}

// Scenario: agent-catalog > Entry that cannot run here > Kind that the user removed
#[test]
fn entry_with_no_kind_of_the_preference_has_one_reason() {
    let setup = Setup::new();
    setup.write_cache(
        "registry.json",
        None,
        DEC_3,
        &index(vec![binary_agent(
            "amp",
            "1.0.0",
            "linux-x86_64",
            "https://a.example/a.zip",
            "a",
        )]),
    );
    let mut settings = registry();
    settings.prefer = vec![Distribution::Npx];

    let load = setup.catalog(linux()).load_index_blocking(&settings);

    assert_eq!(
        load.entries[0].availability,
        RegistryAvailability::Unavailable(vec!["no distribution in registry.prefer".into()])
    );
}

#[test]
fn system_without_a_platform_key_says_no_build_for_this_system() {
    let setup = Setup::new();
    let platform = Platform {
        key: None,
        npx: false,
        uvx: false,
    };
    setup.write_cache(
        "registry.json",
        None,
        DEC_3,
        &index(vec![binary_agent(
            "amp",
            "1.0.0",
            "linux-x86_64",
            "https://a.example/a.zip",
            "a",
        )]),
    );
    let load = setup.catalog(platform).load_index_blocking(&registry());
    assert_eq!(
        load.entries[0].availability,
        RegistryAvailability::Unavailable(vec!["no build for this system".into()])
    );
}

fn plan_of(setup: &Setup, agent: serde_json::Value) -> lott_core::catalog::StartPlan {
    setup.write_cache("registry.json", None, DEC_3, &index(vec![agent]));
    let load = setup.catalog(linux()).load_index_blocking(&registry());
    load.entries[0].plan.clone().unwrap()
}

fn os(items: &[&str]) -> Vec<OsString> {
    items.iter().map(OsString::from).collect()
}

// Scenario: agent-catalog > Start command of a package agent > Package with arguments
#[test]
fn npx_starts_with_yes_the_package_and_the_arguments() {
    let plan = plan_of(
        &Setup::new(),
        json!({"id": "auggie", "name": "Auggie CLI", "version": "0.37.0",
               "distribution": {"npx": {"package": "@augmentcode/auggie@0.37.0", "args": ["--acp"]}}}),
    );
    assert_eq!(plan.command.program, OsString::from("npx"));
    assert_eq!(
        plan.command.args,
        os(&["--yes", "@augmentcode/auggie@0.37.0", "--acp"])
    );
    assert_eq!(plan.package.as_deref(), Some("@augmentcode/auggie@0.37.0"));
}

// Scenario: agent-catalog > Start command of a package agent > Python package
#[test]
fn uvx_starts_with_the_package_only() {
    let plan = plan_of(
        &Setup::new(),
        json!({"id": "minion-code", "name": "Minion", "version": "0.1.44",
               "distribution": {"uvx": {"package": "minion-code@0.1.44"}}}),
    );
    assert_eq!(plan.command.program, OsString::from("uvx"));
    assert_eq!(plan.command.args, os(&["minion-code@0.1.44"]));
}

// Scenario: agent-catalog > Start command of a binary agent > Binary with arguments
#[test]
fn binary_starts_the_installed_program_with_the_arguments_of_the_target() {
    let setup = Setup::new();
    let agent = json!({"id": "amp-acp", "name": "Amp", "version": "0.13.0",
        "distribution": {"binary": {"linux-x86_64": {
            "archive": "https://a.example/amp.tar.gz", "cmd": "./amp-acp", "args": ["--stdio"]}}}});
    let plan = plan_of(&setup, agent);
    assert_eq!(
        plan.command.program,
        setup
            .cache()
            .join("agents/amp-acp/0.13.0/amp-acp")
            .into_os_string()
    );
    assert_eq!(plan.command.args, os(&["--stdio"]));
    assert_eq!(
        plan.install.unwrap().archive,
        "https://a.example/amp.tar.gz"
    );
}

// Scenario: agent-catalog > Environment of a registry agent > Entry of the index
#[test]
fn environment_of_the_used_kind_goes_to_the_command() {
    let plan = plan_of(
        &Setup::new(),
        json!({"id": "auggie", "name": "A", "version": "0.37.0",
               "distribution": {"npx": {"package": "p", "env": {"AUGMENT_DISABLE_AUTO_UPDATE": "1"}},
                                "uvx": {"package": "q", "env": {"OTHER": "x"}}}}),
    );
    assert_eq!(
        plan.command
            .env
            .get("AUGMENT_DISABLE_AUTO_UPDATE")
            .map(String::as_str),
        Some("1")
    );
    assert!(!plan.command.env.contains_key("OTHER"));
}

// Scenario: agent-catalog > Installed version > Start without the network
#[test]
fn installed_version_of_the_index_is_ready_and_needs_no_request() {
    let setup = Setup::new();
    fs::create_dir_all(setup.install_dir("amp-acp", "0.13.0")).unwrap();
    setup.write_cache(
        "registry.json",
        None,
        DEC_3 - 2 * HOUR,
        &index(vec![binary_agent(
            "amp-acp",
            "0.13.0",
            "linux-x86_64",
            "https://a.example/a.zip",
            "./amp-acp",
        )]),
    );

    let load = setup.catalog(linux()).load_index_blocking(&registry());

    assert!(setup.fake.requests().is_empty());
    assert_eq!(
        load.entries[0].availability,
        RegistryAvailability::Binary {
            installed_version: Some("0.13.0".into())
        }
    );
}

#[test]
fn older_installed_version_is_reported_as_installed() {
    let setup = Setup::new();
    fs::create_dir_all(setup.install_dir("amp-acp", "0.12.0")).unwrap();
    fs::create_dir_all(setup.cache().join("agents/amp-acp/.tmp-1-2")).unwrap();
    setup.write_cache(
        "registry.json",
        None,
        DEC_3,
        &index(vec![binary_agent(
            "amp-acp",
            "0.13.0",
            "linux-x86_64",
            "https://a.example/a.zip",
            "./amp-acp",
        )]),
    );

    let load = setup.catalog(linux()).load_index_blocking(&registry());

    assert_eq!(
        load.entries[0].availability,
        RegistryAvailability::Binary {
            installed_version: Some("0.12.0".into())
        }
    );
}

/// The plan of `amp-acp` when the index names `0.13.0` with the argument
/// `--stdio`, and each of `installed` is on disk.
fn plan_with_installed(setup: &Setup, installed: &[&str]) -> lott_core::catalog::StartPlan {
    for version in installed {
        fs::create_dir_all(setup.install_dir("amp-acp", version)).unwrap();
    }
    plan_of(
        setup,
        json!({"id": "amp-acp", "name": "Amp", "version": "0.13.0",
            "distribution": {"binary": {"linux-x86_64": {
                "archive": "https://a.example/amp.tar.gz", "cmd": "./amp-acp", "args": ["--stdio"]}}}}),
    )
}

// Scenario: agent-catalog > Program of a kept version > Command of a kept version
#[test]
fn an_older_installed_version_has_the_command_of_the_index_target_in_its_directory() {
    let setup = Setup::new();
    let plan = plan_with_installed(&setup, &["0.11.0", "0.12.0"]);
    let kept = plan
        .installed_command
        .expect("a command of the kept version");
    assert_eq!(
        kept.program,
        setup
            .cache()
            .join("agents/amp-acp/0.12.0/amp-acp")
            .into_os_string()
    );
    assert_eq!(kept.args, os(&["--stdio"]));
}

// Scenario: agent-catalog > Update choice dialog > Index version on disk
#[test]
fn the_index_version_on_disk_has_no_command_of_a_kept_version() {
    let plan = plan_with_installed(&Setup::new(), &["0.12.0", "0.13.0"]);
    assert_eq!(plan.installed_command, None);
}

// Scenario: agent-catalog > Update choice dialog > Newer version on disk
#[test]
fn a_newer_version_on_disk_has_no_command_of_a_kept_version() {
    let plan = plan_with_installed(&Setup::new(), &["0.14.0"]);
    assert_eq!(plan.installed_command, None);
}

// Scenario: agent-catalog > New version of an installed agent > Old version goes after the handshake
#[test]
fn prune_removes_each_other_version_and_keeps_the_new_one() {
    let setup = Setup::new();
    for version in ["0.12.0", "0.13.0"] {
        fs::create_dir_all(setup.install_dir("amp-acp", version)).unwrap();
    }
    fs::create_dir_all(setup.install_dir("sigit", "1.0.0")).unwrap();

    setup.catalog(linux()).prune("amp-acp", "0.13.0");

    assert!(setup.install_dir("amp-acp", "0.13.0").exists());
    assert!(!setup.install_dir("amp-acp", "0.12.0").exists());
    assert!(setup.install_dir("sigit", "1.0.0").exists());
}

#[test]
fn loading_the_index_removes_no_version_directory() {
    let setup = Setup::new();
    fs::create_dir_all(setup.install_dir("amp-acp", "0.12.0")).unwrap();
    setup.write_cache(
        "registry.json",
        None,
        DEC_3,
        &index(vec![binary_agent(
            "amp-acp",
            "0.13.0",
            "linux-x86_64",
            "https://a.example/a.zip",
            "./amp-acp",
        )]),
    );

    setup.catalog(linux()).load_index_blocking(&registry());

    assert!(setup.install_dir("amp-acp", "0.12.0").exists());
}

#[test]
fn approvals_round_trip_through_consent_json() {
    let setup = Setup::new();
    let catalog = setup.catalog(linux());
    assert!(catalog.read_consents().is_empty());
    let approvals = vec![
        Approval {
            id: "amp-acp".into(),
            version: "0.13.0".into(),
            kind: Distribution::Binary,
        },
        Approval {
            id: "claude-acp".into(),
            version: "1.0.0".into(),
            kind: Distribution::Npx,
        },
    ];

    assert!(catalog.save_consents(&approvals));

    assert_eq!(catalog.read_consents(), approvals);
    assert!(setup.dirs.state.join("consent.json").exists());
}

#[test]
fn redirects_share_the_one_deadline_of_the_request() {
    use std::time::Duration;
    let fake = std::sync::Arc::new(common::Fake::default());
    for hop in 0..6 {
        let next = format!("https://registry.example/hop{}", hop + 1);
        fake.route(&format!("https://registry.example/hop{hop}"), move |_| {
            std::thread::sleep(Duration::from_millis(60));
            Ok(common::response(302, None, Some(next.clone()), Vec::new()))
        });
    }
    let request = lott_host::HttpRequest {
        url: "https://registry.example/hop0".into(),
        if_none_match: None,
        total_timeout: Some(Duration::from_millis(150)),
    };
    let result = lott_host::get_following(fake.as_ref(), request);
    assert!(
        matches!(
            result,
            Err(lott_host::FetchError::Http(lott_host::HttpError::Timeout))
        ),
        "the redirects each had their own limit"
    );
    let limits: Vec<Duration> = fake
        .requests()
        .iter()
        .map(|r| r.total_timeout.expect("a limit"))
        .collect();
    assert!(
        limits.windows(2).all(|pair| pair[1] < pair[0]),
        "{limits:?}"
    );
}

#[test]
fn a_setting_above_24_hours_does_not_keep_an_older_index() {
    let setup = Setup::new();
    setup.write_cache("registry.json", None, DEC_3 - 25 * HOUR, &amp_index());
    setup.fake.serve_json(INDEX_URL, None, &amp_index());
    setup.fake.serve_json(QUARANTINE_URL, None, &json!({}));
    let mut settings = registry();
    settings.max_age_hours = 1000;

    setup.catalog(linux()).load_index_blocking(&settings);

    assert_eq!(setup.fake.requests_to(INDEX_URL).len(), 1);
}

// Scenario: agent-catalog > Program of a binary target > Command path table
#[test]
fn an_installed_version_with_an_unsafe_cmd_is_not_ready_to_start() {
    for cmd in ["/usr/bin/env", "./../x"] {
        let setup = Setup::new();
        fs::create_dir_all(setup.install_dir("amp-acp", "0.13.0")).unwrap();
        setup.write_cache(
            "registry.json",
            None,
            DEC_3 - 2 * HOUR,
            &index(vec![binary_agent(
                "amp-acp",
                "0.13.0",
                "linux-x86_64",
                "https://a.example/a.zip",
                cmd,
            )]),
        );

        let load = setup.catalog(linux()).load_index_blocking(&registry());

        assert_eq!(
            load.entries[0].availability,
            RegistryAvailability::Binary {
                installed_version: None
            },
            "{cmd}"
        );
    }
}

// Scenario: agent-catalog > No change without the user > Other agents stay
#[test]
fn starting_one_agent_removes_no_version_of_another_agent() {
    let setup = Setup::new();
    for (id, version) in [
        ("amp-acp", "0.12.0"),
        ("amp-acp", "0.13.0"),
        ("sigit", "1.0.0"),
        ("sigit", "1.1.0"),
    ] {
        fs::create_dir_all(setup.install_dir(id, version)).unwrap();
    }

    setup.catalog(linux()).prune("amp-acp", "0.13.0");

    assert!(!setup.install_dir("amp-acp", "0.12.0").exists());
    assert!(setup.install_dir("amp-acp", "0.13.0").exists());
    assert!(setup.install_dir("sigit", "1.0.0").exists());
    assert!(setup.install_dir("sigit", "1.1.0").exists());
}
