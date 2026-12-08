//! The provider methods and the hiding of secret values in the sent lines.
//!
//! `providers/list`, `providers/set` and `providers/disable` have the same
//! form in ACP v1 and ACP v2, so both machines use this module.

use lott_core::ProviderInfo;
use lott_core::settings::Provider;
use serde_json::{Value, json};

use crate::v1::read::{self as shared, Object, list, object, string};

/// The value that replaces a secret in a log.
const MASK: &str = "***";

/// The parameters of `providers/set`.
pub(crate) fn set_params(id: &str, provider: &Provider) -> Value {
    let mut params = json!({
        "providerId": id,
        "apiType": provider.api_type,
        "baseUrl": provider.base_url,
    });
    if !provider.headers.is_empty() {
        params["headers"] = json!(provider.headers);
    }
    params
}

/// The parameters of `providers/disable`.
pub(crate) fn disable_params(id: &str) -> Value {
    json!({ "providerId": id })
}

/// The providers of a `providers/list` result. `flawed` is set when an item
/// was dropped.
pub(crate) fn read_list(result: &Value, flawed: &mut bool) -> Vec<ProviderInfo> {
    result
        .get("providers")
        .and_then(|providers| list(providers, flawed, |item, _| read_info(item)))
        .unwrap_or_default()
}

fn read_info(value: &Value) -> Option<ProviderInfo> {
    let item = value.as_object()?;
    let current = object(item, "current")
        .and_then(|current| Some((string(current, "apiType")?, string(current, "baseUrl")?)));
    Some(ProviderInfo {
        id: string(item, "providerId")?,
        required: shared::is_true(item, "required"),
        current,
    })
}

/// The line as the logs show it: each header value of `providers/set`, and
/// each `value` of `headers` and `env` in `mcpServers`, is `***`. The names
/// stay. A line that holds no secret stays as it is.
pub fn redact_sent_line(line: &str) -> String {
    if !line.contains("providers/set") && !line.contains("mcpServers") {
        return line.to_owned();
    }
    let Ok(mut root) = serde_json::from_str::<Value>(line) else {
        return line.to_owned();
    };
    let Some(method) = root.get("method").and_then(Value::as_str) else {
        return line.to_owned();
    };
    let changed = match method {
        "providers/set" => root
            .get_mut("params")
            .and_then(|params| params.get_mut("headers"))
            .and_then(Value::as_object_mut)
            .is_some_and(mask_object),
        "session/new" | "session/load" | "session/resume" | "session/fork" => root
            .get_mut("params")
            .and_then(|params| params.get_mut("mcpServers"))
            .and_then(Value::as_array_mut)
            .is_some_and(mask_servers),
        _ => false,
    };
    if changed {
        root.to_string()
    } else {
        line.to_owned()
    }
}

fn mask_object(values: &mut Object) -> bool {
    for value in values.values_mut() {
        *value = Value::String(MASK.to_owned());
    }
    !values.is_empty()
}

fn mask_servers(servers: &mut Vec<Value>) -> bool {
    let mut changed = false;
    for server in servers {
        for key in ["headers", "env"] {
            let Some(entries) = server.get_mut(key).and_then(Value::as_array_mut) else {
                continue;
            };
            for entry in entries {
                if let Some(value) = entry.get_mut("value") {
                    *value = Value::String(MASK.to_owned());
                    changed = true;
                }
            }
        }
    }
    changed
}
