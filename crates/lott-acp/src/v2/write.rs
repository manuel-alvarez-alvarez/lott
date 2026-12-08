//! The values that `lott` writes in ACP v2 messages. The values that v1 and
//! v2 share stay in the v1 module.

use std::path::{Path, PathBuf};

use agent_client_protocol::v2::schema::IdempotencyKey;
use lott_core::Abilities;
use serde_json::{Value, json};

use crate::v1::write as shared;

/// The `params` of the `initialize` request. They have no `_meta`.
pub(crate) fn initialize() -> Value {
    json!({
        "protocolVersion": 2,
        "info": { "name": "lott", "version": env!("CARGO_PKG_VERSION") },
        "capabilities": {
            "auth": { "terminal": {} },
            "elicitation": { "form": {}, "url": {} },
            "session": { "promptSuggestions": {} }
        }
    })
}

/// The `params` of `session/resume` that opens a stored session with a
/// replay from the start.
pub(crate) fn resume(
    abilities: &Abilities,
    session: &str,
    cwd: &Path,
    additional: &[PathBuf],
    servers: &[Value],
) -> Value {
    let mut params = shared::setup(abilities, Some(session), cwd, additional, servers);
    params["replayFrom"] = json!({ "type": "start" });
    params
}

/// A new key for one `session/prompt` request: a random UUID in lower case.
pub(crate) fn idempotency_key() -> String {
    IdempotencyKey::generate().as_str().to_ascii_lowercase()
}
