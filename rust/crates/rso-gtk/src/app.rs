//! The application: one window per document.

use adw::prelude::*;
use gtk::{gio, glib};
use rso_engine::session::Session;

use crate::window::WriterWindow;

pub const APP_ID: &str = "org.appthere.rso.Writer";

const CSS: &str = "
.rso-desk { background-color: alpha(@window_fg_color, 0.08); }
";

fn load_css() {
    let p = gtk::CssProvider::new();
    p.load_from_string(CSS);
    if let Some(d) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(&d, &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
}

/// Builds the application object without running it.
pub fn application() -> adw::Application {
    let app = adw::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_OPEN | gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_startup(|_| load_css());
    app.connect_activate(|app| {
        WriterWindow::new(Some(app), Session::new_text_document())
            .window()
            .present();
    });
    app.connect_open(|app, files, _| {
        for f in files {
            let Some(path) = f.path() else { continue };
            match Session::open(&path, None) {
                Ok(s) => WriterWindow::new(Some(app), s).window().present(),
                Err(e) => {
                    eprintln!("rso-writer: couldn't open {}: {e}", path.display());
                }
            }
        }
        if app.windows().is_empty() {
            app.activate();
        }
    });
    app
}

/// Runs the application with the process arguments.
pub fn run() -> std::process::ExitCode {
    let code = application().run();
    if code == glib::ExitCode::SUCCESS {
        std::process::ExitCode::SUCCESS
    } else {
        std::process::ExitCode::FAILURE
    }
}
