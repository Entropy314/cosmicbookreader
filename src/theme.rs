//! Applies the chosen theme by setting `data-theme` on <html>; all colours live in CSS tokens.
use wasm_bindgen::{closure::Closure, JsCast};

use crate::state::ThemePref;

fn system_prefers_light() -> bool {
    web_sys::window()
        .and_then(|w| w.match_media("(prefers-color-scheme: light)").ok().flatten())
        .is_some_and(|m| m.matches())
}

/// Browser/status-bar colour per concrete theme; matches each theme's --bg-toolbar.
fn chrome_color(theme: &str) -> &'static str {
    match theme {
        "light" => "#ffffff",
        "sepia" => "#ebdfc6",
        "amoled" => "#000000",
        _ => "#151c25",
    }
}

pub fn apply(pref: ThemePref) {
    let theme = pref.resolve(system_prefers_light());
    let Some(document) = web_sys::window().and_then(|w| w.document()) else { return };
    if let Some(root) = document.document_element() {
        let _ = root.set_attribute("data-theme", theme);
    }
    if let Ok(Some(meta)) = document.query_selector("meta[name=theme-color]") {
        let _ = meta.set_attribute("content", chrome_color(theme));
    }
}

/// Calls `on_change` whenever the OS light/dark setting flips. Lives for the whole app.
pub fn watch_system(on_change: impl Fn() + 'static) {
    let Some(query) = web_sys::window().and_then(|w| w.match_media("(prefers-color-scheme: light)").ok().flatten()) else { return };
    let callback = Closure::<dyn Fn()>::new(on_change);
    query.set_onchange(Some(callback.as_ref().unchecked_ref()));
    callback.forget();
}
