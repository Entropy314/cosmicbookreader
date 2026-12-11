use leptos::prelude::*;

use crate::state::{save_setting, AppContext, ThemePref};

/// App-wide preferences in a side sheet (same look as the Drive sheet).
#[component]
pub fn SettingsPanel() -> impl IntoView {
    let ctx = use_context::<AppContext>().unwrap();
    let pick = move |pref: ThemePref| {
        save_setting("theme", pref.key());
        ctx.theme.set(pref);
    };

    view! {
        <section class="drive-panel settings-panel" id="settings-panel" role="dialog" aria-labelledby="settings-heading">
            <div class="drive-heading-row">
                <h2 id="settings-heading">"Settings"</h2>
                <button class="icon-button" aria-label="Close settings" on:click=move |_| ctx.settings_open.set(false)>"×"</button>
            </div>
            <fieldset class="theme-fieldset">
                <legend>"Appearance"</legend>
                <div class="theme-options">
                    {ThemePref::ALL.into_iter().map(|pref| view! {
                        <label class="theme-option">
                            <input type="radio" name="theme" value=pref.key()
                                prop:checked=move || ctx.theme.get() == pref
                                on:change=move |_| pick(pref) />
                            {if pref == ThemePref::System {
                                view! {
                                    <span class="theme-swatch theme-swatch-split" aria-hidden="true">
                                        <span class="theme-half" data-theme="light"><i class="sw-card"></i><i class="sw-accent"></i></span>
                                        <span class="theme-half" data-theme="dark"><i class="sw-card"></i><i class="sw-accent"></i></span>
                                    </span>
                                }.into_any()
                            } else {
                                view! {
                                    <span class="theme-swatch" data-theme=pref.key() aria-hidden="true">
                                        <i class="sw-card"></i><i class="sw-accent"></i>
                                    </span>
                                }.into_any()
                            }}
                            <span class="theme-name">{pref.label()}</span>
                        </label>
                    }).collect_view()}
                </div>
            </fieldset>
        </section>
    }
}
