use std::sync::{mpsc, Arc, Mutex};
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem},
    Icon, TrayIcon, TrayIconBuilder,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, SetForegroundWindow, ShowWindow, SW_MINIMIZE, SW_RESTORE,
};

pub enum WindowsTrayAction {
    Open,
    Exit,
}

pub struct WindowsTray {
    _tray: TrayIcon,
    actions: mpsc::Receiver<WindowsTrayAction>,
    wake_context: Arc<Mutex<Option<egui::Context>>>,
}

impl WindowsTray {
    pub fn new() -> Result<Self, String> {
        let menu = Menu::new();
        let open = MenuItem::new("Open Notepad of Exile Mini", true, None);
        let close = MenuItem::new("Close Notepad of Exile Mini", true, None);
        let exit = MenuItem::new("Exit", true, None);
        menu.append_items(&[&open, &close, &exit])
            .map_err(|error| error.to_string())?;
        let open_id = open.id().clone();
        let close_id = close.id().clone();
        let exit_id = exit.id().clone();
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Notepad of Exile Mini")
            .with_icon(make_icon()?)
            .build()
            .map_err(|error| error.to_string())?;
        let (action_sender, actions) = mpsc::channel();
        let wake_context: Arc<Mutex<Option<egui::Context>>> = Arc::new(Mutex::new(None));
        let thread_context = Arc::clone(&wake_context);
        std::thread::spawn(move || {
            while let Ok(event) = MenuEvent::receiver().recv() {
                let action = if event.id == open_id {
                    set_overlay_visible(true, true);
                    WindowsTrayAction::Open
                } else if event.id == close_id {
                    minimize_overlay();
                    continue;
                } else if event.id == exit_id {
                    set_overlay_visible(true, false);
                    WindowsTrayAction::Exit
                } else {
                    continue;
                };
                if action_sender.send(action).is_err() {
                    break;
                }
                if let Ok(context) = thread_context.lock() {
                    if let Some(context) = context.as_ref() {
                        context.request_repaint();
                    }
                }
            }
        });
        Ok(Self {
            _tray: tray,
            actions,
            wake_context,
        })
    }

    pub fn set_context(&self, context: &egui::Context) {
        if let Ok(mut wake_context) = self.wake_context.lock() {
            *wake_context = Some(context.clone());
        }
    }

    pub fn poll(&self) -> Option<WindowsTrayAction> {
        self.actions.try_recv().ok()
    }
}

fn set_overlay_visible(visible: bool, focus: bool) {
    let title: Vec<u16> = "Notepad of Exile Mini"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let window = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
    if window.is_null() {
        return;
    }
    unsafe {
        ShowWindow(window, if visible { SW_RESTORE } else { SW_MINIMIZE });
        if visible && focus {
            SetForegroundWindow(window);
        }
    }
}

fn minimize_overlay() {
    set_overlay_visible(false, false);
}

fn make_icon() -> Result<Icon, String> {
    let size = 32usize;
    let mut rgba = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let index = (y * size + x) * 4;
            let edge = x < 3 || x > 28 || y < 3 || y > 28;
            let letter = (7..=11).contains(&x) && (6..=26).contains(&y)
                || (6..=10).contains(&y) && (7..=24).contains(&x)
                || (14..=18).contains(&y) && (7..=21).contains(&x)
                || (22..=26).contains(&y) && (7..=24).contains(&x);
            let color = if edge {
                [8, 14, 24, 255]
            } else if letter {
                [120, 185, 255, 255]
            } else {
                [16, 24, 38, 255]
            };
            rgba[index..index + 4].copy_from_slice(&color);
        }
    }
    Icon::from_rgba(rgba, size as u32, size as u32).map_err(|error| error.to_string())
}
