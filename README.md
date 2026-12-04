<div align="center">

<img src="data/icons/io.github.benjaamonti.Verdin.svg" width="128" alt="Verdin logo: a green leaf with a white vein">

# Verdin

**WhatsApp Web in its own native Linux window: small, fast, and at home on your desktop.**

Written in Rust · Powered by the system's WebKitGTK · No bundled Chromium

![Rust](https://img.shields.io/badge/Rust-2024-orange?logo=rust&logoColor=white)
![GTK 4](https://img.shields.io/badge/GTK-4.22+-4a86cf?logo=gtk&logoColor=white)
![WebKitGTK](https://img.shields.io/badge/WebKitGTK-6.0-3c9a5f)
![Linux](https://img.shields.io/badge/platform-Linux-fcc624?logo=linux&logoColor=black)
![Binary size](https://img.shields.io/badge/binary-~3_MB-brightgreen)
[![License: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-blue)](LICENSE)

</div>

---

> *verdín* (Spanish, n.): the thin green film that grows on things left alone.
> Like WhatsApp, quietly running in your tray.

Verdin wraps [WhatsApp Web](https://web.whatsapp.com) in a lean GTK 4 app. It doesn't ship its own browser engine; it uses the WebKitGTK already on your system. The result is a **~3 MB binary** with native notifications, a tray icon, and the little details a browser tab can't give you.

## ✨ Features

|  |  |
|---|---|
| 🔔 **Native notifications** | Messages show up in your notification daemon (dunst, mako, GNOME, KDE…). Click one to jump straight to that chat. They disappear on their own once you read the chat on your phone. |
| 🔴 **Tray icon with unread dot** | A small red dot appears when you have unread chats, and the tooltip shows how many. Left-click to show or hide the window. Works with any StatusNotifierItem host (waybar, KDE, …). |
| 🫥 **Close to tray** | Closing the window keeps Verdin running in the background, so messages keep arriving. Without a tray host, closing quits as usual. |
| 📥 **Downloads that just work** | Photos and documents go to your Downloads folder without overwriting existing files (`foto (1).jpg`). A notification opens the file in your default app, and another tells you when a download fails. |
| 🔗 **Links open in your browser** | Links that leave WhatsApp open in your default browser. Files that WhatsApp wants to show in a new tab, like PDF previews, get saved instead. |
| 🩹 **Recovers by itself** | If the page crashes, Verdin reloads it. If WhatsApp can't load at startup (no network yet), it retries every 10 seconds. |
| 💾 **Remembers your login** | The session and its cookies are stored on disk, so you scan the QR code once. |
| 🛑 **Graceful shutdown** | On quit, logout, or `SIGTERM`, the page closes cleanly first so WhatsApp can save its state. |
| ⌨️ **Keyboard shortcuts** | Zoom, reload, hide, and quit without reaching for the mouse. |
| 📝 **Spell checking** | Uses your locale's languages through your installed hunspell dictionaries. |
| 🌐 **English and Spanish** | Follows your system language, or pick one with `--lang` when installing. |

## 📦 Installation

### Flatpak (any distribution)

Download `verdin.flatpak` from the [latest release](https://github.com/benjaamonti/verdin/releases/latest) and install it:

```sh
flatpak install verdin.flatpak
```

If the GNOME runtime it needs isn't installed yet, Flatpak fetches it from Flathub.

### From source

#### 1. Install the dependencies

You need **GTK 4.22+**, **WebKitGTK 6.0 (2.52+)**, a recent stable **Rust** toolchain (1.88+), and the GStreamer plugins that play voice notes and videos.

On **Arch Linux**:

```sh
sudo pacman -S --needed webkitgtk-6.0 gtk4 rust gst-plugins-good gst-plugins-bad gst-libav
```

Optionally, add a spell-checking dictionary such as `hunspell-en_us` or `hunspell-es_any`.

Other distributions need the equivalent WebKitGTK 6.0 and GTK 4 development packages.

#### 2. Build and install

```sh
git clone https://github.com/benjaamonti/verdin && cd verdin
./install.sh
```

This builds an optimized release binary and installs it for your user under `~/.local`. **Verdin** then shows up in your app launcher. Use `PREFIX=/usr/local ./install.sh` to install somewhere else.

Verdin follows your system language. To use English or Spanish regardless, install with `./install.sh --lang en` or `./install.sh --lang es`.

<details>
<summary><b>Uninstall</b></summary>

```sh
rm ~/.local/bin/verdin \
   ~/.local/share/applications/io.github.benjaamonti.Verdin.desktop \
   ~/.local/share/icons/hicolor/scalable/apps/io.github.benjaamonti.Verdin.svg \
   ~/.local/share/icons/hicolor/512x512/apps/io.github.benjaamonti.Verdin.png \
   ~/.local/share/metainfo/io.github.benjaamonti.Verdin.metainfo.xml
# Also log out and delete the saved session:
rm -r ~/.local/share/verdin ~/.cache/verdin
```

</details>

## ⌨️ Shortcuts

| Keys | Action |
|---|---|
| <kbd>Ctrl</kbd> + <kbd>Q</kbd> | Quit |
| <kbd>Ctrl</kbd> + <kbd>W</kbd> | Hide the window (to the tray) |
| <kbd>Ctrl</kbd> + <kbd>R</kbd> / <kbd>F5</kbd> | Reload WhatsApp |
| <kbd>Ctrl</kbd> + <kbd>+</kbd> / <kbd>Ctrl</kbd> + <kbd>−</kbd> | Zoom in / out |
| <kbd>Ctrl</kbd> + <kbd>0</kbd> | Reset zoom |

**Tray:** left-click shows or hides the window; the menu has *Open Verdin* and *Quit*.

## 🔧 Under the hood

```mermaid
flowchart LR
    WA(["web.whatsapp.com"]) <--> WV

    subgraph Verdin["Verdin (GTK 4 + Rust)"]
        WV["WebKitGTK WebView"]
        WV -- "web notifications" --> N["GNotification"]
        WV -- "page title “(3) WhatsApp”" --> T["Tray icon + red dot"]
        WV -- "links leaving WhatsApp" --> B["Default browser"]
        WV -- "blob: downloads" --> D["~/Downloads"]
    end

    N --> ND["Your notification daemon"]
    T --> TH["waybar / KDE / …"]
```

A few things that took some digging:

- **It presents itself as Safari.** WebKitGTK is the same engine as Safari, so identifying as Safari (on Linux) keeps WhatsApp on code paths that are already tested against WebKit.
- **It turns off one of WebKit's own quirks.** WebKitGTK ships a site-specific quirk that silently makes `web.whatsapp.com` think you're on a Mac. That overrides any custom user agent, and it's why WhatsApp kept offering to *"Download WhatsApp for Mac"*. Verdin disables site quirks.
- **Notifications are pre-granted.** WhatsApp sees `Notification.permission === "granted"` from the first load. Each web notification is forwarded as a native `GNotification`, so clicking it runs WhatsApp's own handler and opens the right chat.
- **The unread count comes from the page title.** WhatsApp sets the title to `(3) WhatsApp`; Verdin parses it to drive the tray dot and the window title.
- **Download names are reserved up front.** Verdin creates the empty file in `~/Downloads` before WebKit starts writing. Two downloads with the same name can't pick the same one, which would make WebKit fail the second and delete the first.
- **Cookies are saved to disk.** WebKitGTK keeps cookies only in memory unless the app gives it a file, so without one every restart began with none. Verdin keeps them in `~/.local/share/verdin/cookies.sqlite`.
- **Voice notes keep their volume.** WebKit turns a page's volume into the system volume of that audio stream. When WhatsApp turned one sound down to 0, PipeWire remembered the 0 for Verdin and started every later voice note silent. Verdin asks PipeWire not to remember its streams' volumes (`PULSE_PROP=state.restore-props=false`).
- **A dead page is reloaded.** WebKit runs the page in a separate process. If that process is killed (out of memory, say) the view would stay blank while the window is hidden in the tray, so Verdin reloads it.
- **Downloads are `blob:` links.** WhatsApp saves files by clicking an `<a download href="blob:…">`. Those are left to WebKit to download, while `http(s)` and `mailto:` links that you click are sent to your browser. Pages WhatsApp loads on its own from its other hosts, like `flows.whatsapp.net`, stay inside the app.

## 🐛 Debugging

| Variable | Effect |
|---|---|
| `VERDIN_DEBUG=1` | Logs navigation decisions, new-window requests, downloads, permission requests and the page's console to the terminal. |
| `VERDIN_USER_AGENT="…"` | Overrides the user agent, in case WhatsApp ever stops accepting the default one. |
| `LANGUAGE=en` / `LANGUAGE=es` | Picks Verdin's language instead of following the system. It also tells WhatsApp Web which language you prefer. |

```sh
VERDIN_DEBUG=1 verdin
```

The session lives in `~/.local/share/verdin`, and the cache in `~/.cache/verdin`.

<details>
<summary><b>Common issues</b></summary>

- **No tray icon:** your panel needs a StatusNotifierItem host (waybar's `tray` module, KDE Plasma, or an AppIndicator extension on GNOME). Without one, closing the window quits Verdin.
- **Spell checking does nothing:** install a hunspell dictionary for your language.
- **Downloads land in `~/Downloads` instead of your localized folder:** Verdin uses your XDG Download directory (`xdg-user-dir DOWNLOAD`) and falls back to `~/Downloads` when it isn't configured.
- **"Calls are not supported in this browser":** voice and video calls need WebRTC, and WebKitGTK builds that ship without it (Arch's `webkitgtk-6.0`, for example) don't expose `RTCPeerConnection` at all. Make calls from your phone instead.

</details>

## 🛠️ Development

```sh
cargo run      # debug build, with the web inspector enabled (right-click → Inspect Element)
cargo test
cargo clippy --all-targets
```

```
src/
├── main.rs            app, window, shortcuts, graceful quit
├── web.rs             the WebView: session, user agent, permissions, links, downloads
├── notifications.rs   message and download notifications
├── tray.rs            tray icon with the unread dot
└── i18n.rs            Verdin's own strings in English and Spanish
data/
├── io.github.benjaamonti.Verdin.desktop
├── io.github.benjaamonti.Verdin.metainfo.xml   app store metadata (AppStream)
└── icons/             the logo (SVG source + 512 px PNG used by the tray)
packaging/
├── aur/               PKGBUILD for the Arch User Repository
└── flatpak/           Flatpak manifest and the offline list of Cargo crates
install.sh
```

After editing the logo, re-render the PNG:

```sh
rsvg-convert -w 512 -h 512 data/icons/io.github.benjaamonti.Verdin.svg -o data/icons/io.github.benjaamonti.Verdin.png
```

After changing dependencies, regenerate the list of crates the Flatpak build downloads. Use [`flatpak-cargo-generator.py`](https://github.com/flatpak/flatpak-builder-tools/tree/master/cargo) from flatpak-builder-tools (on Arch it needs `python-aiohttp`, `python-tomlkit` and `python-yaml`):

```sh
python3 flatpak-cargo-generator.py Cargo.lock -o packaging/flatpak/cargo-sources.json
```

To add a language, extend the strings in `src/i18n.rs`.

## 🤝 Contributing

Ideas, bug reports and pull requests are welcome!

- **Found a bug or have an idea?** [Open an issue](https://github.com/benjaamonti/verdin/issues). For bugs, it helps to attach the output of `VERDIN_DEBUG=1 verdin`.
- **Want to change something?** Fork the repo, make your change, check that `cargo test` and `cargo clippy --all-targets` pass, and open a pull request.

By contributing, you agree that your contributions are licensed under the same license as the project.

## 📄 License

Copyright © 2026 benjaamonti

Verdin is free software: you can redistribute it and/or modify it under the terms of the [GNU General Public License](LICENSE), either version 3 of the License, or (at your option) any later version.

---

<div align="center">
<sub>Verdin is an unofficial client and is not affiliated with, endorsed by, or connected to WhatsApp or Meta.<br>It simply loads WhatsApp Web in its own window.</sub>
</div>
