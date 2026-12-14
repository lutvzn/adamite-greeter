mod greetd;
mod keyboard;
mod sessions;
mod state;
mod status;
mod ui;
mod users;

use adw::prelude::*;
use gtk::{gdk, gio, glib};

fn main() -> glib::ExitCode {
    // Not unique: the greeter must open even when the session bus is missing or misbehaves.
    let app = adw::Application::builder()
        .application_id("io.github.lutvzn.AdamiteGreeter")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_startup(|_| {
        disable_inspector();
        adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);
        if let Some(settings) = gtk::Settings::default() {
            // Or coming back to a half-typed password would select it, and the next key replace it.
            settings.set_gtk_entry_select_on_focus(false);
        }
        let css = gtk::CssProvider::new();
        css.load_from_string(include_str!("style.css"));
        gtk::style_context_add_provider_for_display(
            &gdk::Display::default().expect("GTK started without a display"),
            &css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    });
    app.connect_activate(ui::open);
    app.run()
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
