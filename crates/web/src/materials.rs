//! The material editor's way in (pixel-game-4#229): the viewer writes a person's override rows, in the
//! `data/materials.toml` row format, into the inbox; these check them, read them back normalised, export them, or set
//! them as the table every viewer `jp_create` and `jp_load` build from next. Text comes back through the outbox.

use jp_materials::Table;
use jp_materials::edit::{Overrides, json};
use std::cell::RefCell;

thread_local! {
    /// The table new viewers are built over; none for the built-in one.
    static TABLE: RefCell<Option<Table>> = const { RefCell::new(None) };
    static OUTBOX: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// The table a new viewer is built over.
pub(crate) fn table() -> Result<Table, String> {
    match TABLE.with(|t| t.borrow().clone()) {
        Some(t) => Ok(t),
        None => Table::builtin().map_err(|e| e.0),
    }
}

/// The inbox's bytes as override rows.
fn inbox() -> Result<Overrides, String> {
    let bytes = crate::INBOX.with(|b| std::mem::take(&mut *b.borrow_mut()));
    let text = String::from_utf8(bytes).map_err(|_| "materials: the rows are not UTF-8".to_string())?;
    Overrides::parse(&text).map_err(|e| e.0)
}

/// `r`'s text into the outbox, returning its length; or u32::MAX with the reason in `jp_error`.
fn reply(r: Result<String, String>) -> u32 {
    match r {
        Ok(text) => OUTBOX.with(|o| {
            let mut o = o.borrow_mut();
            *o = text.into_bytes();
            o.len() as u32
        }),
        Err(e) => {
            crate::ERROR.with(|x| *x.borrow_mut() = e);
            u32::MAX
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn jp_outbox() -> *const u8 {
    OUTBOX.with(|o| o.borrow().as_ptr())
}

/// The fields and every built-in row as JSON (`jp_materials::edit::json::defaults`); its length, read from `jp_outbox`.
#[unsafe(no_mangle)]
pub extern "C" fn jp_materials_defaults() -> u32 {
    reply(json::defaults().map_err(|e| e.0))
}

/// Checks the override rows in the inbox against the contract and the sanity bounds: 0, or u32::MAX with why.
#[unsafe(no_mangle)]
pub extern "C" fn jp_materials_check() -> u32 {
    let r = inbox().and_then(|o| o.table().map_err(|e| e.0));
    reply(r.map(|_| String::new()))
}

/// Builds every viewer from here on over the built-in table with the inbox's rows laid over it; empty rows go back
/// to the built-in table. 0, or u32::MAX with why, the table in use unchanged.
#[unsafe(no_mangle)]
pub extern "C" fn jp_materials_use() -> u32 {
    let r = inbox().and_then(|o| {
        let custom = !o.rows().is_empty();
        let t = o.table().map_err(|e| e.0)?;
        TABLE.with(|x| *x.borrow_mut() = custom.then_some(t));
        Ok(String::new())
    });
    reply(r)
}

/// The inbox's rows normalised, as JSON (`json::overrides`), for an import; the length, or u32::MAX with why.
#[unsafe(no_mangle)]
pub extern "C" fn jp_materials_import() -> u32 {
    reply(inbox().and_then(|o| {
        o.table().map_err(|e| e.0)?;
        Ok(json::overrides(&o))
    }))
}

/// The inbox's rows as `data/materials.toml` text: `every` 1 adds the rows not overridden, `whole` 1 writes whole
/// rows (`Overrides::export`). The length, or u32::MAX with why.
#[unsafe(no_mangle)]
pub extern "C" fn jp_materials_export(every: u32, whole: u32) -> u32 {
    reply(inbox().and_then(|o| o.export(every == 1, whole == 1).map_err(|e| e.0)))
}
