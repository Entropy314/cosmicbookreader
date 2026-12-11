use leptos::prelude::*;
use wasm_bindgen::JsCast;
use leptos::task::spawn_local;

use crate::invoke;
use crate::reading::reading_target;
use crate::types::ReadingStatus;
use crate::state::{matches_search, save_directory, AppContext, Availability, ViewMode};

use super::comic_card::BookList;
use super::empty_state::EmptyState;
use super::shelves_view::ShelvesView;
use super::toolbar::LibraryToolbar;

#[component]
pub fn LibraryView() -> impl IntoView {
    let ctx = use_context::<AppContext>().unwrap();
    let visible_books = Memo::new(move |_| {
        ctx.library.with(|books| {
            books
                .iter()
                .filter(|c| matches_search(c, &ctx.search_query.get(), ctx.availability.get()))
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    let resume = Memo::new(move |_| {
        let id = ctx.last_opened.get();
        ctx.library.with(|books| {
            let recent = books.iter().find(|c| Some(&c.id) == id.as_ref()).or_else(||
                books.iter().filter(|c| c.reading.updated_at > 0).max_by_key(|c| c.reading.updated_at))?;
            let series: Vec<_> = books.iter().filter(|c| c.series == recent.series).cloned().collect();
            reading_target(&series).cloned()
        })
    });
    let keyboard = window_event_listener(leptos::ev::keydown, move |e| {
        if event_target::<web_sys::Element>(&e)
            .closest("input, textarea, select, [contenteditable]")
            .ok()
            .flatten()
            .is_some()
        {
            return;
        }
        if (e.ctrl_key() || e.meta_key()) && e.key() == "a" {
            let series = ctx.selected_series.get_untracked();
            if series.is_none() && ctx.view_mode.get_untracked() == ViewMode::Shelves {
                return;
            }
            e.prevent_default();
            let query = if series.is_some() {
                ctx.series_query.get_untracked()
            } else {
                ctx.search_query.get_untracked()
            };
            let ids = ctx.library.with_untracked(|books| {
                books
                    .iter()
                    .filter(|c| {
                        series.as_ref().is_none_or(|s| &c.series == s)
                            && matches_search(c, &query, ctx.availability.get_untracked())
                    })
                    .map(|c| c.id.clone())
                    .collect()
            });
            ctx.selected_comics.set(ids);
        } else if e.key() == "/" && !e.ctrl_key() && !e.meta_key() && !e.alt_key() {
            if let Some(input) = document().query_selector(".search-input").ok().flatten()
                .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok())
            {
                e.prevent_default();
                let _ = input.focus();
            }
        } else if e.key() == "Escape" {
            ctx.drive_panel_open.set(false);
            ctx.settings_open.set(false);
            ctx.selected_comics.update(|s| s.clear());
        }
    });
    on_cleanup(move || keyboard.remove());

    // On mount: paint the persisted library, then refresh it from disk in the
    // background so a fast start can't show a stale list.
    if ctx.library.with_untracked(|l| l.is_empty()) {
        spawn_local(async move {
            ctx.is_loading_library.set(true);
            if let Ok(comics) = invoke::get_library().await {
                ctx.library.set(comics);
            }
            ctx.is_loading_library.set(false);

            // Rescan every folder the library draws from, so chapters added
            // to any of them appear without re-picking the folder.
            if let Ok(comics) = invoke::refresh_library().await {
                ctx.library.set(comics);
            }
        });
    }

    let open_folder = Callback::new(move |()| {
        spawn_local(async move {
            match invoke::pick_directory().await {
                Ok(Some(dir)) => {
                    ctx.is_loading_library.set(true);
                    ctx.current_directory.set(Some(dir.clone()));
                    ctx.selected_series.set(None);
                    save_directory(&dir);

                    match invoke::scan_directory(&dir).await {
                        Ok(comics) => {
                            ctx.library.set(comics);
                        }
                        Err(e) => ctx.error_message.set(Some(e)),
                    }
                    ctx.is_loading_library.set(false);
                }
                Ok(None) => {}
                Err(e) => ctx.error_message.set(Some(e)),
            }
        });
    });

    let add_files = Callback::new(move |()| {
        spawn_local(async move {
            match invoke::pick_files().await {
                Ok(comics) => ctx.library.set(comics),
                Err(e) => ctx.error_message.set(Some(e)),
            }
        });
    });

    let library_empty = move || ctx.library.with(|l| l.is_empty());
    let is_loading = move || ctx.is_loading_library.get();

    view! {
        <div class="library-view">
            <LibraryToolbar on_open=open_folder on_add_files=add_files />
            {move || ctx.settings_open.get().then(|| view! {
                <div class="drive-backdrop" on:click=move |_| ctx.settings_open.set(false)></div>
                <super::settings_panel::SettingsPanel />
            })}
            {move || ctx.drive_panel_open.get().then(|| view! {
                <div class="drive-backdrop" on:click=move |_| ctx.drive_panel_open.set(false)></div>
                <super::drive_panel::DrivePanel />
            })}

            // Error banner
            {move || ctx.error_message.get().map(|msg| view! {
                <div class="error-banner" role="alert">
                    <span>{msg}</span>
                    <button class="error-close" aria-label="Dismiss error" on:click=move |_| ctx.error_message.set(None)>"×"</button>
                </div>
            })}

            // Loading overlay
            {move || is_loading().then(|| view! {
                <div class="library-loading" role="status">
                    <div class="spinner" aria-hidden="true"></div>
                    <p>"Updating your library…"</p>
                </div>
            })}

            <Show when=move || ctx.selected_series.get().is_none() && ctx.search_query.get().is_empty()
                && ctx.availability.get() == Availability::All>
                {move || resume.get().map(|book| view! { <ResumeBanner book /> })}
            </Show>

            // Library content
            {move || {
                if library_empty() && !is_loading() {
                    view! { <EmptyState on_import=add_files /> }.into_any()
                } else if ctx.view_mode.get() == ViewMode::Shelves {
                    view! { <ShelvesView /> }.into_any()
                } else {
                    view! {
                        <section class="all-books-view">
                            <div class="title-library-header"><h1>"All books"</h1>
                                <p>{move || format!("Showing {} of {} books", visible_books.with(Vec::len), ctx.library.with(Vec::len))}</p>
                            </div>
                            <BookList comics=visible_books />
                        </section>
                    }.into_any()
                }
            }}
        </div>
    }
}

#[component]
fn ResumeBanner(book: crate::types::ComicBook) -> impl IntoView {
    let ctx = use_context::<AppContext>().unwrap();
    let reading = book.reading.status == ReadingStatus::Reading;
    let id = book.id.clone();
    if !ctx.cover_cache.with_untracked(|c| c.contains_key(&id)) {
        let load = id.clone();
        spawn_local(async move {
            if let Ok(Some(uri)) = invoke::get_cover(&load).await {
                ctx.cover_cache.update(|c| { c.insert(load, uri); });
            }
        });
    }
    let cover = {
        let id = id.clone();
        move || ctx.cover_cache.with(|c| c.get(&id).cloned())
    };
    // Page progress only when it is real: a started book with a known length.
    let page = match (reading, book.reading.last_page, book.page_count) {
        (true, Some(last), Some(total)) if total > 0 => Some(((last + 1).min(total), total)),
        _ => None,
    };
    let hue = book.series.bytes().fold(0u32, |n, b| n.wrapping_mul(31).wrapping_add(b as u32)) % 360;
    let initial: String = book.series.chars().next().into_iter().flat_map(char::to_uppercase).collect();
    view! {
        <a class="continue-reading" href=format!("/read/{}", book.id)>
            <span class="continue-cover" style=format!("--cover-hue: {hue}")>
                {move || match cover() {
                    Some(uri) => view! { <img class="cover-img" src=uri alt="" /> }.into_any(),
                    None => view! { <span class="series-initials" aria-hidden="true">{initial.clone()}</span> }.into_any(),
                }}
            </span>
            <span class="continue-info">
                <small>{if reading { "Continue reading" } else { "Read next unread" }}</small>
                <strong>{book.title}</strong>
                {page.map(|(n, total)| view! {
                    <span class="continue-page">{format!("Page {n} of {total}")}</span>
                    <progress class="series-reading-progress" aria-label="Page progress" max=total value=n></progress>
                })}
            </span>
            <span class="continue-action btn-primary">{if reading { "Resume" } else { "Read" }}</span>
        </a>
    }
}
