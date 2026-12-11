use leptos::prelude::*;

use crate::{
    state::{AppContext, Availability, ShelfSort, ViewMode},
};

#[component]
pub fn LibraryToolbar(on_open: Callback<()>, on_add_files: Callback<()>) -> impl IntoView {
    let ctx = use_context::<AppContext>().unwrap();
    let query = move || {
        if ctx.selected_series.get().is_some() {
            ctx.series_query
        } else {
            ctx.search_query
        }
    };
    let select_view = move |mode| {
        ctx.selected_series.set(None);
        ctx.selected_comics.update(|selected| selected.clear());
        ctx.view_mode.set(mode);
    };
    view! {
        <header class="library-header">
            <div class="library-toolbar">
                <button class="library-brand" on:click=move |_| select_view(ViewMode::Shelves) aria-label="Cosmic Book Reader library">
                    <span class="brand-mark" aria-hidden="true">"C"</span>
                    <span>"Cosmic"</span>
                </button>
                <div class="library-actions">
                    <button class="btn-secondary drive-toggle" title=move || ctx.drive_status.get().error.unwrap_or_default()
                        aria-expanded=move || ctx.drive_panel_open.get().to_string()
                        aria-controls="drive-panel"
                        on:click=move |_| { ctx.settings_open.set(false); ctx.drive_panel_open.update(|open| *open = !*open) }>
                        <span class="status-dot" data-state=move || drive_chip(&ctx.drive_status.get()).0 aria-hidden="true"></span>
                        {move || drive_chip(&ctx.drive_status.get()).1}
                    </button>
                    <details class="add-books-menu">
                        <summary class:btn-primary=move || ctx.library.with(Vec::is_empty) class:btn-secondary=move || !ctx.library.with(Vec::is_empty)>"＋ Add books"</summary>
                        <div class="add-books-options">
                            <button on:click=move |e: leptos::ev::MouseEvent| {
                                if let Some(element) = event_target::<web_sys::Element>(&e).closest("details").ok().flatten() { let _ = element.remove_attribute("open"); }
                                on_open.run(());
                            }>"Open a folder"<small>"Include all its subfolders"</small></button>
                            <button on:click=move |e: leptos::ev::MouseEvent| {
                                if let Some(element) = event_target::<web_sys::Element>(&e).closest("details").ok().flatten() { let _ = element.remove_attribute("open"); }
                                on_add_files.run(());
                            }>"Choose files"<small>"Add individual books"</small></button>
                        </div>
                    </details>
                    <button class="btn-secondary icon-only" aria-label="Settings"
                        aria-expanded=move || ctx.settings_open.get().to_string() aria-controls="settings-panel"
                        on:click=move |_| { ctx.drive_panel_open.set(false); ctx.settings_open.update(|open| *open = !*open) }>
                        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
                            <path d="M4 7h10M18 7h2M4 17h2M10 17h10" /><circle cx="16" cy="7" r="2" /><circle cx="8" cy="17" r="2" />
                        </svg>
                    </button>
                </div>
            </div>
            <div class="library-browse-controls">
                <div class="search-field">
                    <span aria-hidden="true">"⌕"</span>
                    <input type="search" class="search-input"
                        placeholder=move || if ctx.selected_series.get().is_some() { "Search chapters" } else { "Search titles" }
                        aria-label=move || if ctx.selected_series.get().is_some() { "Search this title" } else { "Search your library" }
                        prop:value=move || query().get()
                        on:input=move |e| { query().set(event_target_value(&e)); ctx.selected_comics.update(|s| s.clear()); }
                    />
                    <Show when=move || !query().get().is_empty()>
                        <button class="icon-button" aria-label="Clear search" on:click=move |_| {
                            query().set(String::new()); ctx.selected_comics.update(|s| s.clear());
                        }>"×"</button>
                    </Show>
                </div>
                <div class="availability-options" role="group" aria-label="Book availability">
                    {[(Availability::All, "Everything"), (Availability::Offline, "On this device"), (Availability::Cloud, "In Drive")].into_iter().map(|(filter, label)| view! {
                        <button class="filter-button" aria-pressed=move || (ctx.availability.get() == filter).to_string()
                            on:click=move |_| { ctx.availability.set(filter); ctx.selected_comics.update(|s| s.clear()); }>{label}</button>
                    }).collect_view()}
                    <Show when=move || ctx.view_mode.get() == ViewMode::Shelves && ctx.selected_series.get().is_none()>
                        <select class="sort-select" aria-label="Sort titles"
                            prop:value=move || if ctx.shelf_sort.get() == ShelfSort::Recent { "recent" } else { "title" }
                            on:change=move |e| ctx.shelf_sort.set(if event_target_value(&e) == "recent" { ShelfSort::Recent } else { ShelfSort::Title })>
                            <option value="title">"A–Z"</option>
                            <option value="recent">"Recently read"</option>
                        </select>
                    </Show>
                </div>
                <div class="view-options" role="group" aria-label="Library organization">
                    <button class="btn-view-toggle" aria-pressed=move || (ctx.view_mode.get() == ViewMode::Shelves).to_string()
                        title="Group books by title" on:click=move |_| select_view(ViewMode::Shelves)>"Titles"</button>
                    <button class="btn-view-toggle" aria-pressed=move || (ctx.view_mode.get() == ViewMode::Grid).to_string()
                        title="List every book" on:click=move |_| select_view(ViewMode::Grid)>"All books"</button>
                </div>
            </div>
        </header>
    }
}

/// Quiet by default: the chip only speaks when the user has to act.
/// Healthy and background-syncing states are both just "Drive".
fn drive_chip(status: &crate::types::DriveStatus) -> (&'static str, String) {
    if status.error.is_some() {
        ("error", "Sync failed".into())
    } else if status.connected {
        ("ok", "Drive".into())
    } else {
        ("idle", "Connect Drive".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::DriveStatus;

    #[test]
    fn chip_is_quiet_unless_action_is_needed() {
        let mut s = DriveStatus::default();
        assert_eq!(drive_chip(&s), ("idle", "Connect Drive".into()));
        s.connected = true;
        s.busy = true;
        s.last_sync = Some(1);
        assert_eq!(drive_chip(&s), ("ok", "Drive".into()));
        s.error = Some("x".into());
        assert_eq!(drive_chip(&s).0, "error");
        s.error = None; // a later successful sync clears the error: back to quiet
        assert_eq!(drive_chip(&s).0, "ok");
    }
}
