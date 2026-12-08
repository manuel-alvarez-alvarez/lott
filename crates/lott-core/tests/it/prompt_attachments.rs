//! State and pure-rule tests of the `prompt-attachments` capability.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use lott_core::attachments::{
    INDEX_LIMIT, INDEXING_BANNER, NO_FILE_MATCHES, TOO_MANY_FILES_BANNER, clean_pasted_path,
    detect_image_mime, file_uri, format_image_mb, mime_for_path,
};
use lott_core::composer::{Chip, ChipKind, Segment};
use lott_core::model::{
    AdvertisedCommand, ContentBlock, ReportedState, ResourceBody, SessionEvent, SessionUpdate,
    StateReport,
};
use lott_core::settings::Embed;
use lott_core::{
    Abilities, AgentEvent, ClipboardImageOutcome, Event, IndexEntry, IndexEvent, IndexRequest, Key,
    KeyCode, MentionResolution, ModelCommand, PastedPathOutcome, ResolvedPrompt, Settings, State,
    action,
};

const PNG_HEADER: &[u8] = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR";
const JPEG_HEADER: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
const GIF_HEADER: &[u8] = b"GIF89a\x01\x00\x01\x00";
const WEBP_HEADER: &[u8] = b"RIFF\x24\x00\x00\x00WEBPVP8 ";
const TIFF_HEADER: &[u8] = b"II*\x00\x08\x00\x00\x00";

fn key(name: &str) -> Event {
    Event::Key(Key::parse(name).expect("valid key name"))
}

fn run(id: &str) -> Event {
    Event::Run(action::action(id).expect("action exists"))
}

fn typed(state: &mut State, text: &str) {
    for c in text.chars() {
        state.update(Event::Key(Key::plain(KeyCode::Char(c))));
    }
}

fn typed_at(state: &mut State, text: &str, at: Instant) {
    for c in text.chars() {
        state.update_at(Event::Key(Key::plain(KeyCode::Char(c))), at);
    }
}

fn entry(path: &str) -> IndexEntry {
    let is_dir = path.ends_with('/');
    let abs = if path.starts_with('/') {
        PathBuf::from(path.trim_end_matches('/'))
    } else {
        PathBuf::from("/work/app").join(path.trim_end_matches('/'))
    };
    IndexEntry {
        path: path.to_owned(),
        absolute_path: abs,
        is_dir,
        hidden: lott_core::attachments::is_hidden_path(path),
    }
}

fn connected_state(abilities: Abilities) -> State {
    let mut state = State::default();
    state.set_directory(PathBuf::from("/work/app"));
    state.update(Event::Agent(AgentEvent::Abilities {
        abilities,
        auth_methods: Vec::new(),
    }));
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    })));
    let _ = state.take_commands();
    state
}

fn state_with_index(paths: &[&str]) -> State {
    let mut state = connected_state(Abilities {
        embedded_context: true,
        image_prompt: true,
        ..Abilities::default()
    });
    // Trigger once, complete index, then clear draft for the test's own scenario.
    let t0 = Instant::now();
    state.update_at(Event::Key(Key::plain(KeyCode::Char('@'))), t0);
    let requests = state.take_index_requests();
    let generation = match requests.first() {
        Some(IndexRequest::Build { generation, .. }) => *generation,
        other => panic!("expected Build request, got {other:?}"),
    };
    let entries: Vec<IndexEntry> = paths.iter().map(|p| entry(p)).collect();
    state.update_at(
        Event::Index(IndexEvent::Finished {
            generation,
            entries,
            at_limit: false,
        }),
        t0,
    );
    state.update_at(key("backspace"), t0);
    state
}

fn return_to_idle(state: &mut State) {
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: None,
        update: SessionUpdate::State(StateReport {
            state: ReportedState::Idle,
            stop_reason: None,
            background: None,
        }),
    })));
}

fn take_prompt_blocks(state: &mut State) -> Vec<ContentBlock> {
    state
        .take_commands()
        .into_iter()
        .find_map(|cmd| match cmd {
            ModelCommand::Prompt { content, .. } => Some(content),
            _ => None,
        })
        .expect("a ModelCommand::Prompt was emitted")
}

// Scenario: prompt-attachments > Mention trigger > Mention at the start of the draft
#[test]
fn at_at_start_of_empty_draft_opens_mention_popup() {
    let mut state = connected_state(Abilities::default());
    // Before `@`, no file index build has been requested.
    assert!(state.take_index_requests().is_empty());

    typed(&mut state, "@");
    assert_eq!(state.draft(), "@");
    assert!(state.mention_list().is_some());
    assert_eq!(state.take_index_requests().len(), 1);
}

// Scenario: prompt-attachments > Mention trigger > Mention after a space
#[test]
fn at_after_space_opens_mention_popup() {
    let mut state = connected_state(Abilities::default());
    typed(&mut state, "see @");
    assert_eq!(state.draft(), "see @");
    assert!(state.mention_list().is_some());
}

// Scenario: prompt-attachments > Mention trigger > At sign inside a word
#[test]
fn at_inside_a_word_stays_plain_text_with_no_popup() {
    let mut state = connected_state(Abilities::default());
    typed(&mut state, "mail me@home");
    assert_eq!(state.draft(), "mail me@home");
    assert!(state.mention_list().is_none());
    assert!(state.take_index_requests().is_empty());
}

// Scenario: prompt-attachments > Mention query > Query narrows the rows
#[test]
fn query_narrows_mention_popup_rows() {
    let mut state = state_with_index(&["src/main.rs", "README.md"]);
    typed(&mut state, "@rea");
    let list = state.mention_list().expect("popup open");
    let paths: Vec<&str> = list.rows.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(paths, ["README.md"]);
    assert_eq!(list.selected, 0);
}

// Scenario: prompt-attachments > Mention query > Backspace in the query
#[test]
fn backspace_in_query_updates_matches() {
    let mut state = state_with_index(&["README.md", "regex.rs", "src/main.rs"]);
    typed(&mut state, "@rea");
    assert_eq!(state.mention_list().unwrap().rows.len(), 1);

    state.update(key("backspace"));
    let list = state.mention_list().expect("popup stays open");
    assert_eq!(list.query, "re");
    let paths: Vec<&str> = list.rows.iter().map(|e| e.path.as_str()).collect();
    assert!(paths.contains(&"README.md"));
    assert!(paths.contains(&"regex.rs"));
}

// Scenario: prompt-attachments > Close of the mention popup > Esc keeps the text
#[test]
fn esc_closes_mention_popup_and_keeps_draft_text() {
    let mut state = state_with_index(&["src/", "src/main.rs"]);
    typed(&mut state, "@sr");
    assert!(state.mention_list().is_some());

    state.update(key("esc"));
    assert!(state.mention_list().is_none());
    assert_eq!(state.draft(), "@sr");
}

// Scenario: prompt-attachments > Close of the mention popup > Space closes the popup
#[test]
fn space_closes_mention_popup_and_goes_into_draft() {
    let mut state = state_with_index(&["alice.txt"]);
    typed(&mut state, "@alice");
    assert!(state.mention_list().is_some());

    typed(&mut state, " hi");
    assert_eq!(state.draft(), "@alice hi");
    assert!(state.mention_list().is_none());
}

// Scenario: prompt-attachments > Close of the mention popup > Delete the at sign
#[test]
fn deleting_at_sign_closes_mention_popup() {
    let mut state = state_with_index(&["src/main.rs"]);
    typed(&mut state, "@");
    assert!(state.mention_list().is_some());

    state.update(key("backspace"));
    assert_eq!(state.draft(), "");
    assert!(state.mention_list().is_none());
}

// Scenario: prompt-attachments > Hidden files > Hidden file with a plain query
#[test]
fn plain_query_hides_dot_files() {
    let mut state = state_with_index(&[".env", "env.md"]);
    typed(&mut state, "@env");
    let paths: Vec<String> = state
        .mention_list()
        .unwrap()
        .rows
        .into_iter()
        .map(|e| e.path)
        .collect();
    assert_eq!(paths, ["env.md"]);
}

// Scenario: prompt-attachments > Hidden files > Query that starts with a dot
#[test]
fn dot_query_includes_hidden_files() {
    let mut state = state_with_index(&[".env", "env.md"]);
    typed(&mut state, "@.e");
    let paths: Vec<String> = state
        .mention_list()
        .unwrap()
        .rows
        .into_iter()
        .map(|e| e.path)
        .collect();
    assert_eq!(paths, [".env"]);
}

// Scenario: prompt-attachments > Hidden files > Hidden directory inside a path
#[test]
fn dot_segment_query_includes_hidden_directory_entries() {
    let mut state = state_with_index(&[".github/", ".github/ci.yml", "src/main.rs"]);
    typed(&mut state, "@.github/c");
    let paths: Vec<String> = state
        .mention_list()
        .unwrap()
        .rows
        .into_iter()
        .map(|e| e.path)
        .collect();
    assert_eq!(paths, [".github/ci.yml"]);
}

// Scenario: prompt-attachments > Index build > Popup during the first build
#[test]
fn popup_shows_indexing_during_first_build_and_accepts_keys() {
    let mut state = connected_state(Abilities::default());
    typed(&mut state, "@");
    let list = state.mention_list().expect("popup open");
    assert!(list.indexing);
    assert_eq!(INDEXING_BANNER, "Indexing");

    // Composer continues taking keys immediately while build is running.
    typed(&mut state, "a");
    assert_eq!(state.draft(), "@a");
    let list = state.mention_list().expect("popup still open");
    assert!(list.indexing);
    assert_eq!(list.query, "a");
}

// Scenario: prompt-attachments > Index build > Build is complete
#[test]
fn indexing_clears_when_first_build_finishes() {
    let mut state = connected_state(Abilities::default());
    typed(&mut state, "@");
    let generation = match state.take_index_requests().as_slice() {
        [IndexRequest::Build { generation, .. }] => *generation,
        other => panic!("expected one Build request, got {other:?}"),
    };
    assert!(state.mention_list().unwrap().indexing);

    state.update(Event::Index(IndexEvent::Finished {
        generation,
        entries: vec![entry("src/main.rs")],
        at_limit: false,
    }));
    let list = state.mention_list().expect("popup still open");
    assert!(!list.indexing);
    assert_eq!(list.rows.len(), 1);
}

// Scenario: prompt-attachments > Index refresh > New file after the first build
#[test]
fn refresh_after_five_seconds_swaps_in_new_file_without_indexing_banner() {
    let mut state = connected_state(Abilities::default());
    let t0 = Instant::now();
    typed_at(&mut state, "@", t0);
    let gen1 = match state.take_index_requests().as_slice() {
        [IndexRequest::Build { generation, .. }] => *generation,
        other => panic!("expected gen1 build, got {other:?}"),
    };
    state.update_at(
        Event::Index(IndexEvent::Finished {
            generation: gen1,
            entries: vec![entry("old.rs")],
            at_limit: false,
        }),
        t0,
    );
    state.update_at(key("backspace"), t0);

    // 10 seconds later, user types `@new`.
    let t10 = t0 + Duration::from_secs(10);
    typed_at(&mut state, "@new", t10);
    let gen2 = match state.take_index_requests().as_slice() {
        [IndexRequest::Build { generation, .. }] => *generation,
        other => panic!("expected refresh build after 10s, got {other:?}"),
    };
    // During refresh, popup uses old index and does NOT show `Indexing`.
    let during = state.mention_list().expect("popup open");
    assert!(!during.indexing);
    assert!(during.rows.is_empty());

    // When refresh ends, `new.rs` appears.
    state.update_at(
        Event::Index(IndexEvent::Finished {
            generation: gen2,
            entries: vec![entry("old.rs"), entry("new.rs")],
            at_limit: false,
        }),
        t10 + Duration::from_millis(50),
    );
    let after = state.mention_list().expect("popup open");
    let paths: Vec<&str> = after.rows.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(paths, ["new.rs"]);
}

// Scenario: prompt-attachments > Index refresh > Second trigger within 5 seconds
#[test]
fn second_trigger_within_five_seconds_does_not_rebuild_index() {
    let mut state = connected_state(Abilities::default());
    let t0 = Instant::now();
    typed_at(&mut state, "@", t0);
    let gen1 = match state.take_index_requests().as_slice() {
        [IndexRequest::Build { generation, .. }] => *generation,
        other => panic!("expected gen1 build, got {other:?}"),
    };
    state.update_at(
        Event::Index(IndexEvent::Finished {
            generation: gen1,
            entries: vec![entry("a.rs")],
            at_limit: false,
        }),
        t0,
    );
    state.update_at(key("backspace"), t0);

    let t2 = t0 + Duration::from_secs(2);
    typed_at(&mut state, "@", t2);
    assert!(state.take_index_requests().is_empty());
}

// Scenario: prompt-attachments > Match of a query > Characters with gaps
#[test]
fn subsequence_query_with_gaps_matches_path() {
    let mut state = state_with_index(&["src/main.rs", "docs/setup.md"]);
    typed(&mut state, "@smr");
    let paths: Vec<String> = state
        .mention_list()
        .unwrap()
        .rows
        .into_iter()
        .map(|e| e.path)
        .collect();
    assert_eq!(paths, ["src/main.rs"]);
}

// Scenario: prompt-attachments > Match of a query > Upper case in the path
#[test]
fn query_matches_case_insensitively() {
    let mut state = state_with_index(&["README.md"]);
    typed(&mut state, "@readme");
    let paths: Vec<String> = state
        .mention_list()
        .unwrap()
        .rows
        .into_iter()
        .map(|e| e.path)
        .collect();
    assert_eq!(paths, ["README.md"]);
}

// Scenario: prompt-attachments > Order of the matches > Three matches of one query
#[test]
fn matches_follow_four_key_ordering_rule() {
    let mut state = state_with_index(&["docs/domain.md", "src/main.rs", "main.rs"]);
    typed(&mut state, "@ma");
    let paths: Vec<String> = state
        .mention_list()
        .unwrap()
        .rows
        .into_iter()
        .map(|e| e.path)
        .collect();
    assert_eq!(paths, ["main.rs", "src/main.rs", "docs/domain.md"]);
}

// Scenario: prompt-attachments > Order of the matches > Empty query
#[test]
fn empty_query_orders_by_length_then_character_code() {
    let mut state = state_with_index(&["src/", "src/main.rs", "a.md"]);
    typed(&mut state, "@");
    let paths: Vec<String> = state
        .mention_list()
        .unwrap()
        .rows
        .into_iter()
        .map(|e| e.path)
        .collect();
    assert_eq!(paths, ["a.md", "src/", "src/main.rs"]);
}

// Scenario: prompt-attachments > Query with no match > Enter with no match
#[test]
fn enter_with_no_match_closes_popup_keeps_text_and_sends_nothing() {
    let mut state = state_with_index(&["src/main.rs"]);
    typed(&mut state, "@zzzz");
    let list = state.mention_list().expect("popup open");
    assert!(list.rows.is_empty());
    assert!(!list.indexing);
    assert_eq!(NO_FILE_MATCHES, "No file matches");

    state.update(key("enter"));
    assert!(state.mention_list().is_none());
    assert_eq!(state.draft(), "@zzzz");
    assert!(state.take_commands().is_empty());
    assert!(state.take_pending_prompt().is_none());
}

// Scenario: prompt-attachments > Mention chip > Accept a file
#[test]
fn enter_accepts_selected_file_as_chip_and_space_without_sending() {
    let mut state = state_with_index(&["src/main.rs"]);
    typed(&mut state, "see @mai");
    state.update(key("enter"));

    assert!(state.mention_list().is_none());
    assert!(state.take_commands().is_empty());
    assert!(state.take_pending_prompt().is_none());
    let segments = state.composer().segments();
    assert_eq!(segments.len(), 3);
    assert_eq!(segments[0], Segment::Text("see "));
    assert!(matches!(segments[1], Segment::Chip(chip) if chip.label == "@src/main.rs"));
    assert_eq!(segments[2], Segment::Text(" "));
    assert_eq!(state.composer().cursor(), state.composer().text().len());
}

// Scenario: prompt-attachments > Mention chip > Accept a directory
#[test]
fn enter_accepts_selected_directory_as_chip_with_trailing_slash() {
    let mut state = state_with_index(&["src/"]);
    typed(&mut state, "@sr");
    state.update(key("enter"));

    assert!(state.mention_list().is_none());
    let segments = state.composer().segments();
    assert_eq!(segments.len(), 2);
    assert!(matches!(
        segments[0],
        Segment::Chip(chip)
            if chip.label == "@src/" && matches!(chip.kind, ChipKind::Mention { is_dir: true, .. })
    ));
    assert_eq!(segments[1], Segment::Text(" "));
}

// Scenario: prompt-attachments > Mention chip > Delete a mention chip
#[test]
fn backspace_deletes_mention_chip_as_one_unit() {
    let mut state = state_with_index(&["src/main.rs"]);
    typed(&mut state, "@mai");
    state.update(key("enter"));
    // Remove the trailing space so cursor is directly after the chip.
    state.update(key("backspace"));
    assert_eq!(state.composer().chips().len(), 1);

    state.update(key("backspace"));
    assert!(state.composer().is_empty());
}

// Scenario: prompt-attachments > Complete a directory > Tab on a directory row
#[test]
fn tab_on_directory_row_replaces_query_and_keeps_popup_open() {
    let mut state = state_with_index(&["src/", "src/main.rs", "src/lib.rs"]);
    typed(&mut state, "@sr");
    let first = &state.mention_list().unwrap().rows[0];
    assert_eq!(first.path, "src/");

    state.update(key("tab"));
    assert_eq!(state.draft(), "@src/");
    let list = state.mention_list().expect("popup stays open");
    assert_eq!(list.query, "src/");
    let paths: Vec<&str> = list.rows.iter().map(|e| e.path.as_str()).collect();
    assert!(paths.contains(&"src/main.rs"));
    assert!(paths.contains(&"src/lib.rs"));
}

// Scenario: prompt-attachments > Complete a directory > Tab on a file row
#[test]
fn tab_on_file_row_accepts_chip_and_closes_popup() {
    let mut state = state_with_index(&["src/main.rs"]);
    typed(&mut state, "@mai");
    state.update(key("tab"));

    assert!(state.mention_list().is_none());
    let segments = state.composer().segments();
    assert_eq!(segments.len(), 2);
    assert!(matches!(segments[0], Segment::Chip(chip) if chip.label == "@src/main.rs"));
    assert_eq!(segments[1], Segment::Text(" "));
}

// Scenario: prompt-attachments > MIME type of a file > MIME type table
#[test]
fn mime_table_maps_every_documented_extension_case_insensitively() {
    let table = [
        ("a.txt", "text/plain"),
        ("a.TXT", "text/plain"),
        ("a.md", "text/markdown"),
        ("a.html", "text/html"),
        ("a.htm", "text/html"),
        ("a.css", "text/css"),
        ("a.csv", "text/csv"),
        ("a.js", "text/javascript"),
        ("a.mjs", "text/javascript"),
        ("a.json", "application/json"),
        ("a.xml", "application/xml"),
        ("a.yaml", "application/yaml"),
        ("a.yml", "application/yaml"),
        ("a.toml", "application/toml"),
        ("a.pdf", "application/pdf"),
        ("a.svg", "image/svg+xml"),
        ("a.png", "image/png"),
        ("a.jpg", "image/jpeg"),
        ("a.jpeg", "image/jpeg"),
        ("a.gif", "image/gif"),
        ("a.webp", "image/webp"),
        ("a.WEBP", "image/webp"),
    ];
    for (name, expected) in table {
        assert_eq!(
            mime_for_path(Path::new(name)),
            Some(expected),
            "extension {name}"
        );
    }
}

// Scenario: prompt-attachments > MIME type of a file > Extension that the table does not have
#[test]
fn unknown_extension_has_no_mime_type() {
    assert_eq!(mime_for_path(Path::new("src/main.rs")), None);
}

// Scenario: prompt-attachments > File address and paths with spaces > File name with a space
#[test]
fn file_name_with_space_percent_encodes_uri_and_keeps_raw_chip_and_name() {
    let mut state = state_with_index(&["my notes.md"]);
    typed(&mut state, "@my");
    state.update(key("enter"));

    assert_eq!(state.composer().chips()[0].label, "@my notes.md");
    let uri = file_uri(Path::new("/work/app/my notes.md"), false);
    assert_eq!(uri, "file:///work/app/my%20notes.md");

    state.update(key("enter"));
    let pending = state.take_pending_prompt().expect("pending prompt");
    assert_eq!(pending.targets[0].display_path, "my notes.md");
    state.update(Event::PromptResolved(Box::new(ResolvedPrompt {
        session: pending.session,
        draft: pending.draft,
        resolutions: vec![MentionResolution::Link {
            name: "my notes.md".into(),
            uri: uri.clone(),
            size: Some(42),
            mime_type: Some("text/markdown".into()),
        }],
    })));
    assert_eq!(
        take_prompt_blocks(&mut state),
        vec![ContentBlock::ResourceLink {
            name: "my notes.md".into(),
            title: None,
            description: None,
            uri,
            size: Some(42),
            mime_type: Some("text/markdown".into()),
        }]
    );
}

// Scenario: prompt-attachments > Order of the blocks > Chip between two texts
#[test]
fn chip_between_two_texts_emits_three_ordered_blocks() {
    let mut state = state_with_index(&["src/main.rs"]);
    typed(&mut state, "Explain @mai");
    state.update(key("enter"));
    // Accept added a trailing space; type `and fix it` right after it.
    typed(&mut state, "and fix it");
    state.update(key("enter"));

    let pending = state.take_pending_prompt().expect("pending prompt");
    state.update(Event::PromptResolved(Box::new(ResolvedPrompt {
        session: pending.session,
        draft: pending.draft,
        resolutions: vec![MentionResolution::Embedded {
            uri: "file:///work/app/src/main.rs".into(),
            mime_type: None,
            text: "fn main() {}".into(),
        }],
    })));
    assert_eq!(
        take_prompt_blocks(&mut state),
        vec![
            ContentBlock::Text("Explain ".into()),
            ContentBlock::Resource {
                uri: "file:///work/app/src/main.rs".into(),
                mime_type: None,
                body: ResourceBody::Text("fn main() {}".into()),
            },
            ContentBlock::Text(" and fix it".into()),
        ]
    );
}

// Scenario: prompt-attachments > Order of the blocks > Two chips with one space between them
#[test]
fn whitespace_only_text_between_two_chips_is_omitted() {
    let mut state = connected_state(Abilities {
        embedded_context: true,
        ..Abilities::default()
    });
    state.insert_chip(Chip::mention_entry(
        "a.rs",
        PathBuf::from("/work/app/a.rs"),
        false,
    ));
    typed(&mut state, " ");
    state.insert_chip(Chip::mention_entry(
        "b.rs",
        PathBuf::from("/work/app/b.rs"),
        false,
    ));
    typed(&mut state, " compare");
    state.update(key("enter"));

    let pending = state.take_pending_prompt().expect("pending prompt");
    state.update(Event::PromptResolved(Box::new(ResolvedPrompt {
        session: pending.session,
        draft: pending.draft,
        resolutions: vec![
            MentionResolution::Link {
                name: "a.rs".into(),
                uri: "file:///work/app/a.rs".into(),
                size: Some(10),
                mime_type: None,
            },
            MentionResolution::Link {
                name: "b.rs".into(),
                uri: "file:///work/app/b.rs".into(),
                size: Some(20),
                mime_type: None,
            },
        ],
    })));
    assert_eq!(
        take_prompt_blocks(&mut state),
        vec![
            ContentBlock::ResourceLink {
                name: "a.rs".into(),
                title: None,
                description: None,
                uri: "file:///work/app/a.rs".into(),
                size: Some(10),
                mime_type: None,
            },
            ContentBlock::ResourceLink {
                name: "b.rs".into(),
                title: None,
                description: None,
                uri: "file:///work/app/b.rs".into(),
                size: Some(20),
                mime_type: None,
            },
            ContentBlock::Text(" compare".into()),
        ]
    );
}

// Scenario: prompt-attachments > Order of the blocks > Paste chip next to a mention chip
#[test]
fn paste_chip_next_to_mention_chip_emits_text_then_file_block() {
    let mut state = connected_state(Abilities {
        embedded_context: true,
        ..Abilities::default()
    });
    let ten_lines = (1..=10)
        .map(|n| format!("l{n}"))
        .collect::<Vec<_>>()
        .join("\n");
    state.update(Event::Paste(ten_lines.clone()));
    state.insert_chip(Chip::mention_entry(
        "a.rs",
        PathBuf::from("/work/app/a.rs"),
        false,
    ));
    state.update(key("enter"));

    let pending = state.take_pending_prompt().expect("pending prompt");
    state.update(Event::PromptResolved(Box::new(ResolvedPrompt {
        session: pending.session,
        draft: pending.draft,
        resolutions: vec![MentionResolution::Embedded {
            uri: "file:///work/app/a.rs".into(),
            mime_type: None,
            text: "fn a() {}".into(),
        }],
    })));
    assert_eq!(
        take_prompt_blocks(&mut state),
        vec![
            ContentBlock::Text(ten_lines),
            ContentBlock::Resource {
                uri: "file:///work/app/a.rs".into(),
                mime_type: None,
                body: ResourceBody::Text("fn a() {}".into()),
            },
        ]
    );
}

// Scenario: prompt-attachments > File that is gone at the submit > One file is gone
#[test]
fn missing_file_at_submit_merges_plain_at_path_and_sets_footer() {
    let mut state = state_with_index(&["tmp.txt"]);
    typed(&mut state, "@tmp");
    state.update(key("enter"));
    typed(&mut state, "read it");
    state.update(key("enter"));

    let pending = state.take_pending_prompt().expect("pending prompt");
    state.update(Event::PromptResolved(Box::new(ResolvedPrompt {
        session: pending.session,
        draft: pending.draft,
        resolutions: vec![MentionResolution::NotFound],
    })));
    assert_eq!(
        take_prompt_blocks(&mut state),
        vec![ContentBlock::Text("@tmp.txt read it".into())]
    );
    assert_eq!(state.footer_message(), Some("File not found: tmp.txt"));
}

// Scenario: prompt-attachments > File that is gone at the submit > Three files are gone
#[test]
fn three_missing_files_at_submit_format_count_in_footer() {
    let mut state = connected_state(Abilities::default());
    for name in ["a.txt", "b.txt", "c.txt"] {
        state.insert_chip(Chip::mention_entry(
            name,
            PathBuf::from("/work/app").join(name),
            false,
        ));
        typed(&mut state, " ");
    }
    state.update(key("enter"));

    let pending = state.take_pending_prompt().expect("pending prompt");
    state.update(Event::PromptResolved(Box::new(ResolvedPrompt {
        session: pending.session,
        draft: pending.draft,
        resolutions: vec![
            MentionResolution::NotFound,
            MentionResolution::NotFound,
            MentionResolution::NotFound,
        ],
    })));
    assert_eq!(
        state.footer_message(),
        Some("File not found: a.txt and 2 more")
    );
}

// Scenario: prompt-attachments > Image from the clipboard > Image in the clipboard
#[test]
fn ctrl_v_attaches_clipboard_png_as_image_chip() {
    let mut state = connected_state(Abilities {
        image_prompt: true,
        ..Abilities::default()
    });
    state.update(key("ctrl+v"));
    assert!(state.take_clipboard_image_request());

    state.update(Event::ClipboardImage(ClipboardImageOutcome::Image(
        Arc::from(PNG_HEADER),
    )));
    assert_eq!(state.composer().display_text(), "[Image #1]");
    assert_eq!(state.footer_message(), None);
}

// Scenario: prompt-attachments > Image from the clipboard > Text in the clipboard
#[test]
fn ctrl_v_with_text_only_clipboard_shows_footer_and_leaves_draft() {
    let mut state = connected_state(Abilities {
        image_prompt: true,
        ..Abilities::default()
    });
    typed(&mut state, "keep");
    state.update(key("ctrl+v"));
    assert!(state.take_clipboard_image_request());

    state.update(Event::ClipboardImage(ClipboardImageOutcome::NoImage));
    assert_eq!(state.footer_message(), Some("No image in the clipboard"));
    assert_eq!(state.draft(), "keep");
}

// Scenario: prompt-attachments > Image formats > Clipboard with a TIFF image
#[test]
fn tiff_clipboard_image_is_rejected_as_unsupported() {
    assert_eq!(detect_image_mime(PNG_HEADER), Some("image/png"));
    assert_eq!(detect_image_mime(JPEG_HEADER), Some("image/jpeg"));
    assert_eq!(detect_image_mime(GIF_HEADER), Some("image/gif"));
    assert_eq!(detect_image_mime(WEBP_HEADER), Some("image/webp"));
    assert_eq!(detect_image_mime(TIFF_HEADER), None);

    let mut state = connected_state(Abilities {
        image_prompt: true,
        ..Abilities::default()
    });
    state.update(key("ctrl+v"));
    assert!(state.take_clipboard_image_request());

    state.update(Event::ClipboardImage(
        ClipboardImageOutcome::UnsupportedFormat,
    ));
    assert_eq!(state.footer_message(), Some("Not a supported image"));
    assert!(state.composer().is_empty());
}

// Scenario: prompt-attachments > Image chip > Two images
#[test]
fn two_attached_images_get_sequential_numbers() {
    let mut state = connected_state(Abilities {
        image_prompt: true,
        ..Abilities::default()
    });
    state.update(Event::ClipboardImage(ClipboardImageOutcome::Image(
        Arc::from(PNG_HEADER),
    )));
    state.update(Event::ClipboardImage(ClipboardImageOutcome::Image(
        Arc::from(JPEG_HEADER),
    )));
    assert_eq!(state.composer().display_text(), "[Image #1][Image #2]");
}

// Scenario: prompt-attachments > Image gates > Agent without the image capability
#[test]
fn image_paste_fails_when_agent_cannot_take_images() {
    let mut state = connected_state(Abilities {
        image_prompt: false,
        ..Abilities::default()
    });
    state.update(key("ctrl+v"));
    assert!(state.take_clipboard_image_request());

    state.update(Event::ClipboardImage(ClipboardImageOutcome::Image(
        Arc::from(PNG_HEADER),
    )));
    assert_eq!(
        state.footer_message(),
        Some("The agent does not take images")
    );
    assert!(state.composer().is_empty());
}

// Scenario: prompt-attachments > Image gates > Agent that is not connected
#[test]
fn image_paste_fails_while_connecting() {
    let mut state = State::default();
    assert_eq!(state.placeholder(), None);
    state.update(key("ctrl+v"));
    assert!(state.take_clipboard_image_request());

    state.update(Event::ClipboardImage(ClipboardImageOutcome::Image(
        Arc::from(PNG_HEADER),
    )));
    assert_eq!(
        state.footer_message(),
        Some("The agent does not take images")
    );
    assert!(state.composer().is_empty());
}

// Scenario: prompt-attachments > Image gates > Image over the limit
#[test]
fn image_over_limit_shows_rounded_mb_message() {
    let mut state = connected_state(Abilities {
        image_prompt: true,
        ..Abilities::default()
    });
    let mut big = Vec::with_capacity(7_654_321);
    big.extend_from_slice(PNG_HEADER);
    big.resize(7_654_321, 0);

    state.update(Event::ClipboardImage(ClipboardImageOutcome::Image(
        big.into(),
    )));
    assert_eq!(
        state.footer_message(),
        Some("Image too large (7.3 MB, limit 5 MB)")
    );
    assert!(state.composer().is_empty());
}

// Scenario: prompt-attachments > Size text of an image > Image just over the limit
#[test]
fn image_one_byte_over_limit_rounds_up_to_one_decimal() {
    assert_eq!(format_image_mb(5_242_880), "5");
    assert_eq!(format_image_mb(5_242_881), "5.1");

    let mut state = connected_state(Abilities {
        image_prompt: true,
        ..Abilities::default()
    });
    state.update(Event::PastedPath(PastedPathOutcome::Image {
        mime_type: "image/png".into(),
        size: 5_242_881,
        data: None,
    }));
    assert_eq!(
        state.footer_message(),
        Some("Image too large (5.1 MB, limit 5 MB)")
    );
}

// Scenario: prompt-attachments > Pasted path of an image > Image file dropped on the terminal
#[test]
fn dropped_image_path_attaches_image_chip_without_text() {
    let mut state = connected_state(Abilities {
        image_prompt: true,
        ..Abilities::default()
    });
    state.update(Event::Paste("/tmp/shot.png".into()));
    let req = state.take_paste_request().expect("paste request");
    assert_eq!(req.path, PathBuf::from("/tmp/shot.png"));

    state.update(Event::PastedPath(PastedPathOutcome::Image {
        mime_type: "image/png".into(),
        size: PNG_HEADER.len() as u64,
        data: Some(Arc::from(PNG_HEADER)),
    }));
    assert_eq!(state.composer().display_text(), "[Image #1]");
    assert!(!state.draft().contains("/tmp/shot.png"));
}

// Scenario: prompt-attachments > Pasted path of an image > Dropped image and an agent without the capability
#[test]
fn dropped_image_without_capability_shows_footer_and_leaves_draft() {
    let mut state = connected_state(Abilities {
        image_prompt: false,
        ..Abilities::default()
    });
    state.update(Event::Paste("/tmp/shot.png".into()));
    let _ = state.take_paste_request().expect("paste request");

    state.update(Event::PastedPath(PastedPathOutcome::Image {
        mime_type: "image/png".into(),
        size: PNG_HEADER.len() as u64,
        data: Some(Arc::from(PNG_HEADER)),
    }));
    assert_eq!(
        state.footer_message(),
        Some("The agent does not take images")
    );
    assert!(state.composer().is_empty());
}

// Scenario: prompt-attachments > Path cleaning of a paste > Path cleaning table
#[test]
fn path_cleaning_handles_quotes_file_uri_and_backslash_escapes() {
    assert_eq!(
        clean_pasted_path("'/tmp/my shot.png'"),
        Some(PathBuf::from("/tmp/my shot.png"))
    );
    assert_eq!(
        clean_pasted_path("\"/tmp/my shot.png\""),
        Some(PathBuf::from("/tmp/my shot.png"))
    );
    assert_eq!(
        clean_pasted_path("file:///tmp/my%20shot.png"),
        Some(PathBuf::from("/tmp/my shot.png"))
    );
    assert_eq!(
        clean_pasted_path(r"/tmp/my\ shot.png"),
        Some(PathBuf::from("/tmp/my shot.png"))
    );
    assert_eq!(
        clean_pasted_path("  '/tmp/my shot.png'  "),
        Some(PathBuf::from("/tmp/my shot.png"))
    );
}

// Scenario: prompt-attachments > Path cleaning of a paste > Two dropped files
#[test]
fn two_dropped_files_stay_plain_text() {
    let mut state = connected_state(Abilities {
        image_prompt: true,
        ..Abilities::default()
    });
    state.update(Event::Paste("/tmp/a.png /tmp/b.png".into()));
    if let Some(req) = state.take_paste_request() {
        // The combined string is not an existing single file on disk.
        state.update(Event::PastedPath(PastedPathOutcome::NotFound {
            raw: req.raw,
        }));
    }
    assert_eq!(state.draft(), "/tmp/a.png /tmp/b.png");
    assert!(state.composer().chips().is_empty());
}

// Scenario: prompt-attachments > Path cleaning of a paste > Relative path
#[test]
fn relative_pasted_path_stays_plain_text() {
    assert_eq!(clean_pasted_path("shot.png"), None);
    let mut state = connected_state(Abilities {
        image_prompt: true,
        ..Abilities::default()
    });
    state.update(Event::Paste("shot.png".into()));
    assert!(state.take_paste_request().is_none());
    assert_eq!(state.draft(), "shot.png");
}

// Scenario: prompt-attachments > Pasted path of a different file > Dropped file of the project
#[test]
fn dropped_project_file_becomes_mention_chip() {
    let mut state = connected_state(Abilities::default());
    state.update(Event::Paste("/work/app/src/main.rs".into()));
    let req = state.take_paste_request().expect("paste request");
    state.update(Event::PastedPath(PastedPathOutcome::File {
        raw: req.raw,
        path: req.path,
        is_dir: false,
    }));
    assert_eq!(state.composer().display_text(), "@src/main.rs");
    assert_eq!(state.composer().chips().len(), 1);
}

// Scenario: prompt-attachments > Pasted path of a different file > Dropped file outside the project
#[test]
fn dropped_file_outside_project_stays_plain_text() {
    let mut state = connected_state(Abilities::default());
    state.update(Event::Paste("/etc/hosts".into()));
    let req = state.take_paste_request().expect("paste request");
    state.update(Event::PastedPath(PastedPathOutcome::File {
        raw: req.raw,
        path: req.path,
        is_dir: false,
    }));
    assert_eq!(state.draft(), "/etc/hosts");
    assert!(state.composer().chips().is_empty());
}

// Scenario: prompt-attachments > Pasted path of a different file > Path of a file that does not exist
#[test]
fn nonexistent_pasted_path_stays_plain_text() {
    let mut state = connected_state(Abilities::default());
    state.update(Event::Paste("/work/app/none.rs".into()));
    let req = state.take_paste_request().expect("paste request");
    state.update(Event::PastedPath(PastedPathOutcome::NotFound {
        raw: req.raw,
    }));
    assert_eq!(state.draft(), "/work/app/none.rs");
    assert!(state.composer().chips().is_empty());
}

// Scenario: prompt-attachments > Chips in the stash and in the history > Image across the stash
#[test]
fn image_chip_keeps_its_bytes_across_stash_and_sends_image_block() {
    let mut state = connected_state(Abilities {
        image_prompt: true,
        ..Abilities::default()
    });
    state.update(Event::ClipboardImage(ClipboardImageOutcome::Image(
        Arc::from(PNG_HEADER),
    )));
    state.update(key("ctrl+s"));
    assert!(state.composer().is_empty());
    state.update(key("ctrl+s"));
    state.update(key("enter"));

    let blocks = take_prompt_blocks(&mut state);
    assert_eq!(
        blocks,
        vec![ContentBlock::Image {
            mime_type: "image/png".into(),
            size: PNG_HEADER.len() as u64,
            data: Some(Arc::from(PNG_HEADER)),
        }]
    );
}

// Scenario: prompt-attachments > Chips in the stash and in the history > Prompt from the history
#[test]
fn image_prompt_recalled_from_history_sends_only_plain_text() {
    let mut state = connected_state(Abilities {
        image_prompt: true,
        ..Abilities::default()
    });
    typed(&mut state, "look ");
    state.update(Event::ClipboardImage(ClipboardImageOutcome::Image(
        Arc::from(PNG_HEADER),
    )));
    state.update(key("enter"));
    let _ = take_prompt_blocks(&mut state);
    return_to_idle(&mut state);

    state.update(key("up"));
    assert_eq!(state.draft(), "look [Image #1]");
    assert!(state.composer().chips().is_empty());

    state.update(key("enter"));
    assert_eq!(
        take_prompt_blocks(&mut state),
        vec![ContentBlock::Text("look [Image #1]".into())]
    );
}

// Scenario: prompt-attachments > Chips in the stash and in the history > Mention from the history
#[test]
fn mention_recalled_from_history_sends_only_plain_text() {
    let mut state = state_with_index(&["notes.md"]);
    typed(&mut state, "@notes");
    state.update(key("enter"));
    state.update(key("enter"));
    let pending = state.take_pending_prompt().expect("pending prompt");
    state.update(Event::PromptResolved(Box::new(ResolvedPrompt {
        session: pending.session,
        draft: pending.draft,
        resolutions: vec![MentionResolution::Embedded {
            uri: "file:///work/app/notes.md".into(),
            mime_type: Some("text/markdown".into()),
            text: "hi".into(),
        }],
    })));
    let _ = take_prompt_blocks(&mut state);
    return_to_idle(&mut state);

    state.update(key("up"));
    assert!(state.composer().chips().is_empty());
    state.update(key("enter"));
    assert!(state.take_pending_prompt().is_none());
    let blocks = take_prompt_blocks(&mut state);
    assert_eq!(blocks.len(), 1);
    assert!(matches!(&blocks[0], ContentBlock::Text(text) if text.contains("@notes.md")));
}

// Scenario: prompt-attachments > Chips in a slash command > Agent command with a mention
#[test]
fn agent_slash_command_with_mention_sends_text_and_file_block() {
    let mut state = state_with_index(&["notes.md"]);
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: None,
        update: SessionUpdate::Commands(vec![AdvertisedCommand {
            name: "web".into(),
            description: "Search web".into(),
            hint: None,
            skill: false,
        }]),
    })));
    typed(&mut state, "/web summary of @notes");
    state.update(key("enter"));
    state.update(key("enter"));

    let pending = state.take_pending_prompt().expect("pending prompt");
    state.update(Event::PromptResolved(Box::new(ResolvedPrompt {
        session: pending.session,
        draft: pending.draft,
        resolutions: vec![MentionResolution::Embedded {
            uri: "file:///work/app/notes.md".into(),
            mime_type: Some("text/markdown".into()),
            text: "body".into(),
        }],
    })));
    assert_eq!(
        take_prompt_blocks(&mut state),
        vec![
            ContentBlock::Text("/web summary of ".into()),
            ContentBlock::Resource {
                uri: "file:///work/app/notes.md".into(),
                mime_type: Some("text/markdown".into()),
                body: ResourceBody::Text("body".into()),
            },
        ]
    );
}

// Scenario: prompt-attachments > Chips in a slash command > Client command with a mention
#[test]
fn client_slash_command_uses_chip_text_as_argument_and_reads_no_file() {
    let mut state = connected_state(Abilities {
        rename_session: true,
        ..Abilities::default()
    });
    typed(&mut state, "/rename ");
    state.insert_chip(Chip::mention_entry(
        "notes.md",
        PathBuf::from("/work/app/notes.md"),
        false,
    ));
    state.update(key("enter"));

    assert!(state.take_pending_prompt().is_none());
    assert_eq!(
        state.take_commands(),
        vec![ModelCommand::SetTitle {
            session: "s1".into(),
            title: "@notes.md".into(),
        }]
    );
}

// Scenario: prompt-attachments > Only the user attaches > Suggestion with a mention text
#[test]
fn accepted_suggestion_with_at_path_is_plain_text_and_reads_no_file() {
    let mut state = connected_state(Abilities {
        embedded_context: true,
        ..Abilities::default()
    });
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: None,
        update: SessionUpdate::Suggestions(vec![vec![ContentBlock::Text(
            "Read @secrets.env".into(),
        )]]),
    })));
    state.update(key("tab"));
    assert!(state.mention_list().is_none());
    assert!(state.composer().chips().is_empty());

    state.update(key("enter"));
    assert!(state.take_pending_prompt().is_none());
    assert_eq!(
        take_prompt_blocks(&mut state),
        vec![ContentBlock::Text("Read @secrets.env".into())]
    );
}

// Scenario: prompt-attachments > Only the user attaches > Pasted mention text
#[test]
fn pasted_mention_text_stays_plain_text_with_no_popup() {
    let mut state = state_with_index(&["src/main.rs"]);
    state.update(Event::Paste("see @src/main.rs".into()));
    assert!(state.take_paste_request().is_none());
    assert_eq!(state.draft(), "see @src/main.rs");
    assert!(state.mention_list().is_none());
    assert!(state.composer().chips().is_empty());
}

#[test]
fn design_limits_apply_by_default() {
    let settings = Settings::default();
    assert_eq!(settings.attachments.embed, Embed::Auto);
    assert_eq!(settings.attachments.embed_max_bytes, 262_144);
    assert_eq!(settings.attachments.image_max_bytes, 5_242_880);
    assert_eq!(INDEX_LIMIT, 100_000);
    assert_eq!(TOO_MANY_FILES_BANNER, "Too many files · type a longer path");
    assert!(run("mention.complete") == Event::Run(action::action("mention.complete").unwrap()));
}
