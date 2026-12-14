//! System tray icon, tooltip and context menu.

use std::sync::mpsc::Sender;
use std::sync::Arc;

use anyhow::{Context as _, Result};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::platform::{self, PhysicalRect};
use crate::theme::Appearance;
use crate::AppEvent;

/// Resource ID of the application icon in `sikandar.rc`.
const APP_ICON: u16 = 1;

const OPEN: &str = "open";
const SYSTEM: &str = "system";
const AUTOSTART: &str = "autostart";
const QUIT: &str = "quit";
/// Prefix of the appearance items' ids; the rest is [`Appearance::key`].
const APPEARANCE_PREFIX: &str = "appearance-";

/// The tray icon and its menu.
pub struct Tray {
    icon: TrayIcon,
    system_item: CheckMenuItem,
    autostart_item: CheckMenuItem,
    appearance_items: Vec<(Appearance, CheckMenuItem)>,
}

impl Tray {
    /// Creates the tray icon. Must run on the UI thread. Events are forwarded to
    /// `events`, and `wake` is called so the (possibly hidden) UI processes them.
    pub fn new(
        events: Sender<AppEvent>,
        wake: impl Fn() + Send + Sync + Clone + 'static,
        appearance: Appearance,
    ) -> Result<Self> {
        let appearance_items: Vec<(Appearance, CheckMenuItem)> = Appearance::ALL
            .into_iter()
            .map(|a| {
                let id = format!("{APPEARANCE_PREFIX}{}", a.key());
                (
                    a,
                    CheckMenuItem::with_id(id, a.label(), true, a == appearance, None),
                )
            })
            .collect();
        let appearance_menu = Submenu::with_items(
            "Appearance",
            true,
            &appearance_items
                .iter()
                .map(|(_, item)| item as &dyn tray_icon::menu::IsMenuItem)
                .collect::<Vec<_>>(),
        )
        .context("building appearance menu")?;
        let system_item =
            CheckMenuItem::with_id(SYSTEM, "Show system processes", true, false, None);
        let autostart_item = CheckMenuItem::with_id(
            AUTOSTART,
            "Start with Windows",
            true,
            platform::autostart_enabled(),
            None,
        );
        // TODO(v2): a Settings item (hotkey, poll intervals) opening a settings window.
        let menu = Menu::with_items(&[
            &MenuItem::with_id(OPEN, "Open", true, None),
            &PredefinedMenuItem::separator(),
            &system_item,
            &appearance_menu,
            &autostart_item,
            &PredefinedMenuItem::separator(),
            &MenuItem::with_id(QUIT, "Quit", true, None),
        ])
        .context("building tray menu")?;

        let icon = TrayIconBuilder::new()
            .with_tooltip("Sikandar")
            .with_icon(app_icon()?)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .context("creating tray icon")?;

        let tx = events.clone();
        let wake_tray = wake.clone();
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                rect,
                ..
            } = event
            {
                let anchor = PhysicalRect {
                    x: rect.position.x as i32,
                    y: rect.position.y as i32,
                    width: rect.size.width as i32,
                    height: rect.size.height as i32,
                };
                let _ = tx.send(AppEvent::Toggle(Some(anchor)));
                wake_tray();
            }
        }));
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            let id: &str = event.id.as_ref();
            let app_event = match id {
                OPEN => AppEvent::Show,
                SYSTEM => AppEvent::ToggleSystem,
                AUTOSTART => AppEvent::ToggleAutostart,
                QUIT => AppEvent::Quit,
                _ => match id.strip_prefix(APPEARANCE_PREFIX) {
                    Some(key) => AppEvent::SetAppearance(Appearance::from_key(key)),
                    None => return,
                },
            };
            let _ = events.send(app_event);
            wake();
        })));

        Ok(Self {
            icon,
            system_item,
            autostart_item,
            appearance_items,
        })
    }

    /// Updates the tooltip with the number of listening ports.
    pub fn set_count(&self, count: usize) {
        let noun = if count == 1 { "port" } else { "ports" };
        let _ = self
            .icon
            .set_tooltip(Some(format!("Sikandar — {count} {noun}")));
    }

    /// The tray icon rectangle in physical pixels, if the shell reports one.
    pub fn anchor(&self) -> Option<PhysicalRect> {
        self.icon.rect().map(|rect| PhysicalRect {
            x: rect.position.x as i32,
            y: rect.position.y as i32,
            width: rect.size.width as i32,
            height: rect.size.height as i32,
        })
    }

    /// Mirrors the "Show system processes" state in the menu.
    pub fn set_include_system(&self, on: bool) {
        self.system_item.set_checked(on);
    }

    /// Checks the menu item for `appearance` and unchecks the others.
    pub fn set_appearance(&self, appearance: Appearance) {
        for (a, item) in &self.appearance_items {
            item.set_checked(*a == appearance);
        }
    }

    /// Mirrors the autostart state in the menu.
    pub fn set_autostart(&self, on: bool) {
        self.autostart_item.set_checked(on);
    }
}

/// The application icon embedded in the executable, at the tray's size.
fn app_icon() -> Result<Icon> {
    Icon::from_resource(APP_ICON, None).context("loading tray icon")
}
