use super::MicroNoEPack;
use std::{env, path::PathBuf, sync::mpsc};

pub type ImportResult = Result<Option<MicroNoEPack>, String>;

pub fn start_pick_and_convert() -> mpsc::Receiver<ImportResult> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(pick_and_convert());
    });
    receiver
}

fn pick_and_convert() -> ImportResult {
    let Some(source) = pick_file()? else {
        return Ok(None);
    };
    convert(&source).map(Some)
}

fn pick_file() -> Result<Option<String>, String> {
    let initial_dir = default_pob_dir();
    let mut dialog = rfd::FileDialog::new()
        .set_title("Load Path of Building XML")
        .add_filter("PoB XML", &["xml"]);
    if initial_dir.is_dir() {
        dialog = dialog.set_directory(initial_dir);
    }
    Ok(dialog
        .pick_file()
        .map(|path| path.to_string_lossy().into_owned()))
}

fn convert(source: &str) -> Result<MicroNoEPack, String> {
    super::noe_converter::convert(
        &PathBuf::from(source),
        &resource_path(""),
        &app_data_dir().join("builds"),
    )
}

fn resource_path(name: &str) -> PathBuf {
    if let Some(root) = env::var_os("NOE_RESOURCE_DIR") {
        return PathBuf::from(root).join(name);
    }
    let packaged = env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|parent| parent.join("resources").join(name)))
        .unwrap_or_else(|| PathBuf::from("resources").join(name));
    if packaged.exists() {
        packaged
    } else {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data").join(name)
    }
}

fn app_data_dir() -> PathBuf {
    env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(env::temp_dir)
        .join("noe-mini")
}

fn default_pob_dir() -> PathBuf {
    env::var_os("USERPROFILE")
        .map(|home| PathBuf::from(home).join("Documents/Path of Building/Builds"))
        .or_else(|| {
            env::var_os("HOME").map(|home| {
                PathBuf::from(home).join(
                    ".var/app/community.pathofbuilding.PathOfBuilding/data/\
                     RustyPathOfBuilding1/userdata/Path of Building/Builds",
                )
            })
        })
        .unwrap_or_else(|| PathBuf::from("."))
}
