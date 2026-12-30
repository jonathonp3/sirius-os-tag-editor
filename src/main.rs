mod app;
mod art_window;
mod dialogs;
mod theme_overlay;
mod tools;

use std::path::PathBuf;

use gtk4::gio;
use gtk4::prelude::*;
use libadwaita as adw;

fn main() -> glib::ExitCode {
    if std::env::args().any(|argument| argument == "--version") {
        println!("mira {}", env!("CARGO_PKG_VERSION"));
        return glib::ExitCode::SUCCESS;
    }
    let application = adw::Application::builder()
        .application_id("org.siriusos.Mira")
        .flags(gio::ApplicationFlags::HANDLES_OPEN)
        .build();
    application.connect_activate(|application| {
        theme_overlay::install();
        app::activate_application(application);
    });
    application.connect_open(|application, files, _| {
        let paths: Vec<PathBuf> = files.iter().filter_map(|file| file.path()).collect();
        app::open_paths(application, paths);
    });
    application.run()
}
