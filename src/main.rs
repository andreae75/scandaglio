//! Scandaglio: quali cartelle occupano più spazio su un disco. Fa parte di Rustbox.
//! `scandaglio <cartella>` la misura subito.

mod finestra;
mod scansione;
mod testi;

use gtk::gio;
use gtk::prelude::*;

fn main() -> gtk::glib::ExitCode {
    let app = gtk::Application::builder()
        .application_id(finestra::APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_OPEN)
        .build();
    app.connect_activate(|app| {
        finestra::di(app).finestra.present();
    });
    app.connect_open(|app, file, _| {
        let f = finestra::di(app);
        if let Some(p) = file.first().and_then(|x| x.path()).filter(|p| p.is_dir()) {
            f.misura(&p);
        }
        f.finestra.present();
    });
    app.run()
}
