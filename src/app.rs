//! GTK3 application lifecycle entrypoint.

use anyhow::Result;
use gtk::prelude::*;
use gtk::Application;

use crate::config::Config;
use crate::ui::window::BrowserWindow;

pub const APP_ID: &str = "io.lightning.browser";

pub fn run(initial_config: Config) -> Result<()> {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(move |gtk_app| {
        BrowserWindow::build_and_present(gtk_app, initial_config.clone());
    });
    app.run();
    Ok(())
}
