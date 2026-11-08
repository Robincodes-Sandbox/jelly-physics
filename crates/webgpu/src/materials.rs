//! The material editor's way in on the GPU path (pixel-game-4#229): the table `GpuView::create` and `create_flats`
//! build over, the built-in one with a person's override rows laid over it. The GPU bakes the table into its buffers
//! when a view is built, so a change takes effect on the next view.

use jp_materials::Table;
use jp_materials::edit::Overrides;
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

thread_local! {
    static TABLE: RefCell<Option<Table>> = const { RefCell::new(None) };
}

pub(crate) fn table() -> Result<Table, String> {
    match TABLE.with(|t| t.borrow().clone()) {
        Some(t) => Ok(t),
        None => Table::builtin().map_err(|e| e.0),
    }
}

/// Builds views from here on over the built-in table with `rows` (the `data/materials.toml` row format) laid over
/// it; no rows go back to the built-in table. Refused with why, the table in use unchanged.
#[wasm_bindgen]
pub fn use_materials(rows: &str) -> Result<(), JsError> {
    let o = Overrides::parse(rows).map_err(|e| JsError::new(&e.0))?;
    let t = o.table().map_err(|e| JsError::new(&e.0))?;
    TABLE.with(|x| *x.borrow_mut() = (!o.rows().is_empty()).then_some(t));
    Ok(())
}
