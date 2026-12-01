//! Desktop notifications for new messages and finished downloads.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use gtk::glib::clone;
use gtk::prelude::*;
use gtk::{gio, glib};
use webkit6::prelude::*;
use webkit6::{Notification, WebView};

use crate::i18n;

/// Forwards the page's web notifications to the desktop as GNotifications.
/// Clicking one raises the window and opens the chat it came from.
pub fn setup(app: &gtk::Application, window: &gtk::ApplicationWindow, webview: &WebView) {
    let pending: Rc<RefCell<HashMap<u64, Notification>>> = Rc::default();

    let open_chat = gio::SimpleAction::new("open-notification", Some(glib::VariantTy::UINT64));
    open_chat.connect_activate(clone!(
        #[weak]
        window,
        #[strong]
        pending,
        move |_, id| {
            crate::bring_to_front(window.upcast_ref());
            let notification = id
                .and_then(|id| id.get::<u64>())
                .and_then(|id| pending.borrow_mut().remove(&id));
            if let Some(notification) = notification {
                notification.clicked();
            }
        }
    ));
    app.add_action(&open_chat);

    let open_file = gio::SimpleAction::new("open-file", Some(glib::VariantTy::STRING));
    open_file.connect_activate(|_, path| {
        if let Some(path) = path.and_then(|path| path.get::<String>()) {
            crate::open_with_default_app(&gio::File::for_path(path).uri());
        }
    });
    app.add_action(&open_file);

    webview.connect_show_notification(clone!(
        #[weak]
        app,
        #[upgrade_or]
        false,
        move |_, notification| {
            let id = notification.id();
            let desktop = gio::Notification::new(&notification.title().unwrap_or_default());
            desktop.set_body(notification.body().as_ref().map(|body| body.as_str()));
            desktop.set_icon(&app_icon());
            desktop.set_default_action_and_target_value(
                "app.open-notification",
                Some(&id.to_variant()),
            );
            app.send_notification(Some(&id.to_string()), &desktop);

            // WhatsApp closes a notification once the chat is read elsewhere.
            notification.connect_closed(clone!(
                #[weak]
                app,
                #[strong]
                pending,
                move |notification| {
                    pending.borrow_mut().remove(&notification.id());
                    app.withdraw_notification(&notification.id().to_string());
                }
            ));
            // Notifications dismissed in the daemon never report back, so keep
            // only the latest ones.
            let mut pending = pending.borrow_mut();
            if pending.len() >= 100
                && let Some(&oldest) = pending.keys().min()
            {
                pending.remove(&oldest);
            }
            pending.insert(id, notification.clone());
            true
        }
    ));
}

/// Announces a finished download; clicking the notification opens the file.
pub fn download_finished(app: &gtk::Application, path: &Path) {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let notification = gio::Notification::new(i18n::download_complete());
    notification.set_body(Some(&name));
    notification.set_icon(&app_icon());
    notification.set_default_action_and_target_value(
        "app.open-file",
        Some(&path.to_string_lossy().to_variant()),
    );
    app.send_notification(None, &notification);
}

/// Announces a download that did not finish.
pub fn download_failed(app: &gtk::Application, path: &Path) {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let notification = gio::Notification::new(i18n::download_failed());
    notification.set_body(Some(&name));
    notification.set_icon(&app_icon());
    app.send_notification(None, &notification);
}

fn app_icon() -> gio::ThemedIcon {
    gio::ThemedIcon::new(crate::APP_ID)
}
