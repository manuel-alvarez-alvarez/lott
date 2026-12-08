//! Tolerant readers of ACP v1 values.
//!
//! A reader takes the known parts of a JSON value. It returns `None` for a
//! malformed value, and never fails on an unknown part. A list reader drops
//! each malformed item and sets the `flawed` mark.

use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lott_core::model::{
    AdvertisedCommand, AnchorEntity, AnchorPosition, Choice, ConfigOption, ConfigValue,
    ContentBlock, CursorAnchor, CursorUpdate, EntryStatus, Field, FieldKind, FormField, FormSchema,
    FormValue, Location, MessageId, OptionKind, PermissionOption, PlanEntry, Priority,
    ReportedState, ResourceBody, SelectGroup, SelectValue, SessionUpdate, Severity, StopReason,
    ToolContent, ToolKind, ToolStatus, TurnError,
};
use lott_core::{AuthKind, AuthMethod};
use serde_json::{Map, Value};

pub(crate) type Object = Map<String, Value>;

/// The string at `key`.
pub(crate) fn string(object: &Object, key: &str) -> Option<String> {
    object.get(key)?.as_str().map(str::to_owned)
}

/// The object at `key`.
pub(crate) fn object<'a>(object: &'a Object, key: &str) -> Option<&'a Object> {
    object.get(key)?.as_object()
}

/// Whether the value at `key` is an object. `null` and other types are absent.
pub(crate) fn has_object(object: &Object, key: &str) -> bool {
    object.get(key).is_some_and(Value::is_object)
}

/// Whether the value at `key` is `true`.
pub(crate) fn is_true(object: &Object, key: &str) -> bool {
    object.get(key).and_then(Value::as_bool) == Some(true)
}

/// A patch field: absent keeps, `null` clears, a value replaces.
/// A value that `read` cannot read keeps.
pub(crate) fn patch<T>(
    object: &Object,
    key: &str,
    read: impl FnOnce(&Value) -> Option<T>,
) -> Field<T> {
    match object.get(key) {
        None => Field::Keep,
        Some(Value::Null) => Field::Clear,
        Some(value) => read(value).map_or(Field::Keep, Field::Value),
    }
}

/// A field that only a value changes: absent and `null` keep.
pub(crate) fn keep<T>(
    object: &Object,
    key: &str,
    read: impl FnOnce(&Value) -> Option<T>,
) -> Field<T> {
    object
        .get(key)
        .and_then(read)
        .map_or(Field::Keep, Field::Value)
}

pub(crate) fn text(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}

/// The items of a list that `read` can read, in their order.
pub(crate) fn list<T>(
    value: &Value,
    flawed: &mut bool,
    mut read: impl FnMut(&Value, &mut bool) -> Option<T>,
) -> Option<Vec<T>> {
    let items = value.as_array()?;
    let mut kept = Vec::with_capacity(items.len());
    for item in items {
        match read(item, flawed) {
            Some(item) => kept.push(item),
            None => *flawed = true,
        }
    }
    Some(kept)
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|items| items.iter().filter_map(text).collect())
        .unwrap_or_default()
}

/// Whether a content block has an `annotations.audience` list that leaves out
/// the user. An empty list leaves out the user. A block with no list shows.
fn hidden_block(block: &Value) -> bool {
    block
        .get("annotations")
        .and_then(|annotations| annotations.get("audience"))
        .and_then(Value::as_array)
        .is_some_and(|audience| !audience.iter().any(|who| who.as_str() == Some("user")))
}

/// Whether an item is a block that is hidden from the user, or a tool content
/// item that holds one.
fn hidden_item(item: &Value) -> bool {
    hidden_block(item)
        || (item.get("type").and_then(Value::as_str) == Some("content")
            && item.get("content").is_some_and(hidden_block))
}

/// The update with no content that is hidden from the user. `None`: the update
/// is one hidden block, so it has no effect.
pub(crate) fn visible(update: &Object) -> Option<Cow<'_, Object>> {
    if update.get("content").is_some_and(hidden_item) {
        return None;
    }
    let mut kept = Cow::Borrowed(update);
    for key in ["content", "summary"] {
        if let Some(Value::Array(items)) = update.get(key)
            && items.iter().any(hidden_item)
        {
            let shown = items.iter().filter(|item| !hidden_item(item)).cloned();
            kept.to_mut()
                .insert(key.to_owned(), Value::Array(shown.collect()));
        }
    }
    Some(kept)
}

/// One content block. A block of an unknown type keeps its type name.
pub(crate) fn content_block(value: &Value) -> Option<ContentBlock> {
    let block = value.as_object()?;
    let kind = block.get("type")?.as_str()?;
    Some(match kind {
        "text" => ContentBlock::Text(string(block, "text")?),
        "image" | "audio" => {
            let mime_type = string(block, "mimeType")?;
            let encoded = block.get("data")?.as_str()?;
            let size = base64_size(encoded);
            let data = decode_base64(encoded).map(Arc::<[u8]>::from);
            if kind == "image" {
                ContentBlock::Image {
                    mime_type,
                    size,
                    data,
                }
            } else {
                ContentBlock::Audio {
                    mime_type,
                    size,
                    data,
                }
            }
        }
        "resource_link" => ContentBlock::ResourceLink {
            name: string(block, "name")?,
            title: string(block, "title"),
            description: string(block, "description"),
            uri: string(block, "uri")?,
            size: block.get("size").and_then(Value::as_u64),
            mime_type: string(block, "mimeType"),
        },
        "resource" => {
            let resource = object(block, "resource")?;
            let body = if let Some(text) = string(resource, "text") {
                ResourceBody::Text(text)
            } else {
                ResourceBody::Blob {
                    size: base64_size(resource.get("blob")?.as_str()?),
                }
            };
            ContentBlock::Resource {
                uri: string(resource, "uri")?,
                mime_type: string(resource, "mimeType"),
                body,
            }
        }
        other => ContentBlock::Unsupported {
            type_name: other.to_owned(),
        },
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

/// The number of bytes of base64 data after the decoding.
fn base64_size(data: &str) -> u64 {
    let length = data.trim_end_matches('=').len() as u64;
    length * 3 / 4
}

/// One content item of a tool call. An item of an unknown type keeps its type name.
pub(crate) fn tool_content(value: &Value) -> Option<ToolContent> {
    let item = value.as_object()?;
    Some(match item.get("type")?.as_str()? {
        "content" => ToolContent::Content(content_block(item.get("content")?)?),
        "diff" => ToolContent::Diff(lott_core::model::Diff {
            path: PathBuf::from(string(item, "path")?),
            old_text: match item.get("oldText") {
                None | Some(Value::Null) => None,
                Some(old) => Some(old.as_str()?.to_owned()),
            },
            new_text: string(item, "newText")?,
        }),
        "terminal" => ToolContent::Terminal(string(item, "terminalId")?.into()),
        "session" => ToolContent::Session(string(item, "sessionId")?.into()),
        other => ToolContent::Unsupported {
            type_name: other.to_owned(),
        },
    })
}

/// One location of a tool call. A line of 0 is absent.
pub(crate) fn location(value: &Value) -> Option<Location> {
    let item = value.as_object()?;
    let line = item
        .get("line")
        .and_then(Value::as_u64)
        .and_then(|line| u32::try_from(line).ok())
        .filter(|line| *line > 0);
    Some(Location {
        path: PathBuf::from(string(item, "path")?),
        line,
    })
}

/// The kind of a tool call. An unknown kind is `other`.
pub(crate) fn tool_kind(value: &Value) -> Option<ToolKind> {
    Some(match value.as_str()? {
        "read" => ToolKind::Read,
        "edit" => ToolKind::Edit,
        "delete" => ToolKind::Delete,
        "move" => ToolKind::Move,
        "search" => ToolKind::Search,
        "execute" => ToolKind::Execute,
        "think" => ToolKind::Think,
        "fetch" => ToolKind::Fetch,
        "switch_mode" => ToolKind::SwitchMode,
        _ => ToolKind::Other,
    })
}

/// The status of a tool call. An unknown status is absent.
pub(crate) fn tool_status(value: &Value) -> Option<ToolStatus> {
    Some(match value.as_str()? {
        "pending" => ToolStatus::Pending,
        "in_progress" => ToolStatus::InProgress,
        "completed" => ToolStatus::Completed,
        "failed" => ToolStatus::Failed,
        _ => return None,
    })
}

/// One entry of an items plan. Only `content` is required.
pub(crate) fn plan_entry(value: &Value) -> Option<PlanEntry> {
    let entry = value.as_object()?;
    let field = |key| string(entry, key).unwrap_or_default();
    Some(PlanEntry {
        content: string(entry, "content")?,
        priority: match field("priority").as_str() {
            "high" => Priority::High,
            "medium" => Priority::Medium,
            "low" => Priority::Low,
            other => Priority::Unknown(other.to_owned()),
        },
        status: match field("status").as_str() {
            "pending" => EntryStatus::Pending,
            "in_progress" => EntryStatus::InProgress,
            "completed" => EntryStatus::Completed,
            "cancelled" => EntryStatus::Cancelled,
            other => EntryStatus::Unknown(other.to_owned()),
        },
    })
}

/// One config option. An option of an unknown type is dropped.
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
        id: string(option, "id")?,
        name: string(option, "name")?,
        description: string(option, "description"),
        category: string(option, "category"),
        value,
    })
}

/// The values of a select option: a list of values or a list of groups.
fn select_values(value: &Value, flawed: &mut bool) -> Option<Vec<SelectValue>> {
    let mut values = Vec::new();
    for item in value.as_array()? {
        let Some(item) = item.as_object() else {
            *flawed = true;
            continue;
        };
        if item.contains_key("group") {
            let (Some(id), Some(name), Some(members)) = (
                string(item, "group"),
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

/// One agent command. An `input` that `lott` cannot read is absent.
pub(crate) fn command(value: &Value) -> Option<AdvertisedCommand> {
    let command = value.as_object()?;
    Some(AdvertisedCommand {
        name: string(command, "name")?,
        description: string(command, "description")?,
        hint: object(command, "input").and_then(|input| string(input, "hint")),
        skill: false,
    })
}

/// One option of a permission request. An unknown kind keeps its text.
pub(crate) fn permission_option(value: &Value) -> Option<PermissionOption> {
    let option = value.as_object()?;
    let kind = match option.get("kind")?.as_str()? {
        "allow_once" => OptionKind::AllowOnce,
        "allow_always" => OptionKind::AllowAlways,
        "reject_once" => OptionKind::RejectOnce,
        "reject_always" => OptionKind::RejectAlways,
        other => OptionKind::Unknown(other.to_owned()),
    };
    Some(PermissionOption {
        id: string(option, "optionId")?,
        name: string(option, "name")?,
        kind,
    })
}

/// The schema of a form. The fields keep the order of the JSON text.
pub(crate) fn form_schema(schema: &Object, flawed: &mut bool) -> FormSchema {
    let required = schema.get("required").map(strings).unwrap_or_default();
    let fields = object(schema, "properties")
        .map(|properties| {
            properties
                .iter()
                .map(|(name, property)| {
                    let empty = Object::new();
                    let property = property.as_object().unwrap_or(&empty);
                    FormField {
                        name: name.clone(),
                        title: string(property, "title"),
                        description: string(property, "description"),
                        required: required.contains(name),
                        kind: field_kind(property, flawed),
                        default: property.get("default").and_then(form_value),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    FormSchema {
        title: string(schema, "title"),
        description: string(schema, "description"),
        fields,
    }
}

/// The type of a field and its limits. A type that `lott` cannot show is unsupported.
fn field_kind(property: &Object, flawed: &mut bool) -> FieldKind {
    let count = |key| property.get(key).and_then(Value::as_u64);
    let number = |key| property.get(key).and_then(Value::as_f64);
    let type_name = string(property, "type").unwrap_or_default();
    match type_name.as_str() {
        "string" => FieldKind::Text {
            choices: choices(property, "enum", "oneOf", flawed),
            min_length: count("minLength"),
            max_length: count("maxLength"),
            format: string(property, "format"),
            pattern: string(property, "pattern"),
        },
        "number" | "integer" => FieldKind::Number {
            integer: type_name == "integer",
            minimum: number("minimum"),
            maximum: number("maximum"),
        },
        "boolean" => FieldKind::Boolean,
        "array" => match object(property, "items")
            .and_then(|items| choices(items, "enum", "anyOf", flawed))
        {
            Some(choices) => FieldKind::MultiChoice {
                choices,
                min_items: count("minItems"),
                max_items: count("maxItems"),
            },
            None => FieldKind::Unsupported { type_name },
        },
        _ => FieldKind::Unsupported { type_name },
    }
}

/// The choices of `values`, a list of texts, or of `titled`, a list of
/// `const` values with a `title`. `None`: the schema has neither.
fn choices(schema: &Object, values: &str, titled: &str, flawed: &mut bool) -> Option<Vec<Choice>> {
    if let Some(values) = schema.get(values) {
        return list(values, flawed, |value, _| {
            Some(Choice {
                value: text(value)?,
                title: None,
            })
        });
    }
    list(schema.get(titled)?, flawed, |choice, _| {
        let choice = choice.as_object()?;
        Some(Choice {
            value: string(choice, "const")?,
            title: string(choice, "title"),
        })
    })
}

/// A value of a form: text, a number, a flag or a list of texts.
fn form_value(value: &Value) -> Option<FormValue> {
    Some(match value {
        Value::String(text) => FormValue::Text(text.clone()),
        Value::Number(number) => FormValue::Number(number.as_f64()?),
        Value::Bool(flag) => FormValue::Boolean(*flag),
        Value::Array(items) => FormValue::List(
            items
                .iter()
                .map(|item| item.as_str().map(str::to_owned))
                .collect::<Option<_>>()?,
        ),
        _ => return None,
    })
}

/// A stop reason. An unknown stop reason keeps its text.
pub(crate) fn stop_reason(text: &str) -> StopReason {
    match text {
        "end_turn" => StopReason::EndTurn,
        "max_tokens" => StopReason::MaxTokens,
        "max_turn_requests" => StopReason::MaxTurnRequests,
        "refusal" => StopReason::Refusal,
        "cancelled" => StopReason::Cancelled,
        "error" => StopReason::Error(None),
        other => StopReason::Other(other.to_owned()),
    }
}

/// A reported state. An unknown state keeps its text.
pub(crate) fn reported_state(text: &str) -> ReportedState {
    match text {
        "idle" => ReportedState::Idle,
        "running" => ReportedState::Running,
        "requires_action" => ReportedState::RequiresAction,
        "unknown" => ReportedState::Unknown,
        other => ReportedState::Other(other.to_owned()),
    }
}

/// A JSON-RPC error object: its code and its message.
pub(crate) fn error(value: &Value) -> TurnError {
    let error = value.as_object();
    TurnError {
        code: error
            .and_then(|e| e.get("code"))
            .and_then(Value::as_i64)
            .unwrap_or(0),
        message: error.and_then(|e| string(e, "message")).unwrap_or_default(),
    }
}

/// A severity. An unknown severity keeps its text.
pub(crate) fn severity(text: &str) -> Severity {
    match text {
        "info" => Severity::Info,
        "warning" => Severity::Warning,
        "error" => Severity::Error,
        other => Severity::Unknown(other.to_owned()),
    }
}

/// One auth method. A method without the type `terminal` is an agent method,
/// or a legacy terminal method with a `terminal-auth` command.
pub(crate) fn auth_method(value: &Value) -> Option<AuthMethod> {
    let method = value.as_object()?;
    let kind = if method.get("type").and_then(Value::as_str) == Some("terminal") {
        AuthKind::Terminal {
            args: method.get("args").map(strings).unwrap_or_default(),
            env: environment(method.get("env")),
        }
    } else if let Some(legacy) = object(method, "_meta").and_then(|m| object(m, "terminal-auth"))
        && let Some(command) = string(legacy, "command")
    {
        AuthKind::LegacyTerminal {
            command,
            args: legacy.get("args").map(strings).unwrap_or_default(),
            env: environment(legacy.get("env")),
        }
    } else {
        AuthKind::Agent
    };
    Some(AuthMethod {
        id: string(method, "id")?,
        name: string(method, "name")?,
        description: string(method, "description"),
        kind,
    })
}

/// The entries of an environment object. A value that is not text is dropped.
fn environment(value: Option<&Value>) -> Vec<(String, String)> {
    value
        .and_then(Value::as_object)
        .map(|env| {
            env.iter()
                .filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_owned())))
                .collect()
        })
        .unwrap_or_default()
}

/// A time in the RFC 3339 form, such as `2026-05-01T12:00:00Z`.
pub(crate) fn timestamp(value: &Value) -> Option<SystemTime> {
    let text = value.as_str()?;
    let number = |range: std::ops::Range<usize>| -> Option<i64> {
        let part = text.get(range)?;
        part.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| part.parse().ok())?
    };
    let separators = [(4, b'-'), (7, b'-'), (13, b':'), (16, b':')];
    if separators
        .iter()
        .any(|&(at, byte)| text.as_bytes().get(at) != Some(&byte))
        || !matches!(text.as_bytes().get(10), Some(b'T' | b't' | b' '))
    {
        return None;
    }
    let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);
    let (hour, minute, second) = (number(11..13)?, number(14..16)?, number(17..19)?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 {
        return None;
    }
    let mut rest = &text[19..];
    let mut nanos = 0u32;
    if let Some(fraction) = rest.strip_prefix('.') {
        let digits = fraction.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            return None;
        }
        let padded = format!("{:0<9}", &fraction[..digits.min(9)]);
        nanos = padded.parse().ok()?;
        rest = &fraction[digits..];
    }
    let offset = match rest {
        "Z" | "z" => 0,
        _ => {
            let sign = match rest.as_bytes().first()? {
                b'+' => 1,
                b'-' => -1,
                _ => return None,
            };
            if rest.len() != 6 || rest.as_bytes()[3] != b':' {
                return None;
            }
            let hours: i64 = rest[1..3].parse().ok()?;
            let minutes: i64 = rest[4..6].parse().ok()?;
            sign * (hours * 3600 + minutes * 60)
        }
    };
    let seconds =
        days_from_civil(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second - offset;
    let seconds = u64::try_from(seconds).ok()?;
    Some(UNIX_EPOCH + Duration::new(seconds, nanos))
}

/// The number of days from 1970-01-01 to a date of the Gregorian calendar.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month_index = (month + 9) % 12;
    let day_of_year = (153 * month_index + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// The update `cursor_update`, the same in each version. `None`: a field
/// that the update must have is absent or has the wrong type, or an anchor of
/// a known type is malformed.
pub(crate) fn cursor_update(update: &Object) -> Option<SessionUpdate> {
    let id = string(update, "cursorId")?;
    let forkable = match update.get("capabilities") {
        None => Field::Keep,
        Some(Value::Null) => Field::Clear,
        Some(Value::Object(capabilities)) => Field::Value(has_object(capabilities, "fork")),
        // A value of the wrong type keeps the stored capabilities.
        Some(_) => Field::Keep,
    };
    let anchor = match update.get("anchor") {
        None | Some(Value::Null) => None,
        Some(value) => Some(cursor_anchor(value.as_object()?)?),
    };
    Some(SessionUpdate::Cursor(CursorUpdate {
        id: id.into(),
        anchor,
        forkable,
    }))
}

fn cursor_anchor(anchor: &Object) -> Option<CursorAnchor> {
    let kind = string(anchor, "type")?;
    let message =
        |make: fn(MessageId) -> AnchorEntity| string(anchor, "messageId").map(|id| make(id.into()));
    let entity = match kind.as_str() {
        "user_message" => message(AnchorEntity::UserMessage),
        "agent_message" => message(AnchorEntity::AgentMessage),
        "agent_thought" => message(AnchorEntity::AgentThought),
        "session_message" => message(AnchorEntity::SessionMessage),
        "tool_call" => string(anchor, "toolCallId").map(|id| AnchorEntity::ToolCall(id.into())),
        "compaction" => {
            string(anchor, "compactionId").map(|id| AnchorEntity::Compaction(id.into()))
        }
        _ => {
            return Some(CursorAnchor {
                entity: AnchorEntity::Unknown,
                position: AnchorPosition::Other,
            });
        }
    }?;
    let position = match string(anchor, "position")?.as_str() {
        "before" => AnchorPosition::Before,
        "after" => AnchorPosition::After,
        _ => AnchorPosition::Other,
    };
    Some(CursorAnchor { entity, position })
}
