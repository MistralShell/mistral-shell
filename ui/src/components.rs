//! Reusable UI pieces shared by every Mistral Shell window.

use leptos::prelude::*;

/// On/off switch.
#[component]
pub fn Toggle(#[prop(into)] value: Signal<bool>, #[prop(into)] on_change: Callback<bool>) -> impl IntoView {
    view! {
        <button class="ms-toggle" class:on=move || value.get()
            on:click=move |_| on_change.run(!value.get_untracked())>
            <span class="knob"></span>
        </button>
    }
}

/// A settings row: label + hint on the left, control on the right.
#[component]
pub fn Row(label: &'static str, #[prop(optional)] hint: &'static str, children: Children) -> impl IntoView {
    view! {
        <div class="ms-row">
            <div class="ms-row-text">
                <div class="ms-row-label">{label}</div>
                {(!hint.is_empty()).then(|| view! { <div class="ms-row-hint">{hint}</div> })}
            </div>
            {children()}
        </div>
    }
}

/// A glass card with an optional small title.
#[component]
pub fn Card(#[prop(optional)] title: &'static str, children: Children) -> impl IntoView {
    view! {
        <section class="ms-card ms-fade-in">
            {(!title.is_empty()).then(|| view! { <h3 class="ms-card-title">{title}</h3> })}
            {children()}
        </section>
    }
}

/// Dropdown in the Mistral style (instead of the browser's grey <select>).
#[component]
pub fn Select(
    #[prop(into)] value: Signal<String>,
    options: Vec<(&'static str, &'static str)>,
    #[prop(into)] on_change: Callback<String>,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let root = NodeRef::<leptos::html::Div>::new();
    let opts = StoredValue::new(options);
    let label = move || {
        let v = value.get();
        opts.with_value(|o| o.iter().find(|(id, _)| *id == v).map(|(_, l)| *l).unwrap_or(""))
    };
    // Close when clicking anywhere else.
    let _ = window_event_listener(leptos::ev::mousedown, move |e| {
        use wasm_bindgen::JsCast;
        let inside = e.target()
            .and_then(|t| t.dyn_into::<web_sys::Node>().ok())
            .zip(root.get_untracked())
            .is_some_and(|(t, r)| r.contains(Some(&t)));
        if !inside {
            open.set(false);
        }
    });
    view! {
        <div class="ms-dd" class:open=move || open.get() node_ref=root>
            <button class="ms-dd-btn" on:click=move |_| open.update(|o| *o = !*o)>
                <span>{label}</span>
                <svg width="10" height="10" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 6l4 4 4-4"/></svg>
            </button>
            <Show when=move || open.get()>
                <div class="ms-dd-list">
                    {opts.get_value().into_iter().map(|(id, l)| view! {
                        <button class="ms-dd-item" class:on=move || value.get() == id
                            on:click=move |_| { open.set(false); on_change.run(id.to_string()); }>
                            <span class="ms-dd-check">{move || if value.get() == id { "✓" } else { "" }}</span>
                            {l}
                        </button>
                    }).collect_view()}
                </div>
            </Show>
        </div>
    }
}
