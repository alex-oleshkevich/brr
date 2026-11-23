use serde_json::{Value, json};

use crate::ops::find_mcp;

const SECRET: &str = "[secret]";
const OMIT_SECRET: &str = "secret";
const OMIT_ARTIFACT: &str = "artifact data";
const BATCH: &str = "batch.run";
// Delivery serializes the inline bytes as `inline_base64`, not `data`.
const INLINE: &str = "inline_base64";

pub(super) fn args(op: &str, value: &Value) -> Value {
    let projected = if op == BATCH {
        project_batch_args(value.clone())
    } else {
        specific_args(op, value.clone())
    };

    rewrite(projected)
}

pub(super) fn result(op: &str, value: &Value) -> Value {
    let projected = if op == BATCH {
        project_batch_result(value.clone())
    } else {
        specific_result(op, value.clone())
    };

    rewrite(omit_inline(projected))
}

pub(super) fn error_message(op: &str, message: &str) -> Option<String> {
    if omits_error(op) {
        return None;
    }

    Some(redact_userinfo(message))
}

pub(super) fn bound(value: Value, max_kb: u32) -> Value {
    fit(value, cap_bytes(max_kb))
}

pub(super) fn bound_message(message: String, max_kb: u32) -> String {
    let cap = cap_bytes(max_kb);
    let encoded = serde_json::to_string(&message).unwrap_or_default();
    if encoded.len() <= cap {
        return message;
    }

    serde_json::to_string(&truncated(&encoded, cap)).unwrap_or(message)
}

pub(super) fn fit(value: Value, cap: usize) -> Value {
    let Some(encoded) = serde_json::to_string(&value).ok() else {
        return value;
    };
    if encoded.len() <= cap {
        return value;
    }

    truncated(&encoded, cap)
}

pub(super) fn omits_error(op: &str) -> bool {
    op == "tab.cookies_set"
}

fn specific_args(op: &str, value: Value) -> Value {
    match op {
        "tab.cookies_set" => redact_cookie_values(value),
        "tab.upload_file" => omit_files_data(value),
        _ => value,
    }
}

fn specific_result(op: &str, value: Value) -> Value {
    match op {
        "tab.cookies_get" => redact_cookie_values(value),
        _ => value,
    }
}

fn project_batch_args(mut value: Value) -> Value {
    let Some(steps) = value.get_mut("steps").and_then(Value::as_array_mut) else {
        return value;
    };

    for step in steps {
        let tool = step
            .get("tool")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let Value::Object(map) = step else {
            continue;
        };
        let Some(args) = map.get("args").cloned() else {
            continue;
        };
        let projected = match find_mcp(&tool) {
            Some(op) => specific_args(op.spec.name, args),
            None => args,
        };
        map.insert("args".to_owned(), projected);
    }

    value
}

fn project_batch_result(mut value: Value) -> Value {
    let Some(results) = value.get_mut("results").and_then(Value::as_array_mut) else {
        return value;
    };

    for step in results {
        let tool = step
            .get("tool")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let Some(op) = find_mcp(&tool) else {
            continue;
        };
        let Value::Object(map) = step else {
            continue;
        };
        if let Some(output) = map.get("output").filter(|field| !field.is_null()).cloned() {
            map.insert("output".to_owned(), specific_result(op.spec.name, output));
        }
        if omits_error(op.spec.name)
            && let Some(error) = map.get_mut("error").and_then(Value::as_object_mut)
        {
            error.remove("message");
        }
    }

    value
}

fn omit_files_data(mut value: Value) -> Value {
    let Some(files) = value.get_mut("files").and_then(Value::as_array_mut) else {
        return value;
    };

    for file in files {
        let Some(map) = file.as_object_mut() else {
            continue;
        };
        if let Some(data) = map.get("data").filter(|field| !field.is_null()).cloned() {
            map.insert("data".to_owned(), omitted(OMIT_SECRET, &data));
        }
    }

    value
}

fn redact_cookie_values(mut value: Value) -> Value {
    let Some(cookies) = value.get_mut("cookies").and_then(Value::as_array_mut) else {
        return value;
    };

    for cookie in cookies {
        if let Some(map) = cookie.as_object_mut()
            && map.get("value").is_some_and(|field| !field.is_null())
        {
            map.insert("value".to_owned(), json!(SECRET));
        }
    }

    value
}

fn omit_inline(mut value: Value) -> Value {
    fn walk(value: &mut Value) {
        match value {
            Value::Object(map) => {
                if let Some(data) = map.get(INLINE).filter(|field| field.is_string()).cloned() {
                    map.insert(INLINE.to_owned(), omitted(OMIT_ARTIFACT, &data));
                }
                for field in map.values_mut() {
                    walk(field);
                }
            }
            Value::Array(items) => {
                for item in items {
                    walk(item);
                }
            }
            _ => {}
        }
    }

    walk(&mut value);
    value
}

fn omitted(label: &str, value: &Value) -> Value {
    let bytes = match value {
        Value::String(text) => text.len(),
        other => serde_json::to_string(other)
            .map(|text| text.len())
            .unwrap_or(0),
    };

    json!({"omitted": label, "bytes": bytes})
}

fn rewrite(mut value: Value) -> Value {
    fn walk(value: &mut Value) {
        match value {
            Value::String(text) if text.contains("://") => *text = redact_userinfo(text),
            Value::Array(items) => {
                for item in items {
                    walk(item);
                }
            }
            Value::Object(map) => {
                for field in map.values_mut() {
                    walk(field);
                }
            }
            _ => {}
        }
    }

    walk(&mut value);
    value
}

fn redact_userinfo(text: &str) -> String {
    if !text.contains("://") {
        return text.to_owned();
    }

    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while let Some(rel) = text[i..].find("://") {
        let slash = i + rel;
        let Some(start) = scheme_start(text, slash) else {
            out.push_str(&text[i..slash + 3]);
            i = slash + 3;
            continue;
        };
        let after = &text[slash + 3..];
        let auth_len = authority_end(after);
        let authority = &after[..auth_len];
        if let Some(at) = authority.find('@')
            && authority[..at].contains(':')
        {
            out.push_str(&text[i..start]);
            out.push_str(&text[start..slash]);
            out.push_str("://[secret]@");
            out.push_str(&authority[at + 1..]);
            i = slash + 3 + auth_len;
            continue;
        }
        out.push_str(&text[i..slash + 3]);
        i = slash + 3;
    }
    out.push_str(&text[i..]);

    out
}

fn scheme_start(text: &str, slash: usize) -> Option<usize> {
    let mut start = slash;
    for (index, ch) in text[..slash].char_indices().rev() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-' | '.') {
            start = index;
        } else {
            break;
        }
    }
    if start == slash {
        return None;
    }

    text[start..slash]
        .chars()
        .next()?
        .is_ascii_alphabetic()
        .then_some(start)
}

fn authority_end(after: &str) -> usize {
    after
        .find(['/', '?', '#', ' ', '\t', '\r', '\n'])
        .unwrap_or(after.len())
}

fn cap_bytes(max_kb: u32) -> usize {
    usize::try_from(max_kb)
        .unwrap_or(usize::MAX)
        .saturating_mul(1024)
}

fn truncated(encoded: &str, cap: usize) -> Value {
    let bytes = encoded.len();
    let overhead = serde_json::to_string(&replacement(bytes, ""))
        .map(|text| text.len())
        .unwrap_or(usize::MAX);
    let room = cap.saturating_sub(overhead);
    let mut used = 0;
    let mut end = 0;
    for (index, ch) in encoded.char_indices() {
        let need = json_string_len(ch);
        if used + need > room {
            break;
        }
        used += need;
        end = index + ch.len_utf8();
    }

    replacement(bytes, &encoded[..end])
}

// serde_json writes non-ASCII as raw UTF-8 and expands the short escapes below.
fn json_string_len(ch: char) -> usize {
    match ch {
        '"' | '\\' | '\u{0008}' | '\u{000c}' | '\n' | '\r' | '\t' => 2,
        c if c.is_control() => 6,
        c => c.len_utf8(),
    }
}

fn replacement(bytes: usize, head: &str) -> Value {
    json!({"truncated": true, "bytes": bytes, "head": head})
}
