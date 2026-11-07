//! Custom material rows laid over the built-in table (pixel-game-4#229). A viewer keeps a person's changes as a
//! patch per row, `Overrides`, written in the same `[[material]]` row format as `data/materials.toml`: a row names
//! its material and the keys it changes, `key = ""` takes an optional key out, and a row that also says `family`
//! is a whole row, so the keys it leaves out are taken out. The effective table is the built-in text with the
//! patches applied, parsed by `Table::parse` itself, so a custom row meets exactly the contract a built-in one does,
//! and then the sanity checks in `edit/sanity.rs`.

pub mod fields;
pub mod json;
mod sanity;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use toml::Value;

use crate::{Family, LoadError, MATERIALS_TOML, Table, contract};
use fields::Kind;

/// One key's change: a new value, or the key taken out of the row.
#[derive(Clone, Debug, PartialEq)]
pub enum Patch {
    Set(Value),
    Unset,
}

/// The rows a person has changed, in table order. A row with no patches is kept: it marks a row chosen for export.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Overrides {
    rows: Vec<(String, BTreeMap<String, Patch>)>,
}

/// A built-in row: its name, family, parsed keys and the lines of text it was written as.
pub(crate) struct BaseRow {
    pub name: String,
    pub family: Family,
    pub raw: toml::Table,
    lines: Vec<String>,
}

/// The built-in table split for editing: the file's header comment, then each row.
pub(crate) struct Base {
    header: String,
    pub rows: Vec<BaseRow>,
}

fn fail(name: &str, what: impl core::fmt::Display) -> LoadError {
    LoadError(format!("materials: {name}: {what}"))
}

pub(crate) fn family_of(word: &str) -> Option<Family> {
    match word {
        "solid" => Some(Family::Solid),
        "liquid" => Some(Family::Liquid),
        "granular" => Some(Family::Granular),
        _ => None,
    }
}

pub(crate) fn family_word(f: Family) -> &'static str {
    match f {
        Family::Solid => "solid",
        Family::Liquid => "liquid",
        Family::Granular => "granular",
    }
}

/// The key a line of a row sets, if it sets one: `key = value  # comment`.
fn line_key(line: &str) -> Option<&str> {
    let t = line.trim_start();
    let end = t.find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'))?;
    (end > 0 && t[end..].trim_start().starts_with('=')).then(|| &t[..end])
}

/// The keys a row of `family` may set, and the ones it must, both without `name` and `family`.
pub(crate) fn allowed(family: Family) -> (Vec<&'static str>, Vec<&'static str>) {
    let (must, may) = contract::keys(family);
    let skip = |k: &&str| *k != "name" && *k != "family";
    let required: Vec<&str> = contract::COMMON.iter().chain(must).copied().filter(skip).collect();
    let mut all = required.clone();
    all.extend(may.iter().copied().filter(skip));
    (all, required)
}

impl Base {
    pub(crate) fn builtin() -> Result<Base, LoadError> {
        let doc: toml::Table = toml::from_str(MATERIALS_TOML).map_err(|e| LoadError(format!("materials: {e}")))?;
        let parsed = doc.get("material").and_then(Value::as_array).ok_or_else(|| LoadError("materials: no rows".into()))?;
        let mut header = String::new();
        let mut blocks: Vec<Vec<String>> = Vec::new();
        for line in MATERIALS_TOML.split_inclusive('\n') {
            if line.trim() == "[[material]]" {
                blocks.push(Vec::new());
            }
            match blocks.last_mut() {
                Some(b) => b.push(line.to_string()),
                None => header.push_str(line),
            }
        }
        if blocks.len() != parsed.len() {
            return Err(LoadError("materials: the row text and the parsed rows disagree".into()));
        }
        let mut rows = Vec::with_capacity(parsed.len());
        for (v, lines) in parsed.iter().zip(blocks) {
            let raw = v.as_table().cloned().ok_or_else(|| LoadError("materials: a row is not a table".into()))?;
            let name = raw.get("name").and_then(Value::as_str).unwrap_or_default().to_string();
            let family = raw.get("family").and_then(Value::as_str).and_then(family_of).ok_or_else(|| fail(&name, "no family"))?;
            rows.push(BaseRow { name, family, raw, lines });
        }
        Ok(Base { header, rows })
    }

    fn row(&self, name: &str) -> Option<(usize, &BaseRow)> {
        self.rows.iter().enumerate().find(|(_, r)| r.name == name)
    }
}

/// `v` as `field`'s kind holds it: a whole number is a float where a float is wanted, and every number is finite in
/// the f32 the table keeps.
fn coerce(name: &str, key: &str, kind: Kind, v: &Value) -> Result<Value, LoadError> {
    let f32_ok = |x: f64| (x as f32).is_finite();
    match (kind, v) {
        (Kind::Float, Value::Integer(i)) => Ok(Value::Float(*i as f64)),
        (Kind::Float, Value::Float(x)) if f32_ok(*x) => Ok(Value::Float(*x)),
        (Kind::Float, _) => Err(fail(name, format!("{key} is a finite number"))),
        (Kind::Int, Value::Integer(i)) if (0..=u32::MAX as i64).contains(i) => Ok(Value::Integer(*i)),
        (Kind::Int, Value::Float(x)) if x.fract() == 0.0 && (0.0..=u32::MAX as f64).contains(x) => Ok(Value::Integer(*x as i64)),
        (Kind::Int, _) => Err(fail(name, format!("{key} is a whole number"))),
        (Kind::Rgb, Value::Array(a)) if a.len() == 3 => {
            let mut out = Vec::with_capacity(3);
            for c in a {
                match c {
                    Value::Integer(i) if (0..=255).contains(i) => out.push(Value::Integer(*i)),
                    Value::Float(x) if x.fract() == 0.0 && (0.0..=255.0).contains(x) => out.push(Value::Integer(*x as i64)),
                    _ => return Err(fail(name, format!("{key} is [r, g, b], each 0 to 255"))),
                }
            }
            Ok(Value::Array(out))
        }
        (Kind::Rgb, _) => Err(fail(name, format!("{key} is [r, g, b], each 0 to 255"))),
        (Kind::Text, Value::String(s)) => Ok(Value::String(s.clone())),
        (Kind::Text, _) => Err(fail(name, format!("{key} is a quoted string"))),
        (Kind::Choice(words), Value::String(s)) if words.contains(&s.as_str()) => Ok(Value::String(s.clone())),
        (Kind::Choice(words), _) => Err(fail(name, format!("{key} is one of {}", words.join(", ")))),
        (Kind::Bool, Value::Boolean(b)) => Ok(Value::Boolean(*b)),
        (Kind::Bool, _) => Err(fail(name, format!("{key} is true or false"))),
        (Kind::Table(parts), Value::Table(t)) => {
            let mut out = toml::Table::new();
            for (k, v) in t {
                let part = parts.iter().find(|p| p.key == k).ok_or_else(|| {
                    fail(name, format!("{key} has no part {k}; its parts are {}", parts.iter().map(|p| p.key).collect::<Vec<_>>().join(", ")))
                })?;
                out.insert(k.clone(), coerce(name, &format!("{key}.{k}"), part.kind, v)?);
            }
            Ok(Value::Table(out))
        }
        (Kind::Table(parts), _) => {
            Err(fail(name, format!("{key} is {{ {} }}", parts.iter().map(|p| format!("{} = ...", p.key)).collect::<Vec<_>>().join(", "))))
        }
    }
}

/// A value as a TOML row writes it.
pub(crate) fn value_text(v: &Value) -> String {
    match v {
        Value::Integer(i) => i.to_string(),
        Value::Float(x) => format!("{x:?}"),
        Value::String(s) => quoted(s),
        Value::Array(a) => format!("[{}]", a.iter().map(value_text).collect::<Vec<_>>().join(", ")),
        Value::Boolean(b) => b.to_string(),
        Value::Table(t) => format!("{{ {} }}", t.iter().map(|(k, v)| format!("{k} = {}", value_text(v))).collect::<Vec<_>>().join(", ")),
        _ => String::new(),
    }
}

/// A TOML basic string.
pub(crate) fn quoted(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || c == '\u{7f}' => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

impl Overrides {
    /// Reads override rows. Every name must be a built-in row, the family (where given) its own, every key one its
    /// family reads and every value of its key's kind. A change back to the built-in value is dropped.
    pub fn parse(src: &str) -> Result<Overrides, LoadError> {
        let base = Base::builtin()?;
        let doc: toml::Table = toml::from_str(src).map_err(|e| LoadError(format!("materials: {e}")))?;
        if let Some(k) = doc.keys().find(|k| *k != "material") {
            return Err(LoadError(format!("materials: {k} is not a row; rows start [[material]]")));
        }
        let empty = Vec::new();
        let given = match doc.get("material") {
            None => &empty,
            Some(v) => v.as_array().ok_or_else(|| LoadError("materials: rows start [[material]]".into()))?,
        };
        let mut rows: Vec<(usize, String, BTreeMap<String, Patch>)> = Vec::new();
        for row in given {
            let row = row.as_table().ok_or_else(|| LoadError("materials: rows start [[material]]".into()))?;
            let name = row.get("name").and_then(Value::as_str).ok_or_else(|| LoadError("materials: a row has no name".into()))?;
            let (at, b) = base.row(name).ok_or_else(|| fail(name, "no built-in material has this name"))?;
            if rows.iter().any(|(i, _, _)| *i == at) {
                return Err(fail(name, "the row comes twice"));
            }
            let whole = match row.get("family") {
                None => false,
                Some(f) if f.as_str() == Some(family_word(b.family)) => true,
                Some(_) => return Err(fail(name, format!("family is {}; a row cannot change family", family_word(b.family)))),
            };
            let (keys, required) = allowed(b.family);
            let mut patches = BTreeMap::new();
            for (k, v) in row.iter().filter(|(k, _)| *k != "name" && *k != "family") {
                let field = fields::field(k).filter(|_| keys.contains(&k.as_str()));
                let Some(field) = field else {
                    return Err(fail(name, format!("{k} has no reader in the {} family", family_word(b.family))));
                };
                if v.as_str() == Some("") {
                    if required.contains(&k.as_str()) {
                        return Err(fail(name, format!("{k} is required in the {} family", family_word(b.family))));
                    }
                    if b.raw.contains_key(k) {
                        patches.insert(k.clone(), Patch::Unset);
                    }
                    continue;
                }
                let v = coerce(name, k, field.kind, v)?;
                if b.raw.get(k) != Some(&v) {
                    patches.insert(k.clone(), Patch::Set(v));
                }
            }
            if whole {
                for k in b.raw.keys().filter(|k| *k != "name" && *k != "family" && !row.contains_key(*k)) {
                    if required.contains(&k.as_str()) {
                        return Err(fail(name, format!("a whole row (one with family) needs every key; {k} is missing")));
                    }
                    patches.insert(k.clone(), Patch::Unset);
                }
            }
            rows.push((at, name.to_string(), patches));
        }
        rows.sort_by_key(|(i, _, _)| *i);
        Ok(Overrides { rows: rows.into_iter().map(|(_, n, p)| (n, p)).collect() })
    }

    /// The rows, in table order, with what each changes.
    pub fn rows(&self) -> &[(String, BTreeMap<String, Patch>)] {
        &self.rows
    }

    fn patches(&self, name: &str) -> Option<&BTreeMap<String, Patch>> {
        self.rows.iter().find(|(n, _)| n == name).map(|(_, p)| p)
    }

    /// The rows as `data/materials.toml` text: `every` adds the rows not overridden (and, for whole rows, the file's
    /// header), `whole` writes every key of a row where otherwise only its name and the keys it changes are written.
    /// With no overrides, `export(true, true)` is the built-in file exactly.
    pub fn export(&self, every: bool, whole: bool) -> Result<String, LoadError> {
        let base = Base::builtin()?;
        let mut out = String::new();
        if every && whole {
            out.push_str(&base.header);
        }
        for b in &base.rows {
            let patches = self.patches(&b.name);
            if patches.is_none() && !every {
                continue;
            }
            let none = BTreeMap::new();
            let patches = patches.unwrap_or(&none);
            if whole {
                whole_row(&mut out, b, patches);
            } else {
                if !out.is_empty() {
                    out.push('\n');
                }
                out.push_str(&format!("[[material]]\nname = {}\n", quoted(&b.name)));
                for f in fields::FIELDS {
                    match patches.get(f.key) {
                        Some(Patch::Set(v)) => out.push_str(&format!("{} = {}\n", f.key, value_text(v))),
                        Some(Patch::Unset) => out.push_str(&format!("{} = \"\"\n", f.key)),
                        None => {}
                    }
                }
            }
        }
        if whole && !out.ends_with('\n') {
            out.push('\n');
        }
        Ok(out)
    }

    /// The built-in table with these rows laid over it, through the table's own contract and the sanity checks.
    pub fn table(&self) -> Result<Table, LoadError> {
        let table = Table::parse(&self.export(true, true)?)?;
        sanity::check(&table)?;
        Ok(table)
    }
}

/// One row written whole: the built-in lines, a changed key's line rewritten (its comment, which was about the old
/// value, dropped), a taken-out key's line left out, and an added key put before `source`.
fn whole_row(out: &mut String, b: &BaseRow, patches: &BTreeMap<String, Patch>) {
    let added: Vec<String> = fields::FIELDS
        .iter()
        .filter(|f| !b.raw.contains_key(f.key))
        .filter_map(|f| match patches.get(f.key) {
            Some(Patch::Set(v)) => Some(format!("{} = {}\n", f.key, value_text(v))),
            _ => None,
        })
        .collect();
    let mut placed = false;
    for line in &b.lines {
        let key = line_key(line);
        if key == Some("source") && !placed {
            added.iter().for_each(|a| out.push_str(a));
            placed = true;
        }
        match key.and_then(|k| patches.get(k).map(|p| (k, p))) {
            Some((k, Patch::Set(v))) => out.push_str(&format!("{k} = {}\n", value_text(v))),
            Some((_, Patch::Unset)) => {}
            None => {
                out.push_str(line);
                if !line.ends_with('\n') {
                    out.push('\n');
                }
            }
        }
    }
    if !placed {
        added.iter().for_each(|a| out.push_str(a));
    }
}
