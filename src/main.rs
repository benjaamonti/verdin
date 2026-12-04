/// Logs to stderr when the app runs with VERDIN_DEBUG set.
macro_rules! debug {
    ($($arg:tt)*) => {
        if std::env::var_os("VERDIN_DEBUG").is_some() {
            eprintln!("[verdin] {}", format_args!($($arg)*));
        }
    };
}

mod i18n;
mod notifications;
mod tray;
mod web;

use gtk::glib::clone;
use gtk::prelude::*;
use gtk::{gio, glib};
use webkit6::WebView;
use webkit6::prelude::*;

const APP_ID: &str = "io.github.benjaamonti.Verdin";
const APP_NAME: &str = "Verdin";
const ZOOM_STEP: f64 = 0.1;

fn main() -> glib::ExitCode {
    // WebKit turns a page's volume into the stream's system volume. When
    // WhatsApp sets one sound to 0, PipeWire would save that for Verdin and
    // start every later voice note silent, so it shouldn't remember ours.
    // (WebKit's own audio mixer avoids this but crashes in 2.54.)
    // SAFETY: no other threads exist yet.
    unsafe { std::env::set_var("PULSE_PROP", "state.restore-props=false") };

    let app = gtk::Application::builder().application_id(APP_ID).build();
    app.connect_startup(setup_app);
    app.connect_activate(activate);
    app.run()
}

fn setup_app(app: &gtk::Application) {
    gtk::Window::set_default_icon_name(APP_ID);

    let quit = gio::ActionEntry::builder("quit")
        .activate(|app: &gtk::Application, _, _| quit_gracefully(app))
        .build();
    app.add_action_entries([quit]);

    // Being told to stop (logout, shutdown, Ctrl+C, kill) quits the same way.
    for signal in [1, 2, 15] {
        // SIGHUP, SIGINT, SIGTERM
        glib_unix::unix_signal_add_local_once(
            signal,
            clone!(
                #[weak]
                app,
                move || app.activate_action("quit", None)
            ),
        );
    }

    app.set_accels_for_action("app.quit", &["<Control>q"]);
    app.set_accels_for_action("window.close", &["<Control>w"]);
    app.set_accels_for_action("win.reload", &["<Control>r", "F5"]);
    app.set_accels_for_action(
        "win.zoom-in",
        &["<Control>plus", "<Control>equal", "<Control>KP_Add"],
    );
    app.set_accels_for_action("win.zoom-out", &["<Control>minus", "<Control>KP_Subtract"]);
    app.set_accels_for_action("win.zoom-reset", &["<Control>0", "<Control>KP_0"]);
}

fn activate(app: &gtk::Application) {
    // A second launch brings back the existing window, even if it's hidden in the tray.
    if let Some(window) = app.windows().first() {
        bring_to_front(window);
        return;
    }

    let webview = web::build_webview(app);
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title(APP_NAME)
        .default_width(1100)
        .default_height(750)
        .child(&webview)
        .build();
    add_window_actions(&window);
    notifications::setup(app, &window, &webview);

    // With a tray icon, closing the window only hides it so messages keep
    // arriving; without one, closing quits as usual.
    let tray = tray::spawn(app, &window);
    window.set_hide_on_close(tray.is_some());

    // WhatsApp puts the number of unread chats in the page title: "(3) WhatsApp".
    webview.connect_title_notify(clone!(
        #[weak]
        window,
        move |webview| {
            let unread = unread_count(&webview.title().unwrap_or_default());
            let title = match unread {
                0 => APP_NAME.to_owned(),
                n => format!("({n}) {APP_NAME}"),
            };
            window.set_title(Some(&title));
            if let Some(tray) = &tray {
                tray.set_unread(unread);
            }
        }
    ));

    window.present();
}

/// Shows `window` and gives it focus, even if it's hidden in the tray, behind
/// other windows or on another workspace. Some compositors (Hyprland by
/// default) ignore focus requests from a window that's already on screen but
/// always focus a newly shown one, so a visible but unfocused window is hidden
/// and shown again.
pub fn bring_to_front(window: &gtk::Window) {
    if window.is_visible() && !window.is_active() {
        window.set_visible(false);
    }
    window.present();
}

/// Closes the page before quitting so WhatsApp's unload handlers can save its
/// state; tearing it down mid-write can cost the login.
fn quit_gracefully(app: &gtk::Application) {
    let webview = app
        .windows()
        .first()
        .and_then(|window| window.child())
        .and_downcast::<WebView>();
    let Some(webview) = webview else {
        app.quit();
        return;
    };
    debug!("closing the page before quitting");
    webview.connect_close(clone!(
        #[weak]
        app,
        move |_| {
            debug!("page closed, quitting");
            app.quit();
        }
    ));
    webview.try_close();
    // In case the page never answers.
    glib::timeout_add_seconds_local_once(
        3,
        clone!(
            #[weak]
            app,
            move || app.quit()
        ),
    );
}

fn add_window_actions(window: &gtk::ApplicationWindow) {
    fn webview(window: &gtk::ApplicationWindow) -> WebView {
        window
            .child()
            .and_downcast()
            .expect("the window's child is the web view")
    }
    fn zoom(name: &str, change: fn(f64) -> f64) -> gio::ActionEntry<gtk::ApplicationWindow> {
        gio::ActionEntry::builder(name)
            .activate(move |window: &gtk::ApplicationWindow, _, _| {
                let webview = webview(window);
                let level = (change(webview.zoom_level()) * 10.0).round() / 10.0;
                webview.set_zoom_level(level.clamp(0.5, 3.0));
            })
            .build()
    }

    let reload = gio::ActionEntry::builder("reload")
        .activate(|window: &gtk::ApplicationWindow, _, _| webview(window).reload())
        .build();
    window.add_action_entries([
        reload,
        zoom("zoom-in", |level| level + ZOOM_STEP),
        zoom("zoom-out", |level| level - ZOOM_STEP),
        zoom("zoom-reset", |_| 1.0),
    ]);
}

/// Opens `uri` in the system's default app for it (as set with `xdg-mime`),
/// skipping the "open with" chooser that the desktop portal would show.
pub fn open_with_default_app(uri: &str) {
    let context = gtk::gdk::Display::default().map(|display| display.app_launch_context());
    if let Err(error) = gio::AppInfo::launch_default_for_uri(uri, context.as_ref()) {
        eprintln!("could not open {uri}: {error}");
    }
}

/// Parses the unread count out of a title like "(3) WhatsApp".
fn unread_count(title: &str) -> u32 {
    title
        .strip_prefix('(')
        .and_then(|rest| rest.split_once(')'))
        .and_then(|(count, _)| count.parse().ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::unread_count;

    #[test]
    fn reads_unread_count_from_title() {
        assert_eq!(unread_count("(3) WhatsApp"), 3);
        assert_eq!(unread_count("(120) WhatsApp"), 120);
        assert_eq!(unread_count("WhatsApp"), 0);
        assert_eq!(unread_count("(x) WhatsApp"), 0);
    }
}
