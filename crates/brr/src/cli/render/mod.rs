use std::{collections::BTreeSet, path::Path};

use base64::{Engine, engine::general_purpose::STANDARD};

use brr_core::Error;

use serde_json::{Map, Value};

use super::{
    args::OutputFile,
    files,
    format::{self, Group},
};

#[cfg(test)]
mod tests;

const NEXT_CURSOR: &str = "next_cursor";
const NAME_FIELDS: [&str; 4] = ["name", "id", "seq", "version"];
const ID_FIELD: &str = "id";
const CELL_FIELDS: [&str; 8] = [
    "id", "engine", "state", "kind", "source", "version", "channel", "url",
];
const EMPTY_PREFIX: &str = "No";
const MIME_FIELD: &str = "mime";
const TEXT_MIMES: [&str; 2] = ["text/", "application/json"];

pub enum Plan {
    List {
        group: Group,
        next_cursor: Option<String>,
    },
    Record(Vec<(String, String)>),
    Text(String),
}

pub enum Printed {
    Wrote { path: String, bytes: u64 },
    Text(String),
}

pub fn output(
    value: &Value,
    json: bool,
    file: Option<&OutputFile>,
    path: Option<&Path>,
) -> anyhow::Result<()> {
    if let Some(file) = file
        && let Some(printed) = file_output(value, json, file, path)?
    {
        return match printed {
            Printed::Wrote { path, bytes } => {
                format::status("Wrote", &format!("{path} ({bytes} bytes)"))?;

                if json {
                    format::data(&written(value, &file.field, &path, bytes).to_string())?;
                }

                Ok(())
            }
            Printed::Text(text) => Ok(format::data(&text)?),
        };
    }

    Ok(print(value, json)?)
}

// The op's own text form (web fetch/search YAML), sanitized; None when the op has none.
pub fn web_text(op: &str, value: &Value) -> anyhow::Result<Option<String>> {
    let Some(render) = brr_core::web::text_render(op) else {
        return Ok(None);
    };

    Ok(Some(format::layout(&render(value)?)))
}

// None: nothing file-specific to do, print the output like any other.
pub fn file_output(
    value: &Value,
    json: bool,
    file: &OutputFile,
    path: Option<&Path>,
) -> anyhow::Result<Option<Printed>> {
    let field = value.get(&file.field).unwrap_or(&Value::Null);

    if let Some(path) = path {
        let bytes = files::write_output(path, field, file.base64)?;

        return Ok(Some(Printed::Wrote {
            path: path.display().to_string(),
            bytes,
        }));
    }

    if json {
        return Ok(None);
    }

    if file.base64 {
        return match decoded_text(value, field) {
            Some(text) => Ok(Some(Printed::Text(text))),
            None => Err(Error::InvalidArgument {
                field: "output".to_string(),
                message: "binary output; pass -o <path>".to_string(),
            }
            .into()),
        };
    }

    Ok(Some(Printed::Text(text(field))))
}

// A text delivery (Markdown, HTML, links) prints like any text; only real binaries need -o.
fn decoded_text(value: &Value, field: &Value) -> Option<String> {
    let mime = value.get(MIME_FIELD)?.as_str()?;
    if !TEXT_MIMES.iter().any(|prefix| mime.starts_with(prefix)) {
        return None;
    }

    let bytes = STANDARD.decode(field.as_str()?).ok()?;

    String::from_utf8(bytes).ok()
}

// The output with its file field replaced, without copying the file's bytes.
fn written(value: &Value, field: &str, path: &str, bytes: u64) -> Value {
    let mut whole: Map<String, Value> = value
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(key, _)| *key != field)
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    whole.insert(
        field.to_string(),
        serde_json::json!({ "written": path, "bytes": bytes }),
    );

    Value::Object(whole)
}

fn print(value: &Value, json: bool) -> std::io::Result<()> {
    if json {
        return format::data(&value.to_string());
    }

    match plan(value) {
        Plan::List { group, next_cursor } => {
            if group.is_empty() && next_cursor.is_none() {
                let what = group.header().replace('_', " ");

                return format::data(&format!("{EMPTY_PREFIX} {what}"));
            }

            format::list(&[group])?;

            match next_cursor {
                Some(cursor) => format::status("More", &format!("pass --cursor {cursor}")),
                None => Ok(()),
            }
        }
        Plan::Record(fields) => format::record(&fields),
        Plan::Text(text) => format::data(&text),
    }
}

pub fn plan(value: &Value) -> Plan {
    let Some(object) = value.as_object() else {
        return Plan::Text(text(value));
    };

    match list_field(object) {
        Some((field, items)) => Plan::List {
            group: group(field, items),
            next_cursor: object
                .get(NEXT_CURSOR)
                .and_then(Value::as_str)
                .map(str::to_string),
        },
        None => Plan::Record(record_fields("", object)),
    }
}

// A nested thing with an id is shown by it, the id being what the next command takes; other
// nested objects become dotted keys.
fn record_fields(prefix: &str, object: &Map<String, Value>) -> Vec<(String, String)> {
    object
        .iter()
        .flat_map(|(key, value)| {
            let key = format!("{prefix}{key}");

            match value.as_object().filter(|nested| !nested.is_empty()) {
                None => vec![(key, text(value))],
                Some(nested) => match nested.get(ID_FIELD) {
                    Some(id) => vec![(key, text(id))],
                    None => record_fields(&format!("{key}."), nested),
                },
            }
        })
        .collect()
}

// A list output is one array field, optionally with the page cursor beside it.
fn list_field(object: &Map<String, Value>) -> Option<(&str, &[Value])> {
    let mut fields = object.iter().filter(|(key, _)| *key != NEXT_CURSOR);
    let (key, value) = fields.next()?;

    match value.as_array() {
        Some(items) if fields.next().is_none() => Some((key, items)),
        _ => None,
    }
}

fn group(field: &str, items: &[Value]) -> Group {
    let name_field = |item: &Value| {
        NAME_FIELDS
            .into_iter()
            .find(|name| item.get(name).is_some_and(|value| !value.is_null()))
    };
    // The field that names the row is not repeated as a cell.
    let cell = |item: &Value, name: &str| {
        item.get(name)
            .filter(|value| !value.is_null() && name_field(item) != Some(name))
            .map(text)
    };
    let columns: BTreeSet<usize> = items
        .iter()
        .flat_map(|item| {
            CELL_FIELDS
                .iter()
                .enumerate()
                .filter(|(_, name)| cell(item, name).is_some())
                .map(|(column, _)| column)
        })
        .collect();

    items.iter().fold(Group::new(field), |group, item| {
        let name = name_field(item).map_or_else(|| text(item), |name| text(&item[name]));
        let cells: Vec<String> = columns
            .iter()
            .map(|column| cell(item, CELL_FIELDS[*column]).unwrap_or_default())
            .collect();

        group.entry(&name, &cells)
    })
}

fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}
