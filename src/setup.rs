//! Ship the exact CLI built from cli/ in the signed component.
use super::openidea::plugin::{
    fs, process,
    types::{Error, NotificationLevel},
    ui,
};
use std::path::Path;

#[cfg(target_arch = "wasm32")]
const CLI: &[u8] = include_bytes!("../dist/oi-linux-x86_64");
#[cfg(not(target_arch = "wasm32"))]
const CLI: &[u8] = b"test payload";

const SUFFIX: &str = "/.openidea/data/remote-plugins/.data/hhwtbhacker.oi-tab/files";
const VERSION: &str = env!("CARGO_PKG_VERSION");

fn home(dir: &str) -> Option<&str> {
    let home = dir.strip_suffix(SUFFIX)?;
    (Path::new(home).is_absolute() && !home.split('/').any(|part| matches!(part, "." | "..")))
        .then_some(home)
}

fn install_args(dir: &str, home: &str) -> [String; 6] {
    [
        "-D".into(),
        "-T".into(),
        "-m0755".into(),
        "--".into(),
        format!("{dir}/oi.payload"),
        format!("{home}/.local/bin/.hhwtbhacker.oi-tab/oi"),
    ]
}

fn link_args(home: &str) -> [String; 4] {
    [
        "-sT".into(),
        "--".into(),
        ".hhwtbhacker.oi-tab/oi".into(),
        format!("{home}/.local/bin/oi"),
    ]
}

fn deploy(dir: &str, home: &str, repair: bool) -> Result<(), Error> {
    let marker = format!("{dir}/cli-version");
    let previous = fs::read_file(&marker).unwrap_or_default();
    if previous == VERSION && !repair {
        return Ok(());
    }
    fs::write_bytes(&format!("{dir}/oi.payload"), CLI)?;
    let install = process::run("install", &install_args(dir, home), None, None)?;
    if install.status != Some(0) {
        return Err(Error::Failed(install.stderr));
    }
    // Never replace another command, even a dangling symlink.
    let link = process::run("ln", &link_args(home), None, None)?;
    if link.status != Some(0) && previous.is_empty() {
        ui::show_notification(NotificationLevel::Warning,"OI Tab",
            "Could not create ~/.local/bin/oi. Existing commands are preserved. Use ~/.local/bin/.hhwtbhacker.oi-tab/oi FILE or check the link and run OI: Connect Terminal.");
    } else if link.status == Some(0) {
        ui::show_notification(
            NotificationLevel::Info,
            "OI Tab",
            "Try oi FILE in WSL. If ~/.local/bin is not on PATH yet, use ~/.local/bin/oi FILE.",
        );
    }
    fs::write_file(&marker, VERSION)
}

pub fn setup(repair: bool) {
    let Ok(dir) = fs::plugin_dir() else { return };
    let Some(home) = home(&dir) else { return };
    if let Err(e) = deploy(&dir, home, repair) {
        ui::show_notification(NotificationLevel::Warning,"OI Tab",&format!("CLI setup failed ({e:?}). Check project trust and install/ln permissions, then run OI: Connect Terminal."));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_default_remote_data_dir() {
        assert_eq!(home(&format!("/home/A B{SUFFIX}")), Some("/home/A B"));
        for path in ["", "relative", "C:/user", "/home/a/.."] {
            assert!(home(&format!("{path}{SUFFIX}")).is_none())
        }
        assert_eq!(home("/other/plugins/files"), None);
    }
    #[test]
    fn install_and_link_without_clobber() {
        use std::{fs, process::Command};
        let root = std::env::temp_dir().join(format!("oi setup {}", std::process::id()));
        let h = root.to_str().unwrap();
        let dir = format!("{h}{SUFFIX}");
        fs::create_dir_all(&dir).unwrap();
        fs::write(format!("{dir}/oi.payload"), CLI).unwrap();
        let install = || {
            assert!(Command::new("install")
                .args(install_args(&dir, h))
                .status()
                .unwrap()
                .success())
        };
        let link = || {
            Command::new("ln")
                .args(link_args(h))
                .output()
                .unwrap()
                .status
                .success()
        };
        install();
        let oi = root.join(".local/bin/oi");
        assert!(link());
        assert_eq!(fs::read(&oi).unwrap(), CLI);
        assert!(!link());
        fs::write(format!("{dir}/oi.payload"), b"upgrade").unwrap();
        install();
        assert_eq!(fs::read(&oi).unwrap(), b"upgrade");
        fs::remove_file(&oi).unwrap();
        fs::write(&oi, b"existing command").unwrap();
        assert!(!link());
        assert_eq!(fs::read(&oi).unwrap(), b"existing command");
        fs::remove_dir_all(root).unwrap();
    }
}
