//! Polish + English texts. Language follows the system language.

pub fn is_polish() -> bool {
    web_sys::window()
        .and_then(|w| w.navigator().language())
        .map(|l| l.to_lowercase().starts_with("pl"))
        .unwrap_or(false)
}

/// Translate a key. Missing Polish text falls back to English.
pub fn t(key: &str) -> &'static str {
    let pl = is_polish();
    macro_rules! tr {
        ($($k:literal => $en:literal, $plt:literal;)*) => {
            match key { $($k => if pl { $plt } else { $en },)* _ => "?" }
        };
    }
    tr! {
        "nav.general" => "General", "Ogólne";
        "nav.dock" => "Dock", "Dock";
        "nav.bar" => "Menu bar", "Górny pasek";
        "nav.launchpad" => "Launchpad & Search", "Launchpad i szukanie";
        "nav.widgets" => "Widgets", "Widgety";
        "nav.music" => "Now Playing", "Teraz gra";
        "nav.windows" => "Windows & Hot corners", "Okna i narożniki";
        "nav.appearance" => "Appearance", "Wygląd";
        "nav.about" => "About", "O aplikacji";
        "soon" => "soon", "wkrótce";
        "general.sub" => "Mistral Shell runs quietly in the background and changes how Windows looks.", "Mistral Shell działa cicho w tle i zmienia wygląd Windowsa.";
        "card.windows" => "Windows", "Windows";
        "hide_taskbar" => "Hide the Windows taskbar", "Ukryj pasek zadań Windows";
        "hide_taskbar.hint" => "Mistral Shell will show its own dock and bar instead.", "Zamiast niego Mistral Shell pokaże własny dock i pasek.";
        "autostart" => "Start with Windows", "Uruchamiaj razem z Windowsem";
        "autostart.hint" => "Mistral Shell starts hidden in the tray.", "Mistral Shell włączy się schowany w zasobniku.";
        "system" => "Your system", "Twój system";
        "material" => "Glass effect", "Efekt szkła";
        "card.safety" => "Safety", "Bezpieczeństwo";
        "panic" => "Emergency shortcut", "Skrót awaryjny";
        "panic.hint" => "Instantly brings back the normal Windows look.", "Natychmiast przywraca normalny wygląd Windowsa.";
        "restore_now" => "Restore Windows now", "Przywróć Windows teraz";
        "appearance.sub" => "One style for the whole shell.", "Jeden styl dla całej powłoki.";
        "card.theme" => "Theme", "Motyw";
        "theme" => "Mode", "Tryb";
        "dark" => "Dark", "Ciemny";
        "light" => "Light", "Jasny";
        "accent" => "Accent colour", "Kolor akcentu";
        "about.sub" => "Free and open source, made for Windows 10 and 11.", "Darmowa i open source, dla Windowsa 10 i 11.";
        "version" => "Version", "Wersja";
        "license" => "License", "Licencja";
        "source" => "Source code", "Kod źródłowy";
        "soon.text" => "This part is being built right now. It will appear here in a future version.", "Ta część jest właśnie budowana. Pojawi się tutaj w jednej z kolejnych wersji.";
        "preview" => "Design preview (browser)", "Podgląd wyglądu (przeglądarka)";
    }
}
