use std::collections::BTreeMap;

use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::invoke;
use crate::reading::SeriesProgress;
use crate::state::{matches_search, AppContext, Availability, ContextMenuState, ContextMenuTarget, ShelfSort};
use crate::types::ComicBook;

use super::series_detail_view::SeriesDetailView;

fn group_series(
    comics: &[ComicBook],
    query: &str,
    availability: Availability,
) -> Vec<(String, Vec<ComicBook>)> {
    let query = query.trim().to_lowercase();
    let mut groups: BTreeMap<String, Vec<ComicBook>> = BTreeMap::new();
    for comic in comics {
        groups
            .entry(comic.series.clone())
            .or_default()
            .push(comic.clone());
    }
    groups
        .into_iter()
        .filter(|(_, books)| {
            books
                .iter()
                .any(|book| matches_search(book, &query, availability))
        })
        .collect()
}

/// Stable sort: "Recent" puts the most recently read title first; unread titles keep title order.
fn sort_series(groups: &mut [(String, Vec<ComicBook>)], sort: ShelfSort) {
    if sort == ShelfSort::Recent {
        groups.sort_by_key(|(_, books)| std::cmp::Reverse(books.iter().map(|b| b.reading.updated_at).max()));
    }
}

/// Always-mounted Shelves component. Switches between the series-card grid
/// and the detail view internally so Leptos never has to reconcile two
/// different top-level branches when navigating between series.
#[component]
pub fn ShelvesView() -> impl IntoView {
    let ctx = use_context::<AppContext>().unwrap();

    view! {
        {move || match ctx.selected_series.get() {
            // ── Series detail ──────────────────────────────────────────
            // Pass the series name as a prop so the component is
            // re-executed (not just reconciled in place) when the series
            // changes, giving every internal closure a fresh capture.
            Some(series) => view! {
                <SeriesDetailView series=series />
            }.into_any(),

            // ── Series grid ────────────────────────────────────────────
            None => {
                let series_list = Memo::new(move |_| {
                    ctx.library.with(|lib| {
                        let mut groups = group_series(lib, &ctx.search_query.get(), ctx.availability.get());
                        sort_series(&mut groups, ctx.shelf_sort.get());
                        groups
                    })
                });

                view! {
                    <div class="title-library">
                    <div class="title-library-header">
                        <h1>"Library"</h1>
                        <p>{move || series_list.with(|groups| {
                            let titles = groups.len();
                            let books: usize = groups.iter().map(|(_, books)| books.len()).sum();
                            format!("{titles} {} · {books} {}", if titles == 1 { "title" } else { "titles" }, if books == 1 { "book" } else { "books" })
                        })}</p>
                    </div>
                    <Show when=move || series_list.with(Vec::is_empty)>
                        <super::empty_state::NoResults />
                    </Show>
                    <div class="comic-grid title-grid">
                        <For
                            each=move || series_list.get()
                            key=|(series, comics)| (series.clone(), comics.iter().map(|c| (c.id.clone(), c.path.clone(), c.title.clone(), c.downloaded, c.reading.clone())).collect::<Vec<_>>())
                            children=move |(series, comics)| view! {
                                <SeriesCard series=series comics=comics />
                            }
                        />
                    </div>
                    </div>
                }.into_any()
            }
        }}
    }
}

/// One wording for every title: where its books are, without guessing.
fn availability_label(comics: &[ComicBook]) -> String {
    let local = comics.iter().filter(|c| c.downloaded).count();
    let cloud = comics.iter().filter(|c| !c.downloaded && c.id.starts_with("drive-")).count();
    match (local, cloud) {
        (l, 0) if l == comics.len() => "On this device".into(),
        (0, c) if c == comics.len() => "In Drive".into(),
        (l, 0) => format!("{l} on this device"),
        (0, c) => format!("{c} in Drive"),
        (l, c) => format!("{l} on this device · {c} in Drive"),
    }
}

#[component]
fn SeriesCard(series: String, comics: Vec<ComicBook>) -> impl IntoView {
    let ctx = use_context::<AppContext>().unwrap();
    let count = comics.len();
    let progress = SeriesProgress::from_books(&comics);
    let issue_label = if count == 1 {
        "1 book".to_string()
    } else {
        format!("{count} books")
    };
    let downloaded = comics.iter().filter(|c| c.downloaded).count();
    let availability = availability_label(&comics);
    let cover_book = comics
        .iter()
        .find(|c| c.downloaded)
        .or_else(|| comics.first());
    let first_id = cover_book.map(|c| c.id.clone()).unwrap_or_default();

    // Prefer an offline book; requesting a cover never downloads an archive.
    let load_id = first_id.clone();
    spawn_local(async move {
        let already = ctx.cover_cache.with_untracked(|c| c.contains_key(&load_id));
        if !already {
            if let Ok(Some(uri)) = invoke::get_cover(&load_id).await {
                ctx.cover_cache.update(|c| {
                    c.insert(load_id, uri);
                });
            }
        }
    });

    let cover_id = StoredValue::new(first_id.clone());
    let cover_uri = move || {
        ctx.cover_cache
            .with(|c| c.get(&cover_id.get_value()).cloned())
    };

    let series_sv = StoredValue::new(series.clone());
    let hue = series
        .bytes()
        .fold(0u32, |sum, b| sum.wrapping_mul(31).wrapping_add(b as u32))
        % 360;
    let on_click = move |_| {
        ctx.series_query.set(String::new());
        ctx.selected_comics.update(|selected| selected.clear());
        ctx.selected_series.set(Some(series_sv.get_value()));
    };

    let ctx_ids: Vec<String> = comics.iter().map(|c| c.id.clone()).collect();
    let on_contextmenu = move |e: leptos::ev::MouseEvent| {
        e.prevent_default();
        ctx.context_menu.set(Some(ContextMenuState {
            x: e.client_x() as f64,
            y: e.client_y() as f64,
            target: ContextMenuTarget::Series {
                ids: ctx_ids.clone(),
            },
        }));
    };

    view! {
        <article class="series-card" on:contextmenu=on_contextmenu.clone()>
            <button type="button" class="series-open" on:click=on_click aria-label=format!("Browse {count} books in {series}")>
                <span class="series-cover" style=format!("--cover-hue: {hue}")>
                    {move || match cover_uri() {
                        Some(uri) => view! { <img class="cover-img" src=uri alt="" loading="lazy" /> }.into_any(),
                        None => view! {
                            <span></span>
                            <span class="series-cover-title" aria-hidden="true">{series_sv.get_value()}</span>
                        }.into_any(),
                    }}
                    {(downloaded == 0).then(|| view! { <span class="cover-badge">"In Drive"</span> })}
                </span>
                <span class="series-card-info">
                    <span class="comic-title">{series_sv.get_value()}</span>
                    <span class="comic-format">{issue_label}</span>
                    <span class="series-availability" class:offline=(downloaded > 0)>{availability}</span>
                    <span class="series-reading-label">{progress.label()}</span>
                    <progress class="series-reading-progress" aria-label=format!("Reading progress for {series}") max=progress.total value=progress.completed></progress>
                </span>
            </button>
            <button class="icon-button series-more" on:click=on_contextmenu.clone()
                aria-label=format!("Actions for {series}")>"⋯"</button>
        </article>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::ComicFormat;

    #[test]
    fn recent_sort_puts_latest_read_first_and_keeps_title_order_otherwise() {
        let book = |series: &str, updated_at| {
            let mut b = ComicBook {
                id: series.into(), path: String::new(), title: series.into(), series: series.into(),
                format: ComicFormat::Cbz, page_count: None, downloaded: true, reading: Default::default(),
            };
            b.reading.updated_at = updated_at;
            (series.to_string(), vec![b])
        };
        let mut groups = vec![book("A", 0), book("B", 5), book("C", 9), book("D", 0)];
        sort_series(&mut groups, ShelfSort::Recent);
        let names: Vec<_> = groups.iter().map(|g| g.0.as_str()).collect();
        assert_eq!(names, ["C", "B", "A", "D"]);
    }

    #[test]
    fn availability_names_both_places_for_mixed_titles() {
        let book = |id: &str, downloaded| ComicBook {
            id: id.into(),
            path: String::new(),
            title: id.into(),
            series: "S".into(),
            format: ComicFormat::Cbz,
            page_count: None,
            downloaded,
            reading: Default::default(),
        };
        assert_eq!(availability_label(&[book("a", true)]), "On this device");
        assert_eq!(availability_label(&[book("drive-a", false)]), "In Drive");
        assert_eq!(
            availability_label(&[book("a", true), book("drive-b", false), book("drive-c", false)]),
            "1 on this device · 2 in Drive"
        );
    }

    #[test]
    fn chapter_search_keeps_the_whole_title_group_and_reading_order() {
        let comic = |title: &str, series: &str| ComicBook {
            id: title.into(),
            path: String::new(),
            title: title.into(),
            series: series.into(),
            format: ComicFormat::Cbz,
            page_count: None,
            downloaded: false,
            reading: Default::default(),
        };
        let books = vec![
            comic("Saga 1", "Saga"),
            comic("Saga 2", "Saga"),
            comic("Batman 1", "Batman"),
        ];
        let groups = group_series(&books, "  SAGA 2 ", Availability::All);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].0, "Saga");
        assert_eq!(groups[0].1, books[..2]);
        assert_eq!(group_series(&books, "", Availability::All).len(), 2);
        assert!(group_series(&books, "unknown", Availability::All).is_empty());
        let mut mixed = books[..2].to_vec();
        mixed[0].downloaded = true;
        mixed[1].id = "drive-cloud".into();
        assert_eq!(group_series(&mixed, "Saga", Availability::Offline)[0].1.len(), 2);
        assert!(group_series(&mixed, "Saga 2", Availability::Offline).is_empty());
        assert_eq!(group_series(&mixed, "Saga 2", Availability::Cloud).len(), 1);
    }
}
