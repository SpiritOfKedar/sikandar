//! The global Ctrl+Alt+P hotkey.

use std::sync::mpsc::Sender;

use anyhow::{Context as _, Result};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

use crate::AppEvent;

/// Keeps the hotkey registered for as long as it lives.
pub struct Hotkey {
    _manager: GlobalHotKeyManager,
}

impl Hotkey {
    /// Registers Ctrl+Alt+P. Must run on the UI thread. Presses send
    /// [`AppEvent::Toggle`] and call `wake`.
    pub fn register(
        events: Sender<AppEvent>,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Result<Self> {
        let manager = GlobalHotKeyManager::new().context("creating hotkey manager")?;
        let hotkey = HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyP);
        manager
            .register(hotkey)
            .context("Ctrl+Alt+P is already taken by another application")?;
        let id = hotkey.id();
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            if event.id == id && event.state == HotKeyState::Pressed {
                let _ = events.send(AppEvent::Toggle(None));
                wake();
            }
        }));
        Ok(Self { _manager: manager })
    }
}
