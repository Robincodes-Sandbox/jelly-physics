//! What a viewer's material panel reads (pixel-game-4#229), as JSON: the fields with their kinds, groups, units and
//! sliders, each built-in row's keys and values, and a set of overrides normalised. Written by hand: the crate has
//! no JSON dependency and these are a few flat shapes.

use toml::Value;

use super::fields::{FIELDS, Field, GROUPS, Kind, Slider};
use super::{Base, Overrides, Patch, allowed, family_word};
use crate::LoadError;

/// The version of these shapes; a viewer storing them keys its storage by it.
pub const VERSION: u32 = 1;

fn string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn value(v: &Value) -> String {
    match v {
        Value::Integer(i) => i.to_string(),
        Value::Float(x) if x.is_finite() => format!("{x:?}"),
        Value::String(s) => string(s),
        Value::Array(a) => format!("[{}]", a.iter().map(value).collect::<Vec<_>>().join(",")),
        Value::Boolean(b) => b.to_string(),
        Value::Table(t) => format!("{{{}}}", t.iter().map(|(k, v)| format!("{}:{}", string(k), value(v))).collect::<Vec<_>>().join(",")),
        _ => "null".into(),
    }
}

fn strings<'a>(it: impl IntoIterator<Item = &'a str>) -> String {
    format!("[{}]", it.into_iter().map(string).collect::<Vec<_>>().join(","))
}

/// A kind's name and its extra: the words of a choice, the parts of a table, null otherwise.
fn kind(k: Kind) -> (&'static str, String) {
    match k {
        Kind::Float => ("float", "null".into()),
        Kind::Int => ("int", "null".into()),
        Kind::Rgb => ("rgb", "null".into()),
        Kind::Text => ("text", "null".into()),
        Kind::Choice(words) => ("choice", strings(words.iter().copied())),
        Kind::Bool => ("bool", "null".into()),
        Kind::Table(parts) => ("table", format!("[{}]", parts.iter().map(field).collect::<Vec<_>>().join(","))),
    }
}

/// A field as the panel reads it: `{key, kind, choices, group, unit, range, slider}`, `choices` a table's parts.
fn field(f: &Field) -> String {
    let (k, choices) = kind(f.kind);
    format!(
        "{{\"key\":{},\"kind\":\"{k}\",\"choices\":{choices},\"group\":{},\"unit\":{},\"range\":{},\"slider\":{}}}",
        string(f.key),
        string(f.group),
        string(f.unit),
        string(f.range),
        slider(f.slider)
    )
}

fn slider(s: Slider) -> String {
    match s {
        Slider::None => "null".into(),
        Slider::Lin { lo, hi, steps } => format!("{{\"scale\":\"lin\",\"lo\":{lo:?},\"hi\":{hi:?},\"steps\":{steps}}}"),
        Slider::Log { lo, hi, steps } => format!("{{\"scale\":\"log\",\"lo\":{lo:?},\"hi\":{hi:?},\"steps\":{steps}}}"),
    }
}

/// The schema and every built-in row: `{version, groups, fields: [...], materials: [{name, family, keys, required,
/// values}]}`, the rows in table order.
pub fn defaults() -> Result<String, LoadError> {
    let base = Base::builtin()?;
    let fields: Vec<String> = FIELDS.iter().map(field).collect();
    let rows: Vec<String> = base
        .rows
        .iter()
        .map(|r| {
            let (keys, required) = allowed(r.family);
            let values: Vec<String> =
                r.raw.iter().filter(|(k, _)| *k != "name" && *k != "family").map(|(k, v)| format!("{}:{}", string(k), value(v))).collect();
            format!(
                "{{\"name\":{},\"family\":\"{}\",\"keys\":{},\"required\":{},\"values\":{{{}}}}}",
                string(&r.name),
                family_word(r.family),
                strings(keys),
                strings(required),
                values.join(",")
            )
        })
        .collect();
    Ok(format!("{{\"version\":{VERSION},\"groups\":{},\"fields\":[{}],\"materials\":[{}]}}", strings(GROUPS), fields.join(","), rows.join(",")))
}

/// Overrides as `{rows: [{name, values: {key: value or null}}]}`, null where a key is taken out.
pub fn overrides(o: &Overrides) -> String {
    let rows: Vec<String> = o
        .rows()
        .iter()
        .map(|(name, patches)| {
            let values: Vec<String> = patches
                .iter()
                .map(|(k, p)| {
                    let v = match p {
                        Patch::Set(v) => value(v),
                        Patch::Unset => "null".into(),
                    };
                    format!("{}:{v}", string(k))
                })
                .collect();
            format!("{{\"name\":{},\"values\":{{{}}}}}", string(name), values.join(","))
        })
        .collect();
    format!("{{\"rows\":[{}]}}", rows.join(","))
}
