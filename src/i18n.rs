//! The few interface strings Verdin shows itself, in English or Spanish.
//!
//! The language follows the system (`LANGUAGE`, `LC_ALL`, `LC_MESSAGES`,
//! `LANG`, in that order); run with `LANGUAGE=es` or `LANGUAGE=en` to pick one.
//! WhatsApp Web translates its own interface.

use std::sync::OnceLock;

use gtk::glib;

pub fn open() -> &'static str {
    pick("Open", "Abrir")
}

pub fn quit() -> &'static str {
    pick("Quit", "Salir")
}

pub fn download_complete() -> &'static str {
    pick("Download complete", "Descarga completa")
}

pub fn download_failed() -> &'static str {
    pick("Download failed", "Falló la descarga")
}

pub fn unread_chats(count: u32) -> String {
    match (is_spanish(), count) {
        (false, 1) => "1 unread chat".into(),
        (false, n) => format!("{n} unread chats"),
        (true, 1) => "1 chat sin leer".into(),
        (true, n) => format!("{n} chats sin leer"),
    }
}

fn pick(english: &'static str, spanish: &'static str) -> &'static str {
    if is_spanish() { spanish } else { english }
}

fn is_spanish() -> bool {
    static SPANISH: OnceLock<bool> = OnceLock::new();
    *SPANISH.get_or_init(|| prefers_spanish(&glib::language_names()))
}

/// Whether the most preferred language (e.g. "es_AR.UTF-8") is Spanish.
fn prefers_spanish<S: AsRef<str>>(languages: &[S]) -> bool {
    languages
        .first()
        .is_some_and(|language| language.as_ref().starts_with("es"))
}

#[cfg(test)]
mod tests {
    use super::prefers_spanish;

    #[test]
    fn uses_the_most_preferred_language() {
        assert!(prefers_spanish(&["es_AR.UTF-8", "es_AR", "es", "C"]));
        assert!(!prefers_spanish(&["en_US.UTF-8", "en_US", "en", "es", "C"]));
        assert!(!prefers_spanish(&["C"]));
    }
}
