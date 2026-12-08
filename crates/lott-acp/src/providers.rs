//! The secrets in the lines that `lott` sends.

use serde_json::Value;

/// The line as the protocol log shows it: each `value` of `env` and
/// `headers` in `mcpServers` is `***`.
pub fn redact_sent_line(line: &str) -> String {
    let Ok(mut root) = serde_json::from_str::<Value>(line) else {
        return line.to_owned();
    };
    let Some(servers) = root
        .get_mut("params")
        .and_then(|params| params.get_mut("mcpServers"))
        .and_then(Value::as_array_mut)
    else {
        return line.to_owned();
    };
    let mut changed = false;
    for server in servers {
        for key in ["env", "headers"] {
            let entries = server
                .get_mut(key)
                .and_then(Value::as_array_mut)
                .into_iter()
                .flatten();
            for entry in entries {
                if let Some(value) = entry.get_mut("value") {
                    *value = Value::String("***".to_owned());
                    changed = true;
                }
            }
        }
    }
    if changed {
        root.to_string()
    } else {
        line.to_owned()
    }
}
