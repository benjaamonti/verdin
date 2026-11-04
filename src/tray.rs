//! Tray icon (StatusNotifierItem, as shown by waybar) with an unread badge.

use std::cell::Cell;

use gtk::glib::clone;
use gtk::prelude::*;
use gtk::{cairo, glib};
use ksni::blocking::TrayMethods;
use ksni::menu::StandardItem;

use crate::i18n;

const ICON_PNG: &[u8] = include_bytes!("../data/icons/io.github.benjaamonti.Verdin.png");
const ICON_SIZE: i32 = 64;

/// What the user did in the tray; sent from ksni's thread to the GTK one.
enum Event {
    Toggle,
    Show,
    Quit,
}

struct Tray {
    icon: ksni::Icon,
    unread: u32,
    events: async_channel::Sender<Event>,
}

impl Tray {
    fn send(&self, event: Event) {
        // Only fails once the GTK side is gone, i.e. while quitting.
        let _ = self.events.try_send(event);
    }
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        crate::APP_ID.into()
    }

    fn title(&self) -> String {
        crate::APP_NAME.into()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![self.icon.clone()]
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        let description = match self.unread {
            0 => String::new(),
            n => i18n::unread_chats(n),
        };
        ksni::ToolTip {
            title: crate::APP_NAME.into(),
            description,
            ..Default::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.send(Event::Toggle);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        vec![
            StandardItem {
                label: format!("{} {}", i18n::open(), crate::APP_NAME),
                activate: Box::new(|tray: &mut Self| tray.send(Event::Show)),
                ..Default::default()
            }
            .into(),
            ksni::MenuItem::Separator,
            StandardItem {
                label: i18n::quit().into(),
                icon_name: "application-exit".into(),
                activate: Box::new(|tray: &mut Self| tray.send(Event::Quit)),
                ..Default::default()
            }
            .into(),
        ]
    }
}

pub struct TrayIcon {
    handle: ksni::blocking::Handle<Tray>,
    base: cairo::ImageSurface,
    unread: Cell<u32>,
}

impl TrayIcon {
    pub fn set_unread(&self, unread: u32) {
        if self.unread.replace(unread) == unread {
            return;
        }
        let icon = render_icon(&self.base, unread > 0);
        self.handle.update(move |tray| {
            tray.icon = icon;
            tray.unread = unread;
        });
    }
}

/// Shows the tray icon, or returns `None` when no tray host is running.
pub fn spawn(app: &gtk::Application, window: &gtk::ApplicationWindow) -> Option<TrayIcon> {
    let base = cairo::ImageSurface::create_from_png(&mut &ICON_PNG[..])
        .expect("the bundled icon is a valid PNG");
    let (events, received) = async_channel::unbounded();
    let tray = Tray {
        icon: render_icon(&base, false),
        unread: 0,
        events,
    };
    // A Flatpak sandbox can't own the "org.kde.StatusNotifierItem-PID-ID" bus
    // name the spec asks for; tray hosts still find the item without it.
    let in_flatpak = std::path::Path::new("/.flatpak-info").exists();
    let handle = tray.disable_dbus_name(in_flatpak).spawn().ok()?;

    glib::spawn_future_local(clone!(
        #[weak]
        app,
        #[weak]
        window,
        async move {
            while let Ok(event) = received.recv().await {
                match event {
                    // Only whether the window is open counts, not focus: a
                    // window open on another workspace is never focused, and
                    // one on screen may not report focus by the time the
                    // click on the bar arrives.
                    Event::Toggle if window.is_visible() => window.set_visible(false),
                    Event::Toggle | Event::Show => crate::bring_to_front(window.upcast_ref()),
                    Event::Quit => app.activate_action("quit", None),
                }
            }
        }
    ));

    Some(TrayIcon {
        handle,
        base,
        unread: Cell::new(0),
    })
}

/// Draws the app icon, plus a red dot when there are unread chats.
fn render_icon(base: &cairo::ImageSurface, has_unread: bool) -> ksni::Icon {
    let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, ICON_SIZE, ICON_SIZE)
        .expect("a small image surface can be created");
    draw_icon(&surface, base, has_unread).expect("drawing the tray icon");
    surface.flush();

    // Cairo stores premultiplied native-endian ARGB; SNI wants straight
    // alpha in network byte order.
    let stride = surface.stride() as usize;
    let data = surface.data().expect("nothing else holds the surface");
    let mut argb = Vec::with_capacity((ICON_SIZE * ICON_SIZE * 4) as usize);
    for row in data.chunks(stride) {
        for pixel in row[..ICON_SIZE as usize * 4].as_chunks::<4>().0 {
            let pixel = u32::from_ne_bytes(*pixel);
            let alpha = pixel >> 24;
            let channel = |shift: u32| match alpha {
                0 => 0,
                _ => ((pixel >> shift & 0xff) * 255 / alpha) as u8,
            };
            argb.extend([alpha as u8, channel(16), channel(8), channel(0)]);
        }
    }
    ksni::Icon {
        width: ICON_SIZE,
        height: ICON_SIZE,
        data: argb,
    }
}

fn draw_icon(
    surface: &cairo::ImageSurface,
    base: &cairo::ImageSurface,
    has_unread: bool,
) -> Result<(), cairo::Error> {
    let cr = cairo::Context::new(surface)?;
    let size = f64::from(ICON_SIZE);
    let scale = size / f64::from(base.width());
    cr.scale(scale, scale);
    cr.set_source_surface(base, 0.0, 0.0)?;
    cr.source().set_filter(cairo::Filter::Best);
    cr.paint()?;
    cr.identity_matrix();

    if !has_unread {
        return Ok(());
    }
    // A small dot in the top-right corner, with a transparent ring around it
    // so it stands out from the green logo on any bar color.
    let radius = size * 0.15;
    let (x, y) = (size - radius - 1.0, radius + 1.0);
    cr.arc(x, y, radius + size * 0.05, 0.0, std::f64::consts::TAU);
    cr.set_operator(cairo::Operator::Clear);
    cr.fill()?;
    cr.set_operator(cairo::Operator::Over);
    cr.arc(x, y, radius, 0.0, std::f64::consts::TAU);
    cr.set_source_rgb(0.92, 0.2, 0.2);
    cr.fill()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argb_at(icon: &ksni::Icon, x: i32, y: i32) -> [u8; 4] {
        let i = ((y * icon.width + x) * 4) as usize;
        icon.data[i..i + 4].try_into().unwrap()
    }

    #[test]
    fn dot_only_shows_with_unread_chats() {
        let base = cairo::ImageSurface::create_from_png(&mut &ICON_PNG[..]).unwrap();
        // Center of the dot.
        let (x, y) = (ICON_SIZE * 83 / 100, ICON_SIZE * 16 / 100);

        let [alpha, red, green, _] = argb_at(&render_icon(&base, true), x, y);
        assert!(alpha == 255 && red > 200 && green < 80);

        let [_, red, green, _] = argb_at(&render_icon(&base, false), x, y);
        assert!(red < 200 || green > 80);
    }
}
