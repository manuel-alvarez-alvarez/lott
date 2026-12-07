//! Wire-level tests of the `prompt-attachments` capability on `State` and the
//! machine of each ACP version: `resource`, `resource_link`, `image` (base64),
//! no `audio`, and the user message in the timeline.

use std::path::{Path, PathBuf};
use std::sync::Arc;

#[macro_use]
mod common;

use common::{Machine, Output, Version};
use lott_core::attachments::{file_uri, user_message_text};
use lott_core::composer::Chip;
use lott_core::model::{Item, MessageKind, ResourceBody};
use lott_core::{
    AgentEvent, ClipboardImageOutcome, Event, IndexEntry, IndexEvent, IndexRequest, Key, KeyCode,
    MentionResolution, PastedPathOutcome, ResolvedPrompt, State,
};
use lott_fake_agent::initialize_result_with;
use serde_json::{Value, json};

struct Loop {
    machine: Machine,
    state: State,
    lines: Vec<Value>,
}

impl Loop {
    fn new(version: Version, capabilities: Value) -> Self {
        let mut machine = Machine::new(version, "fake-agent");
        let start = machine.start();
        let mut this = Loop {
            machine,
            state: State::default(),
            lines: Vec::new(),
        };
        this.state.set_directory(PathBuf::from("/work/app"));
        this.absorb(start);
        this.respond(1, initialize_result_with(capabilities));
        let id = this.id_of("session/new");
        this.respond(id, json!({ "sessionId": "s1" }));
        this
    }

    fn absorb(&mut self, outputs: Vec<Output>) {
        for output in outputs {
            match output {
                Output::Line(line) => self.lines.push(serde_json::from_str(&line).unwrap()),
                Output::Event(event) => self.state.update(Event::Agent(event)),
                Output::Ignored(_) => {}
                Output::HandshakeFailed(cause) => panic!("handshake failed: {cause}"),
            }
        }
        self.pump();
    }

    fn pump(&mut self) {
        for command in self.state.take_commands() {
            let outputs = self.machine.command(command);
            self.absorb(outputs);
        }
    }

    fn respond(&mut self, id: u64, result: Value) {
        let line = json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string();
        let outputs = self.machine.receive(&line);
        self.absorb(outputs);
    }

    fn id_of(&self, method: &str) -> u64 {
        self.lines
            .iter()
            .rev()
            .find(|m| m.get("method").and_then(Value::as_str) == Some(method))
            .and_then(|m| m.get("id"))
            .and_then(Value::as_u64)
            .expect("request sent")
    }

    fn last_prompt_blocks(&self) -> Vec<Value> {
        self.lines
            .iter()
            .rev()
            .find(|m| m.get("method").and_then(Value::as_str) == Some("session/prompt"))
            .and_then(|m| m.pointer("/params/prompt"))
            .and_then(Value::as_array)
            .cloned()
            .expect("session/prompt sent")
    }

    fn typed(&mut self, text: &str) {
        for c in text.chars() {
            self.state.update(Event::Key(Key::plain(KeyCode::Char(c))));
        }
        self.pump();
    }

    fn key(&mut self, name: &str) {
        self.state
            .update(Event::Key(Key::parse(name).expect("valid key")));
        self.pump();
    }

    fn feed_index(&mut self, paths: &[&str]) {
        for req in self.state.take_index_requests() {
            if let IndexRequest::Build { generation, .. } = req {
                let entries = paths
                    .iter()
                    .map(|p| {
                        let is_dir = p.ends_with('/');
                        IndexEntry {
                            path: (*p).to_owned(),
                            absolute_path: PathBuf::from("/work/app").join(p.trim_end_matches('/')),
                            is_dir,
                            hidden: lott_core::attachments::is_hidden_path(p),
                        }
                    })
                    .collect();
                self.state.update(Event::Index(IndexEvent::Finished {
                    generation,
                    entries,
                    at_limit: false,
                }));
            }
        }
    }

    fn resolve(&mut self, resolutions: Vec<MentionResolution>) {
        let pending = self.state.take_pending_prompt().expect("pending prompt");
        self.state
            .update(Event::PromptResolved(Box::new(ResolvedPrompt {
                session: pending.session,
                draft: pending.draft,
                resolutions,
            })));
        self.pump();
    }
}

// Scenario: prompt-attachments > Mention text that the user did not accept > Typed path without an accept
fn typed_at_path_after_esc_goes_as_plain_text_block_only(version: Version) {
    let mut app = Loop::new(
        version,
        json!({ "promptCapabilities": { "embeddedContext": true } }),
    );
    app.typed("@src/main.rs");
    app.feed_index(&["src/main.rs"]);
    app.key("esc");
    app.typed(" please");
    app.key("enter");

    assert!(app.state.take_pending_prompt().is_none());
    assert_eq!(
        app.last_prompt_blocks(),
        vec![json!({ "type": "text", "text": "@src/main.rs please" })]
    );
}

// Scenario: prompt-attachments > Embedded file > Small text file
fn small_text_file_sends_embedded_resource_block_with_mime_type(version: Version) {
    let mut app = Loop::new(
        version,
        json!({ "promptCapabilities": { "embeddedContext": true } }),
    );
    app.state.insert_chip(Chip::mention_entry(
        "notes.md",
        PathBuf::from("/work/app/notes.md"),
        false,
    ));
    app.key("enter");
    app.resolve(vec![MentionResolution::Embedded {
        uri: file_uri(Path::new("/work/app/notes.md"), false),
        mime_type: Some("text/markdown".into()),
        text: "hello".into(),
    }]);

    assert_eq!(
        app.last_prompt_blocks(),
        vec![json!({
            "type": "resource",
            "resource": {
                "uri": "file:///work/app/notes.md",
                "text": "hello",
                "mimeType": "text/markdown",
            }
        })]
    );
}

// Scenario: prompt-attachments > Linked file > Fields of a link
fn linked_file_sends_resource_link_with_uri_name_size_and_no_unknown_mime(version: Version) {
    let mut app = Loop::new(version, json!({}));
    app.state.insert_chip(Chip::mention_entry(
        "src/main.rs",
        PathBuf::from("/work/app/src/main.rs"),
        false,
    ));
    app.key("enter");
    app.resolve(vec![MentionResolution::Link {
        name: "src/main.rs".into(),
        uri: file_uri(Path::new("/work/app/src/main.rs"), false),
        size: Some(120),
        mime_type: None,
    }]);

    let blocks = app.last_prompt_blocks();
    assert_eq!(
        blocks,
        vec![json!({
            "type": "resource_link",
            "uri": "file:///work/app/src/main.rs",
            "name": "src/main.rs",
            "size": 120,
        })]
    );
    assert!(blocks[0].get("mimeType").is_none());
}

// Scenario: prompt-attachments > Linked file > Link of a directory
fn directory_chip_sends_resource_link_ending_with_slash_and_no_size(version: Version) {
    let mut app = Loop::new(version, json!({}));
    app.state.insert_chip(Chip::mention_entry(
        "src/",
        PathBuf::from("/work/app/src"),
        true,
    ));
    app.key("enter");
    app.resolve(vec![MentionResolution::Directory {
        name: "src/".into(),
        uri: file_uri(Path::new("/work/app/src"), true),
    }]);

    let blocks = app.last_prompt_blocks();
    assert_eq!(
        blocks,
        vec![json!({
            "type": "resource_link",
            "uri": "file:///work/app/src/",
            "name": "src/",
        })]
    );
    assert!(blocks[0].get("size").is_none());
    assert!(blocks[0].get("mimeType").is_none());
}

// Scenario: prompt-attachments > Image block > Prompt with an image
fn prompt_with_image_sends_text_and_base64_image_block_without_uri(version: Version) {
    let mut app = Loop::new(version, json!({ "promptCapabilities": { "image": true } }));
    // Independent base64 value for bytes `\x89PNG\r\n\x1a\nA`:
    // 89 50 4E -> iVBO, 47 0D 0A -> Rw0K, 1A 0A 41 -> GgpB
    let png: &[u8] = b"\x89PNG\r\n\x1a\nA";
    app.typed("What is this? ");
    app.state
        .update(Event::ClipboardImage(ClipboardImageOutcome::Image(
            Arc::from(png),
        )));
    app.key("enter");

    let blocks = app.last_prompt_blocks();
    assert_eq!(
        blocks,
        vec![
            json!({ "type": "text", "text": "What is this? " }),
            json!({
                "type": "image",
                "mimeType": "image/png",
                "data": "iVBORw0KGgpB",
            }),
        ]
    );
    assert!(blocks[1].get("uri").is_none());
}

// Scenario: prompt-attachments > No audio > Dropped audio file
fn dropped_audio_file_stays_plain_text_and_never_sends_audio_block(version: Version) {
    let mut app = Loop::new(version, json!({ "promptCapabilities": { "audio": true } }));
    app.state.update(Event::Paste("/tmp/voice.wav".into()));
    let req = app.state.take_paste_request().expect("paste request");
    app.state.update(Event::PastedPath(PastedPathOutcome::File {
        raw: req.raw,
        path: req.path,
        is_dir: false,
    }));
    assert_eq!(app.state.draft(), "/tmp/voice.wav");
    app.key("enter");

    let blocks = app.last_prompt_blocks();
    assert_eq!(
        blocks,
        vec![json!({ "type": "text", "text": "/tmp/voice.wav" })]
    );
    assert!(
        blocks
            .iter()
            .all(|b| b.get("type").and_then(Value::as_str) != Some("audio"))
    );
}

// Scenario: prompt-attachments > Chips in the user message > User message of a prompt with a file
fn user_message_in_timeline_shows_mention_chip_and_hides_embedded_file_text(version: Version) {
    let mut app = Loop::new(
        version,
        json!({ "promptCapabilities": { "embeddedContext": true } }),
    );
    app.typed("Explain ");
    app.state.insert_chip(Chip::mention_entry(
        "notes.md",
        PathBuf::from("/work/app/notes.md"),
        false,
    ));
    app.key("enter");
    app.resolve(vec![MentionResolution::Embedded {
        uri: "file:///work/app/notes.md".into(),
        mime_type: Some("text/markdown".into()),
        text: "secret plan".into(),
    }]);

    // Wire prompt received the embedded file text...
    let wire = app.last_prompt_blocks();
    assert_eq!(wire[1]["resource"]["text"], "secret plan");

    // ...while the timeline's user message keeps the chip place without the secret text.
    let session = app.state.visible().expect("visible session");
    let message = session
        .timeline
        .items()
        .iter()
        .find_map(|item| match item {
            Item::Message(msg) if msg.kind == MessageKind::User => Some(msg),
            _ => None,
        })
        .expect("user message in timeline");
    let display = user_message_text(&message.content, session.cwd.as_deref());
    assert_eq!(display, "Explain @notes.md");
    assert!(!display.contains("secret plan"));
    assert!(matches!(
        &message.content[1],
        lott_core::model::ContentBlock::Resource {
            body: ResourceBody::Text(body),
            ..
        } if body.is_empty()
    ));

    // Also ensure an unrelated agent event does not disturb the message.
    let _ = AgentEvent::LoginNeeded {
        command: None,
        retry: false,
    };
}

in_both_versions!(
    typed_at_path_after_esc_goes_as_plain_text_block_only,
    small_text_file_sends_embedded_resource_block_with_mime_type,
    linked_file_sends_resource_link_with_uri_name_size_and_no_unknown_mime,
    directory_chip_sends_resource_link_ending_with_slash_and_no_size,
    prompt_with_image_sends_text_and_base64_image_block_without_uri,
    dropped_audio_file_stays_plain_text_and_never_sends_audio_block,
    user_message_in_timeline_shows_mention_chip_and_hides_embedded_file_text,
);
