use global_hotkey::{
    hotkey::{Code, HotKey, Modifiers},
    GlobalHotKeyEvent, GlobalHotKeyManager,
};

pub struct NoeHotkey {
    _manager: Option<GlobalHotKeyManager>,
    focus: Option<HotKey>,
    peek: Option<HotKey>,
}

pub enum NoeHotkeyAction {
    Focus,
    Peek,
}

impl NoeHotkey {
    pub fn register() -> Self {
        let Ok(manager) = GlobalHotKeyManager::new() else {
            return Self {
                _manager: None,
                focus: None,
                peek: None,
            };
        };
        let focus = HotKey::new(
            Some(Modifiers::CONTROL | Modifiers::SHIFT),
            Code::KeyF,
        );
        if manager.register(focus).is_err() {
            return Self {
                _manager: Some(manager),
                focus: None,
                peek: None,
            };
        }
        let peek = HotKey::new(
            Some(Modifiers::CONTROL | Modifiers::SHIFT),
            Code::KeyX,
        );
        let peek = manager.register(peek).is_ok().then_some(peek);
        Self {
            _manager: Some(manager),
            focus: Some(focus),
            peek,
        }
    }

    pub fn poll(&self) -> Option<NoeHotkeyAction> {
        let receiver = GlobalHotKeyEvent::receiver();
        while let Ok(event) = receiver.try_recv() {
            if self.focus.is_some_and(|key| event.id == key.id()) {
                return Some(NoeHotkeyAction::Focus);
            }
            if self.peek.is_some_and(|key| event.id == key.id()) {
                return Some(NoeHotkeyAction::Peek);
            }
        }
        None
    }
}
