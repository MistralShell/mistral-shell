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
