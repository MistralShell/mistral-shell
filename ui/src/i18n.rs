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
        "dock.launchpad" => "Launchpad", "Launchpad";
        "dock.new_window" => "New window", "Nowe okno";
        "dock.pin" => "Keep in Dock", "Przypnij do Docka";
        "dock.unpin" => "Remove from Dock", "Odepnij z Docka";
        "dock.quit" => "Quit", "Zamknij";
        "card.dock" => "Dock", "Dock";
        "dock.enabled" => "Show the dock", "Pokazuj Dock";
        "dock.enabled.hint" => "One glass bar at the bottom with your apps and widgets.", "Jeden szklany pasek na dole z twoimi apkami i widgetami.";
        "dock.reserve" => "Keep windows above the dock", "Okna nad Dockiem";
        "dock.reserve.hint" => "Maximized windows stop above the dock (when the Windows taskbar is hidden).", "Zmaksymalizowane okna kończą się nad Dockiem (gdy pasek Windows jest ukryty).";
        "dock.tips" => "Tips", "Wskazówki";
        "dock.tip1" => "Click: open / switch / minimize. Middle click: new window. Right click: menu.", "Klik: otwórz / przełącz / zminimalizuj. Środkowy przycisk: nowe okno. Prawy: menu.";
        "cal.events" => "Events", "Wydarzenia";
        "cal.today" => "Today", "Dzisiaj";
        "cal.event1" => "event", "wydarzenie";
        "cal.eventN" => "events", "wydarzeń";
        "cal.none" => "Nothing planned.", "Nic nie zaplanowano.";
        "cal.allday" => "All day", "Cały dzień";
        "cal.new" => "New event…", "Nowe wydarzenie…";
        "preview" => "Design preview (browser)", "Podgląd wyglądu (przeglądarka)";
    }
}
