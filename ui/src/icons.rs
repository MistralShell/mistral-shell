//! Original line icons (16px), drawn for Mistral Shell.

use leptos::prelude::*;

pub fn icon(name: &str) -> AnyView {
    let path: &'static str = match name {
        "general" => "M8 5.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5ZM8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4",
        "dock" => "M2 11.5h12a.5.5 0 0 1 .5.5v1a.5.5 0 0 1-.5.5H2a.5.5 0 0 1-.5-.5v-1a.5.5 0 0 1 .5-.5ZM4 9h2v2H4zM7 9h2v2H7zM10 9h2v2h-2z",
        "bar" => "M1.5 2.5h13v3h-13zM1.5 8h13M1.5 11h9",
        "launchpad" => "M2.5 2.5h3v3h-3zM6.5 2.5h3v3h-3zM10.5 2.5h3v3h-3zM2.5 6.5h3v3h-3zM6.5 6.5h3v3h-3zM10.5 6.5h3v3h-3zM2.5 10.5h3v3h-3zM6.5 10.5h3v3h-3zM10.5 10.5h3v3h-3z",
        "widgets" => "M2 2h5v5H2zM9 2h5v3H9zM9 7h5v7H9zM2 9h5v5H2z",
        "music" => "M6 12.5a1.75 1.75 0 1 1-3.5 0 1.75 1.75 0 0 1 3.5 0Zm0 0V3.5l7.5-1.5v8.5m0 0a1.75 1.75 0 1 1-3.5 0 1.75 1.75 0 0 1 3.5 0Z",
        "windows" => "M1.5 3h9v7h-9zM5.5 6h9v7h-9z",
        "appearance" | "themes" => "M8 1.5a6.5 6.5 0 1 0 0 13c.8 0 1.2-.6 1.2-1.2 0-.9-.8-1.1-.8-1.9 0-.7.5-1.2 1.2-1.2h1.4a3.5 3.5 0 0 0 3.5-3.5C14.5 4.2 11.6 1.5 8 1.5ZM4.5 8.5h0M6 5h0M10 5h0",
        "about" => "M8 14.5a6.5 6.5 0 1 0 0-13 6.5 6.5 0 0 0 0 13ZM8 7.5V11M8 5h0",
        "close" => "M4 4l8 8M12 4l-8 8",
        "minimize" => "M3.5 8h9",
        _ => "",
    };
    view! {
        <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor"
             stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round">
            <path d=path />
        </svg>
    }
    .into_any()
}

/// The Mistral Shell logo: a soft wind swirl on a glass tile (original artwork).
pub fn logo(size: u32) -> AnyView {
    view! {
        <svg width=size height=size viewBox="0 0 64 64">
            <defs>
                <linearGradient id="ms-logo-bg" x1="0" y1="0" x2="1" y2="1">
                    <stop offset="0" stop-color="#5b9bff" />
                    <stop offset="1" stop-color="#2f5fd0" />
                </linearGradient>
            </defs>
            <rect x="2" y="2" width="60" height="60" rx="15" fill="url(#ms-logo-bg)" />
            <path d="M14 26c8-7 18-7 24-2 4 3.4 2 9-3 8.5-3.6-.4-3.8-5.2-.4-5.5"
                  fill="none" stroke="#fff" stroke-width="4.2" stroke-linecap="round" />
            <path d="M14 37c10-4 22-4 32 1" fill="none" stroke="#fff" stroke-opacity=".85"
                  stroke-width="4.2" stroke-linecap="round" />
            <path d="M20 46.5c7-2 14-2 20 0" fill="none" stroke="#fff" stroke-opacity=".6"
                  stroke-width="4.2" stroke-linecap="round" />
        </svg>
    }
    .into_any()
}
