mod greetd;
mod sessions;
mod state;
mod status;
mod ui;
mod users;

use adw::prelude::*;
use gtk::{gdk, gio, glib};

fn main() {
    let start = std::thread::spawn(ui::prepare);
    // Cage is still starting. adamite-greeter-screen sends the name of the display once it's there.
    let mut display = String::new();
    if let Err(e) = std::io::stdin().read_line(&mut display) {
        eprintln!("can't read the display's name: {e}");
    }
    // SAFETY: since glibc 2.41, other threads can read the environment meanwhile.
    unsafe { std::env::set_var("WAYLAND_DISPLAY", display.trim_end()) };
    // Not an application: that would connect to the session bus, which starts the desktop's services.
    if let Err(e) = adw::init() {
        eprintln!("can't open a window: {e}");
        std::process::exit(1);
    }
    disable_inspector();
    adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);
    if let Some(settings) = gtk::Settings::default() {
        // Or coming back to a half-typed password would select it, and the next key replace it.
        settings.set_gtk_entry_select_on_focus(false);
        settings.set_gtk_font_rendering(gtk::FontRendering::Manual);
        settings.set_gtk_xft_hinting(0);
        settings.set_gtk_xft_antialias(1);
    }
    let display = gdk::Display::default().expect("GTK started without a display");
    for (style, priority) in [
        (
            include_str!("adwaita.css"),
            gtk::STYLE_PROVIDER_PRIORITY_THEME,
        ),
        (
            adamite_keyboard::keyboard::STYLE,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        ),
        (
            include_str!("style.css"),
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        ),
    ] {
        let css = gtk::CssProvider::new();
        css.load_from_string(style);
        gtk::style_context_add_provider_for_display(&display, &css, priority);
    }
    ui::open(start.join().expect("can't prepare the window"));
    glib::MainLoop::new(None, false).run();
}

/// GTK's inspector opens with Ctrl+Shift+D and could read the password field.
fn disable_inspector() {
    const SCHEMA: &str = "org.gtk.gtk4.Settings.Debug";
    let known = gio::SettingsSchemaSource::default().and_then(|s| s.lookup(SCHEMA, true));
    if known.is_some()
        && let Err(e) = gio::Settings::new(SCHEMA).set_boolean("enable-inspector-keybinding", false)
    {
        eprintln!("can't turn off the GTK inspector: {e}");
    }
}
