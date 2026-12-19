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
        "dock.remove_widget" => "Remove from Dock", "Usuń z Docka";
        "dock.add_widgets" => "Add widgets…", "Dodaj widgety…";
        "w.media" => "Now Playing", "Teraz gra";
        "w.media.d" => "Spotify, YouTube and any player: cover, title, controls.", "Spotify, YouTube i każdy odtwarzacz: okładka, tytuł, przyciski.";
        "w.media.hint" => "Play something in Spotify or YouTube", "Puść coś w Spotify albo na YouTube";
        "w.nothing" => "Nothing playing", "Nic nie gra";
        "w.browser" => "Browser / YouTube", "Przeglądarka / YouTube";
        "w.cpu" => "CPU usage", "Zużycie CPU";
        "w.cpu.d" => "How busy your processor is, live.", "Jak bardzo pracuje procesor, na żywo.";
        "w.ram" => "RAM usage", "Zużycie RAM";
        "w.ram.d" => "Memory in use, in % and GB.", "Zajęta pamięć, w % i GB.";
        "w.net" => "Internet speed", "Prędkość internetu";
        "w.net.d" => "Download and upload right now.", "Pobieranie i wysyłanie teraz.";
        "w.battery" => "Battery", "Bateria";
        "w.battery.d" => "Battery level (laptops).", "Poziom baterii (laptopy).";
        "w.charging" => "Charging", "Ładuje";
        "w.disk" => "Disk C:", "Dysk C:";
        "w.disk.d" => "Free space on drive C:.", "Wolne miejsce na dysku C:.";
        "w.free" => "free", "wolne";
        "w.clock" => "Clock", "Zegar";
        "w.clock.d" => "Time and date. Click: calendar.", "Godzina i data. Klik: kalendarz.";
        "nav.themes" => "Themes", "Motywy";
        "themes.sub" => "Pick a mood or make your own. Everything changes together.", "Wybierz klimat albo zrób własny. Wszystko zmienia się razem.";
        "themes.builtin" => "Themes", "Motywy";
        "themes.mine" => "My themes", "Moje motywy";
        "themes.new" => "New theme", "Nowy motyw";
        "themes.edit" => "Edit", "Edytuj";
        "themes.delete" => "Delete", "Usuń";
        "themes.editor" => "Theme editor", "Edytor motywu";
        "themes.name" => "Name", "Nazwa";
        "themes.base" => "Glass colour", "Kolor szkła";
        "themes.accent" => "Accent", "Akcent";
        "themes.glows" => "Glows (left, top, right, bottom)", "Poświaty (lewo, góra, prawo, dół)";
        "themes.strength" => "Glow strength", "Siła poświaty";
        "themes.light" => "Light theme", "Jasny motyw";
        "themes.save" => "Save theme", "Zapisz motyw";
        "themes.cancel" => "Cancel", "Anuluj";
        "themes.copy" => "Make a copy", "Zrób kopię";
        "widgets.sub" => "Add widgets to the Dock. Drag anything in the Dock to move it.", "Dodawaj widgety do Docka. W Docku przeciągnij myszką dowolny element, żeby go przesunąć.";
        "widgets.in_dock" => "In the Dock", "W Docku";
        "widgets.add" => "Add widgets", "Dodaj widgety";
        "widgets.add_btn" => "Add", "Dodaj";
        "widgets.reset" => "Reset Dock layout", "Przywróć domyślny układ Docka";
        "widgets.sep" => "Separator", "Separator";
        "w.control" => "Control Center", "Centrum sterowania";
        "w.control.d" => "Wi-Fi, Bluetooth, sound, brightness, music.", "Wi-Fi, Bluetooth, dźwięk, jasność, muzyka.";
        "cc.on" => "On", "Włączone";
        "cc.off" => "Off", "Wyłączone";
        "cc.none" => "Not available", "Niedostępne";
        "cc.dark" => "Dark mode", "Tryb ciemny";
        "cc.focus" => "Focus", "Skupienie";
        "cc.focus.d" => "Do not disturb", "Nie przeszkadzać";
        "cc.display" => "Display", "Ekran";
        "cc.sound" => "Sound", "Dźwięk";
        "cc.night" => "Night light", "Światło nocne";
        "cc.shot" => "Screenshot", "Zrzut ekranu";
        "cc.winsettings" => "Windows settings", "Ustawienia Windows";
        "cc.mistral" => "Mistral Shell settings", "Ustawienia Mistral Shell";
        "lp.search" => "Search", "Szukaj";
        "lp.winstart" => "Windows Start menu", "Menu Start Windows";
        "sp.placeholder" => "Search apps, calculate, convert…", "Szukaj apek, licz, przeliczaj…";
        "sp.calc" => "Result", "Wynik";
        "sp.copy" => "Enter copies", "Enter kopiuje";
        "sp.app" => "App", "Aplikacja";
        "sp.web" => "Search the web", "Szukaj w internecie";
        "themes.details" => "Details", "Szczegóły";
        "themes.animate" => "Moving glows", "Ruchome poświaty";
        "themes.animate.hint" => "Colours drift slowly and smoothly.", "Kolory powoli i płynnie się przesuwają.";
        "themes.speed" => "Animation speed", "Prędkość animacji";
        "themes.c.dock" => "Dock colour", "Kolor Docka";
        "themes.c.panel" => "Panels & windows", "Panele i okna";
        "themes.c.chip" => "Widgets in the Dock", "Widgety w Docku";
        "themes.c.text" => "Text", "Tekst";
        "themes.c.edge" => "Dock outline", "Obramowanie Docka";
        "themes.c.dot" => "Running-app dot", "Kropka pod apką";
        "themes.auto" => "auto", "auto";
        "themes.reset" => "Reset", "Przywróć";
        "preview" => "Design preview (browser)", "Podgląd wyglądu (przeglądarka)";
    }
}
