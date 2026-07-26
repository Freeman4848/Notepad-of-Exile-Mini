use ksni::blocking::TrayMethods;
use ksni::Icon;
use std::{env, path::PathBuf, process::{Child, Command}};

#[derive(Debug, Default)]
struct MicroNoETray {
    child: Option<Child>,
}

impl ksni::Tray for MicroNoETray {
    fn id(&self) -> String {
        "micro_noe_tray".into()
    }

    fn title(&self) -> String {
        "Notepad of Exile Mini".into()
    }

    fn icon_name(&self) -> String {
        String::new()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        vec![make_e_icon()]
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.open();
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::*;

        vec![
            StandardItem {
                label: "Open Notepad of Exile Mini".into(),
                icon_name: "system-run".into(),
                activate: Box::new(|tray: &mut MicroNoETray| {
                    let _ = tray.open();
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Close Notepad of Exile Mini".into(),
                icon_name: "window-close".into(),
                activate: Box::new(|tray: &mut MicroNoETray| {
                    let _ = tray.close();
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Exit".into(),
                icon_name: "application-exit".into(),
                activate: Box::new(|tray: &mut MicroNoETray| {
                    let _ = tray.close();
                    std::process::exit(0);
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}

fn make_e_icon() -> Icon {
    let width = 32;
    let height = 32;
    let mut data = vec![0u8; width * height * 4];
    for y in 0..height {
        for x in 0..width {
            let idx = (y * width + x) * 4;
            let mut a = 0u8;
            let mut r = 0u8;
            let mut g = 0u8;
            let mut b = 0u8;

            let border = x < 4 || x > 27 || y < 4 || y > 27;
            let spine = x >= 7 && x <= 11 && y >= 6 && y <= 26;
            let top = y >= 6 && y <= 10 && x >= 7 && x <= 24;
            let mid = y >= 14 && y <= 18 && x >= 7 && x <= 21;
            let bot = y >= 22 && y <= 26 && x >= 7 && x <= 24;

            if border {
                a = 220;
                r = 8;
                g = 14;
                b = 24;
            } else if spine || top || mid || bot {
                a = 255;
                r = 120;
                g = 185;
                b = 255;
            } else {
                a = 210;
                r = 16;
                g = 24;
                b = 38;
            }

            data[idx] = a;
            data[idx + 1] = r;
            data[idx + 2] = g;
            data[idx + 3] = b;
        }
    }
    Icon {
        width: width as i32,
        height: height as i32,
        data,
    }
}

impl MicroNoETray {
    fn open(&mut self) -> Result<(), String> {
        if let Some(child) = &mut self.child {
            match child.try_wait() {
                Ok(None) => return Ok(()),
                Ok(Some(_)) => self.child = None,
                Err(error) => return Err(format!("failed to check NoE Mini: {error}")),
            }
        }
        let binary = micro_noe_binary()?;
        if !binary.exists() {
            return Err(format!("NoE Mini binary not found: {}", binary.display()));
        }
        self.child = Some(
            Command::new(binary)
                .env("WINIT_UNIX_BACKEND", "x11")
                .spawn()
                .map_err(|error| format!("failed to open NoE Mini: {error}"))?,
        );
        Ok(())
    }

    fn close(&mut self) -> Result<(), String> {
        let Some(mut child) = self.child.take() else {
            return Ok(());
        };
        child.kill().map_err(|error| format!("failed to close NoE Mini: {error}"))?;
        child.wait().map_err(|error| format!("failed to reap NoE Mini: {error}"))?;
        Ok(())
    }
}

fn micro_noe_binary() -> Result<PathBuf, String> {
    let exe = env::current_exe().map_err(|e| format!("cannot locate tray: {e}"))?;
    Ok(exe
        .parent()
        .ok_or("tray has no parent directory")?
        .join("notepad_on_top"))
}

fn main() {
    let mut tray = MicroNoETray::default();
    tray.open().expect("NoE Mini should start");
    let _handle = tray.spawn().expect("tray should start");
    loop {
        std::thread::park();
    }
}
