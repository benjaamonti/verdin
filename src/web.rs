//! The WhatsApp Web view: storage, permissions, links and downloads.

use std::path::{Path, PathBuf};

use gtk::glib;
use gtk::glib::clone;
use gtk::prelude::*;
use webkit6::prelude::*;
use webkit6::{
    CookiePersistentStorage, Download, NavigationAction, NavigationPolicyDecision, NavigationType,
    NetworkError, NetworkSession, NotificationPermissionRequest, PermissionRequest, PolicyDecision,
    PolicyDecisionType, ResponsePolicyDecision, SecurityOrigin, Settings,
    UserMediaPermissionRequest, WebContext, WebView,
};

use crate::notifications;

const URL: &str = "https://web.whatsapp.com/";
const HOST: &str = "web.whatsapp.com";

// WebKitGTK is the same engine as Safari, so presenting as Safari keeps
// WhatsApp on code paths that are already tested against WebKit.
const SAFARI_UA: &str = "Mozilla/5.0 (X11; Linux x86_64) \
    AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";

pub fn build_webview(app: &gtk::Application) -> WebView {
    let context = WebContext::default().expect("WebKit always has a default context");
    grant_notification_permission(&context);
    enable_spell_checking(&context);

    // Persistent storage, so the QR login survives restarts.
    let data_dir = glib::user_data_dir().join("verdin");
    let cache_dir = glib::user_cache_dir().join("verdin");
    let session = NetworkSession::new(data_dir.to_str(), cache_dir.to_str());
    // WebKit keeps cookies only in memory unless told where to save them.
    if let Some(cookies) = session.cookie_manager() {
        let _ = std::fs::create_dir_all(&data_dir);
        cookies.set_persistent_storage(
            &data_dir.join("cookies.sqlite").to_string_lossy(),
            CookiePersistentStorage::Sqlite,
        );
    }
    session.connect_download_started(clone!(
        #[weak]
        app,
        move |_, download| handle_download(&app, download)
    ));

    let user_agent = std::env::var("VERDIN_USER_AGENT").unwrap_or_else(|_| SAFARI_UA.to_owned());
    let settings = Settings::new();
    settings.set_user_agent(Some(&user_agent));
    // WebKit ships a quirk that disguises web.whatsapp.com visits as a Mac,
    // overriding our user agent and making WhatsApp push its Mac app.
    settings.set_enable_site_specific_quirks(false);
    settings.set_enable_developer_extras(cfg!(debug_assertions));
    settings.set_enable_media_stream(true);
    settings.set_enable_webrtc(true);
    settings
        .set_enable_write_console_messages_to_stdout(std::env::var_os("VERDIN_DEBUG").is_some());

    let webview = WebView::builder()
        .network_session(&session)
        .settings(&settings)
        .build();
    // A dead page would otherwise stay blank, with the window hidden in the
    // tray. The pause stops a page that crashes on every load from looping.
    webview.connect_web_process_terminated(|webview, reason| {
        debug!("web process ended: {reason:?}");
        reload_after(webview, 5);
    });
    // No network at startup (e.g. autostart before Wi-Fi): try again. A load
    // cut short on purpose (e.g. Ctrl+R while loading) isn't a failure.
    webview.connect_load_failed(|webview, _, uri, error| {
        debug!("load of {uri} failed: {error}");
        if uri.starts_with(URL) && !error.matches(NetworkError::Cancelled) {
            reload_after(webview, 10);
        }
        false
    });
    webview.connect_permission_request(on_permission_request);
    webview.connect_decide_policy(on_decide_policy);
    webview.connect_create(on_create);
    webview.load_uri(URL);
    webview
}

fn reload_after(webview: &WebView, seconds: u32) {
    glib::timeout_add_seconds_local_once(
        seconds,
        clone!(
            #[weak]
            webview,
            move || webview.reload()
        ),
    );
}

/// Pre-grants notifications to WhatsApp, so `Notification.permission` is
/// already "granted" when the page loads instead of waiting on a prompt.
fn grant_notification_permission(context: &WebContext) {
    context.connect_initialize_notification_permissions(|context| {
        let whatsapp = SecurityOrigin::for_uri(URL);
        context.initialize_notification_permissions(&[&whatsapp], &[]);
    });
}

/// Spell checks in the user's locale languages, using whatever
/// hunspell/enchant dictionaries are installed.
fn enable_spell_checking(context: &WebContext) {
    let languages: Vec<_> = glib::language_names()
        .into_iter()
        .filter(|name| !name.contains(['.', '@']) && name != "C" && name != "POSIX")
        .collect();
    let languages: Vec<&str> = languages.iter().map(|name| name.as_str()).collect();
    context.set_spell_checking_languages(&languages);
    context.set_spell_checking_enabled(true);
}

/// Grants notifications and microphone/camera; everything else is denied.
fn on_permission_request(_: &WebView, request: &PermissionRequest) -> bool {
    let allowed =
        request.is::<NotificationPermissionRequest>() || request.is::<UserMediaPermissionRequest>();
    debug!("permission {}: allowed={allowed}", request.type_().name());
    if allowed {
        request.allow();
    } else {
        request.deny();
    }
    true
}

fn log_policy(decision: &PolicyDecision, kind: PolicyDecisionType) {
    if std::env::var_os("VERDIN_DEBUG").is_none() {
        return;
    }
    if let Some(navigation) = decision.downcast_ref::<NavigationPolicyDecision>() {
        let action = navigation.navigation_action();
        let uri = action.as_ref().and_then(|action| action.request()?.uri());
        let kind_of_link = action.map(|action| action.navigation_type());
        debug!("policy {kind:?} {kind_of_link:?}: {uri:?}");
    } else if let Some(response) = decision.downcast_ref::<ResponsePolicyDecision>() {
        let uri = response.response().and_then(|response| response.uri());
        let mime = response
            .response()
            .and_then(|response| response.mime_type());
        let supported = response.is_mime_type_supported();
        debug!("policy {kind:?}: {uri:?} mime={mime:?} supported={supported}");
    }
}

/// Opens clicked links that lead away from WhatsApp in the default browser.
fn on_decide_policy(_: &WebView, decision: &PolicyDecision, kind: PolicyDecisionType) -> bool {
    log_policy(decision, kind);
    if kind != PolicyDecisionType::NavigationAction {
        return false;
    }
    let Some(action) = decision
        .downcast_ref::<NavigationPolicyDecision>()
        .and_then(|navigation| navigation.navigation_action())
    else {
        return false;
    };
    let Some(uri) = action.request().and_then(|request| request.uri()) else {
        return false;
    };
    if !opens_in_browser(action.navigation_type(), &uri) {
        return false;
    }
    decision.ignore();
    crate::open_with_default_app(&uri);
    true
}

/// Only links the user clicks go to the browser. WhatsApp also loads pages
/// from its other hosts in hidden frames (flows.whatsapp.net, for one), and
/// those must stay in the app.
fn opens_in_browser(kind: NavigationType, uri: &str) -> bool {
    // WhatsApp's blob: downloads also arrive as clicked links; they aren't
    // external, so WebKit gets to download them.
    kind == NavigationType::LinkClicked && is_external(uri)
}

/// Handles requests for a new window (`target=_blank` links and
/// `window.open()`). There are no tabs, so links outside WhatsApp go to the
/// browser and files (e.g. a PDF preview) get saved instead.
fn on_create(webview: &WebView, action: &NavigationAction) -> Option<gtk::Widget> {
    let uri = action.request().and_then(|request| request.uri())?;
    debug!("new window requested: {uri}");
    if is_external(&uri) {
        crate::open_with_default_app(&uri);
    } else if uri.starts_with("blob:") || uri.starts_with("data:") {
        webview.download_uri(&uri);
    }
    None
}

/// Whether `uri` is a web or mail link pointing outside WhatsApp.
fn is_external(uri: &str) -> bool {
    let Ok(uri) = glib::Uri::parse(uri, glib::UriFlags::NONE) else {
        return false;
    };
    match uri.scheme().as_str() {
        "http" | "https" => uri.host().as_deref() != Some(HOST),
        "mailto" => true,
        _ => false,
    }
}

/// Saves downloads straight to ~/Downloads and notifies when they're done.
fn handle_download(app: &gtk::Application, download: &Download) {
    debug!(
        "download started: {:?}",
        download.request().and_then(|request| request.uri())
    );
    download.connect_failed(clone!(
        #[weak]
        app,
        move |download, error| {
            debug!("download failed: {error}");
            // WebKit cleans up what it wrote, but not the empty file reserved
            // by `reserve_path` when it fails early (e.g. an HTTP error).
            // Drop it so "finished" doesn't announce it.
            if let Some(path) = download.destination().map(PathBuf::from) {
                let _ = std::fs::remove_file(&path);
                notifications::download_failed(&app, &path);
            }
        }
    ));
    download.connect_decide_destination(|download, suggested_name| {
        let dir = glib::user_special_dir(glib::UserDirectory::Downloads)
            .unwrap_or_else(|| glib::home_dir().join("Downloads"));
        // WebKit fails the download if the folder is missing.
        let _ = std::fs::create_dir_all(&dir);
        let path = reserve_path(&dir, suggested_name);
        debug!("download saving to {}", path.display());
        // The empty file reserved above is ours; WebKit refuses to write to an
        // existing one unless told otherwise.
        download.set_allow_overwrite(true);
        download.set_destination(&path.to_string_lossy());
        true
    });
    // "finished" also fires after a failure, but then no file is left behind.
    download.connect_finished(clone!(
        #[weak]
        app,
        move |download| {
            let path = download.destination().map(PathBuf::from);
            if let Some(path) = path.filter(|path| path.exists()) {
                notifications::download_finished(&app, &path);
            }
        }
    ));
}

/// Creates an empty `dir/name`, or `dir/name (1).ext`, `(2)`... if that's
/// taken, and returns its path. Creating it right away stops a second download
/// with the same name from picking it too: WebKit would fail that one and
/// delete the first file.
fn reserve_path(dir: &Path, name: &str) -> PathBuf {
    let name = Path::new(name).file_name().unwrap_or("download".as_ref());
    let stem = Path::new(name)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy();
    let extension = Path::new(name)
        .extension()
        .map(|extension| format!(".{}", extension.to_string_lossy()))
        .unwrap_or_default();
    let mut numbered = (1..).map(|n| dir.join(format!("{stem} ({n}){extension}")));
    let mut path = dir.join(name);
    loop {
        let created = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path);
        // Any other error (e.g. no permission) is left for WebKit to report.
        if !matches!(&created, Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists) {
            return path;
        }
        path = numbered.next().expect("endless range");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_links_outside_whatsapp_are_external() {
        assert!(is_external("https://example.com/page"));
        assert!(is_external("mailto:someone@example.com"));
        assert!(!is_external("https://web.whatsapp.com/"));
        assert!(!is_external("blob:https://web.whatsapp.com/929ae191-6f35"));
        assert!(!is_external("data:image/jpeg;base64,AAAA"));
    }

    #[test]
    fn only_clicked_links_go_to_the_browser() {
        assert!(opens_in_browser(
            NavigationType::LinkClicked,
            "https://example.com/"
        ));
        // A hidden frame WhatsApp loads on startup.
        assert!(!opens_in_browser(
            NavigationType::Other,
            "https://flows.whatsapp.net/flows/cache_management/"
        ));
        assert!(!opens_in_browser(
            NavigationType::LinkClicked,
            "blob:https://web.whatsapp.com/929ae191-6f35"
        ));
    }

    #[test]
    fn reserves_download_names_that_are_taken() {
        let dir = std::env::temp_dir().join(format!("verdin-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(reserve_path(&dir, "foto.jpg"), dir.join("foto.jpg"));
        assert!(dir.join("foto.jpg").exists());
        assert_eq!(reserve_path(&dir, "foto.jpg"), dir.join("foto (1).jpg"));
        assert_eq!(reserve_path(&dir, "foto.jpg"), dir.join("foto (2).jpg"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
