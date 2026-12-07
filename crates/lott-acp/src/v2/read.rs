//! Tolerant readers of ACP v2 values.
//!
//! The readers of the values that v1 and v2 share stay in the v1 module.
//! A reader here returns `None` for a malformed value, and never fails on an
//! unknown part.

use std::path::PathBuf;

use lott_core::model::{
    AdvertisedCommand, BackgroundWork, ConfigOption, ConfigValue, Field, FileChange, Patch,
    PatchDiff, SelectGroup, SelectValue, StateReport, StopReason, TerminalExit, TerminalSize,
    TerminalUpdate, ToolCallUpdate, ToolContent, ToolKind, ToolStatus,
};
use lott_core::{AuthKind, AuthMethod};
use serde_json::Value;

use crate::v1::read::{
    self as shared, Object, has_object, list, location, object, patch, reported_state, string, text,
};

/// A `tool_call_update`: absent keeps, `null` clears, a value replaces.
/// `flawed` marks a list item that `lott` dropped.
pub(crate) fn tool_call(update: &Object, flawed: &mut bool) -> Option<ToolCallUpdate> {
    let id = string(update, "toolCallId")?;
    let json_text = |value: &Value| Some(value.to_string());
    Some(ToolCallUpdate {
        id: id.into(),
        title: patch(update, "title", text),
        name: patch(update, "name", text),
        kind: patch(update, "kind", tool_kind),
        status: patch(update, "status", tool_status),
        content: patch(update, "content", |c| list(c, flawed, tool_content)),
        locations: patch(update, "locations", |l| list(l, flawed, |i, _| location(i))),
        raw_input: patch(update, "rawInput", json_text),
        raw_output: patch(update, "rawOutput", json_text),
        can_cancel: patch(update, "capabilities", can_cancel),
    })
}

/// Whether a `capabilities` object lets `lott` stop the work.
pub(crate) fn can_cancel(value: &Value) -> Option<bool> {
    value.as_object().map(|c| has_object(c, "cancel"))
}

/// The kind of a tool call. An unknown kind keeps its text.
pub(crate) fn tool_kind(value: &Value) -> Option<ToolKind> {
    let kind = value.as_str()?;
    Some(match shared::tool_kind(value)? {
        ToolKind::Other if kind != "other" => ToolKind::Unknown(kind.to_owned()),
        known => known,
    })
}

/// The status of a tool call. An unknown status is `in_progress`.
pub(crate) fn tool_status(value: &Value) -> Option<ToolStatus> {
    Some(match value.as_str()? {
        "pending" => ToolStatus::Pending,
        "paused" => ToolStatus::Paused,
        "completed" => ToolStatus::Completed,
        "failed" => ToolStatus::Failed,
        "cancelled" => ToolStatus::Cancelled,
        _ => ToolStatus::InProgress,
    })
}

/// One content item of a tool call. A `diff` holds file changes and a patch.
/// A change with no path is dropped, and sets `flawed`.
pub(crate) fn tool_content(value: &Value, flawed: &mut bool) -> Option<ToolContent> {
    let item = value.as_object()?;
    if item.get("type")?.as_str()? != "diff" {
        return shared::tool_content(value);
    }
    let mut changes = Vec::new();
    for change in item.get("changes")?.as_array()? {
        match file_change(change) {
            Some(change) => changes.push(change),
            None => *flawed = true,
        }
    }
    let patch = match item.get("patch") {
        None | Some(Value::Null) => None,
        Some(patch) => {
            let patch = patch.as_object()?;
            Some(Patch {
                format: string(patch, "format")?,
                text: string(patch, "text")?,
            })
        }
    };
    Some(ToolContent::Patch(PatchDiff { changes, patch }))
}

fn file_change(value: &Value) -> Option<FileChange> {
    let change = value.as_object()?;
    Some(FileChange {
        operation: string(change, "operation")?,
        path: PathBuf::from(string(change, "path")?),
        old_path: string(change, "oldPath").map(PathBuf::from),
        file_type: string(change, "fileType"),
        mime_type: string(change, "mimeType"),
    })
}

/// A `terminal_update`. `output.data` is a snapshot in base64.
pub(crate) fn terminal(update: &Object) -> Option<TerminalUpdate> {
    let id = string(update, "terminalId")?;
    let size = |value: &Value| {
        let size = value.as_object()?;
        let number = |key| {
            size.get(key)
                .and_then(Value::as_u64)
                .and_then(|n| u16::try_from(n).ok())
        };
        Some(TerminalSize {
            cols: number("cols")?,
            rows: number("rows")?,
        })
    };
    let output = |value: &Value| decode_base64(value.as_object()?.get("data")?.as_str()?);
    Some(TerminalUpdate {
        id: id.into(),
        command: patch(update, "command", text),
        cwd: patch(update, "cwd", |v| text(v).map(PathBuf::from)),
        size: patch(update, "size", size),
        output: patch(update, "output", output),
        exit: patch(update, "exitStatus", exit_status),
        can_cancel: patch(update, "capabilities", can_cancel),
    })
}

fn exit_status(value: &Value) -> Option<TerminalExit> {
    let exit = value.as_object()?;
    Some(TerminalExit {
        code: exit
            .get("exitCode")
            .and_then(Value::as_i64)
            .and_then(|code| i32::try_from(code).ok()),
        signal: string(exit, "signal"),
    })
}

/// Decode standard RFC 4648 base64. Padding is optional. Return `None` for
/// a character outside the alphabet.
pub(crate) fn decode_base64(data: &str) -> Option<Vec<u8>> {
    let data = data.trim_end_matches('=');
    let mut bytes = Vec::with_capacity(data.len() * 3 / 4);
    let mut buffer = 0u32;
    let mut bits = 0;
    for byte in data.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        buffer = (buffer << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push(((buffer >> bits) & 0xFF) as u8);
        }
    }
    // One character alone cannot hold a whole byte.
    (bits < 6).then_some(bytes)
}

/// A `state_update`. `None`: the update has no `state`.
///
/// An absent or `null` stop reason is not reported. The stop reason `error`
/// takes the `error` object of the update.
pub(crate) fn state(update: &Object, flawed: &mut bool) -> Option<StateReport> {
    let state = reported_state(&string(update, "state")?);
    let stop_reason = string(update, "stopReason").map(|stop| match shared::stop_reason(&stop) {
        StopReason::Error(None) => StopReason::Error(
            update
                .get("error")
                .filter(|e| e.is_object())
                .map(shared::error),
        ),
        other => other,
    });
    let background = match update.get("background") {
        None | Some(Value::Null) => None,
        Some(items) => list(items, flawed, |item, _| background(item)),
    };
    Some(StateReport {
        state,
        stop_reason,
        background,
    })
}

fn background(value: &Value) -> Option<BackgroundWork> {
    let item = value.as_object()?;
    let id = |key| string(item, key);
    Some(match item.get("type")?.as_str()? {
        "terminal" => BackgroundWork::Terminal(id("terminalId")?.into()),
        "tool_call" => BackgroundWork::ToolCall(id("toolCallId")?.into()),
        "subagent" => BackgroundWork::Subagent(id("sessionId")?.into()),
        other => BackgroundWork::Other(other.to_owned()),
    })
}

/// One config option: its ID in `configId`. An option of an unknown type is dropped.
pub(crate) fn config_option(value: &Value, flawed: &mut bool) -> Option<ConfigOption> {
    let option = value.as_object()?;
    let value = match option.get("type")?.as_str()? {
        "select" => ConfigValue::Select {
            current: string(option, "currentValue")?,
            values: select_values(option.get("options")?, flawed)?,
        },
        "boolean" => ConfigValue::Boolean(option.get("currentValue")?.as_bool()?),
        _ => return None,
    };
    Some(ConfigOption {
        id: string(option, "configId")?,
        name: string(option, "name")?,
        description: string(option, "description"),
        category: string(option, "category"),
        value,
    })
}

/// The values of a select option: a list of values or a list of groups with `groupId`.
fn select_values(value: &Value, flawed: &mut bool) -> Option<Vec<SelectValue>> {
    let mut values = Vec::new();
    for item in value.as_array()? {
        let Some(item) = item.as_object() else {
            *flawed = true;
            continue;
        };
        if item.contains_key("groupId") {
            let (Some(id), Some(name), Some(members)) = (
                string(item, "groupId"),
                string(item, "name"),
                item.get("options").and_then(Value::as_array),
            ) else {
                *flawed = true;
                continue;
            };
            let group = SelectGroup { id, name };
            for member in members {
                match select_value(member, Some(&group)) {
                    Some(value) => values.push(value),
                    None => *flawed = true,
                }
            }
        } else {
            match select_value(&Value::Object(item.clone()), None) {
                Some(value) => values.push(value),
                None => *flawed = true,
            }
        }
    }
    Some(values)
}

fn select_value(value: &Value, group: Option<&SelectGroup>) -> Option<SelectValue> {
    let item = value.as_object()?;
    Some(SelectValue {
        id: string(item, "value")?,
        name: string(item, "name")?,
        description: string(item, "description"),
        group: group.cloned(),
    })
}

/// One entry of `availableCommands`. `Ok(None)`: an entry of a type that is
/// not `command`, which `lott` does not show. `Err(())`: a malformed entry.
pub(crate) fn command(value: &Value) -> Result<Option<AdvertisedCommand>, ()> {
    let entry = value.as_object().ok_or(())?;
    if entry.get("type").and_then(Value::as_str).ok_or(())? != "command" {
        return Ok(None);
    }
    let hint = object(entry, "input")
        .filter(|input| input.get("type").and_then(Value::as_str) == Some("text"))
        .and_then(|input| string(input, "hint"));
    Ok(Some(AdvertisedCommand {
        name: string(entry, "name").ok_or(())?,
        description: string(entry, "description").ok_or(())?,
        hint,
    }))
}

/// The agent commands of a list. A malformed entry sets `flawed`.
pub(crate) fn commands(value: &Value, flawed: &mut bool) -> Option<Vec<AdvertisedCommand>> {
    let mut kept = Vec::new();
    for entry in value.as_array()? {
        match command(entry) {
            Ok(Some(command)) => kept.push(command),
            Ok(None) => {}
            Err(()) => *flawed = true,
        }
    }
    Some(kept)
}

/// One auth method: its ID in `methodId`. A method of an unknown type is
/// `None`: `lott` does not offer it. A malformed argument or environment
/// entry is dropped, and sets `flawed`.
pub(crate) fn auth_method(value: &Value, flawed: &mut bool) -> Option<AuthMethod> {
    let method = value.as_object()?;
    let kind = match method.get("type") {
        None | Some(Value::Null) => AuthKind::Agent,
        Some(kind) => match kind.as_str()? {
            "agent" => AuthKind::Agent,
            "terminal" => AuthKind::Terminal {
                args: method
                    .get("args")
                    .and_then(|args| list(args, flawed, |arg, _| text(arg)))
                    .unwrap_or_default(),
                env: method
                    .get("env")
                    .and_then(|env| list(env, flawed, |entry, _| env_entry(entry)))
                    .unwrap_or_default(),
            },
            _ => return None,
        },
    };
    Some(AuthMethod {
        id: string(method, "methodId")?,
        name: string(method, "name")?,
        description: string(method, "description"),
        kind,
    })
}

/// One entry of an environment list: an object with `name` and `value`.
fn env_entry(value: &Value) -> Option<(String, String)> {
    let entry = value.as_object()?;
    Some((string(entry, "name")?, string(entry, "value")?))
}

/// The content of a whole message: a list replaces, `null` or `[]` empties,
/// absent keeps.
pub(crate) fn message_content(
    update: &Object,
    flawed: &mut bool,
) -> Field<Vec<lott_core::model::ContentBlock>> {
    match update.get("content") {
        None => Field::Keep,
        Some(Value::Null) => Field::Value(Vec::new()),
        Some(content) => {
            list(content, flawed, |b, _| shared::content_block(b)).map_or(Field::Keep, Field::Value)
        }
    }
}
