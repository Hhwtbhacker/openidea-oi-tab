//! Linux/WSL client for the OI Tab plugin.
use std::{
    env,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

const USAGE: &str = "oi [--project ROOT] FILE";
const CONNECT: &str =
    "Run OI: Connect Terminal in the target WSL window or specify --project ROOT.";
const TIMEOUT: Duration = Duration::from_secs(4);

fn attachment(proc: &Path) -> Option<PathBuf> {
    // Only inspect command lines of OpenIDEA servers, never arbitrary shell arguments.
    if fs::read_to_string(proc.join("comm")).ok()?.trim_end() != "openidea-server" {
        return None;
    }
    let cmd = fs::read_to_string(proc.join("cmdline")).ok()?;
    let mut args = cmd.split('\0');
    if Path::new(args.next()?).file_name()? != "openidea-server" || args.next()? != "--attach" {
        return None;
    }
    let root = Path::new(args.next()?);
    if !root.is_absolute() {
        return None;
    }
    root.canonicalize().ok()
}

// Integrated shells can be children of --daemon, a sibling of the window's --attach.
fn live_project(procfs: &Path, cwd: &Path, file: &Path) -> io::Result<Option<PathBuf>> {
    let Ok(entries) = fs::read_dir(procfs) else {
        return Ok(None);
    };
    let roots: std::collections::BTreeSet<_> = entries
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().parse::<u32>().is_ok())
        .filter_map(|e| attachment(&e.path()))
        .collect();
    let deepest = |path: &Path| {
        roots
            .iter()
            .filter(|root| path.starts_with(root))
            .max_by_key(|root| root.components().count())
            .cloned()
    };
    // A shared daemon does not expose the parent window. Prefer the shell's
    // directory, even if the requested file happens to belong to another project.
    if let Some(root) = deepest(cwd).or_else(|| deepest(file)) {
        return Ok(Some(root));
    }
    if roots.len() > 1 {
        return Err(io::Error::other(
            "Multiple WSL windows. Use oi --project ROOT FILE",
        ));
    }
    Ok(roots.into_iter().next())
}

fn attached_project() -> Option<PathBuf> {
    let mut pid = std::process::id();
    while pid > 1 {
        let proc = PathBuf::from(format!("/proc/{pid}"));
        if let Some(root) = attachment(&proc) {
            return Some(root);
        }
        let stat = fs::read_to_string(proc.join("stat")).ok()?;
        pid = stat
            .rsplit_once(") ")?
            .1
            .split_whitespace()
            .nth(1)?
            .parse()
            .ok()?;
    }
    None
}

fn mailbox(dir: &Path, project: Option<&Path>, path: &Path) -> io::Result<PathBuf> {
    let entries = fs::read_dir(dir).map_err(|e| {
        if e.kind() == io::ErrorKind::NotFound {
            io::Error::other(CONNECT)
        } else {
            e
        }
    })?;
    // If /proc is unavailable, only a unique marker can safely receive
    // an external file. Never pick an arbitrary window by directory order.
    let mut single = None;
    let mut count = 0;
    let mut found = None;
    for entry in entries {
        let marker = entry?.path();
        let name = marker.file_name().unwrap().to_string_lossy();
        if !name.starts_with("oi-") || !name.ends_with(".root") {
            continue;
        }
        let root = match fs::read_to_string(&marker) {
            Ok(value) => PathBuf::from(value),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::InvalidData
                ) =>
            {
                continue
            }
            Err(e) => return Err(e),
        };
        if !root.is_absolute() {
            continue;
        }
        count += 1;
        single = Some(marker.with_extension(""));
        if project.map_or_else(|| path.starts_with(&root), |p| p == root) {
            if found.is_some() {
                return Err(io::Error::other(CONNECT));
            }
            found = Some(marker.with_extension(""));
        }
    }
    if project.is_none() && count == 1 {
        return single.ok_or_else(|| io::Error::other(CONNECT));
    }
    found.ok_or_else(|| io::Error::other(CONNECT))
}

fn nonce() -> io::Result<String> {
    let mut bytes = [0; 16];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(format!("{:032x}", u128::from_le_bytes(bytes)))
}

fn send(base: &Path, path: &str, timeout: Duration) -> io::Result<()> {
    let lock = OpenOptions::new()
        .append(true)
        .create(true)
        .mode(0o600)
        .open(base.with_extension("lock"))?;
    lock.lock()?;
    let id = nonce()?;
    let tmp = base.with_extension(format!("{id}.tmp"));
    let req = base.with_extension("request");
    let ack = base.with_extension("ack");
    let result = (|| {
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&tmp)?;
        write!(file, "{id}\n{path}")?;
        drop(file);
        fs::rename(&tmp, &req)?;
        let start = Instant::now();
        while start.elapsed() < timeout {
            match fs::read_to_string(&ack) {
                Ok(reply) => {
                    if let Some((token, status)) = reply.split_once('\n') {
                        if token == id {
                            return if status == "ok" {
                                Ok(())
                            } else {
                                Err(io::Error::other(status.to_owned()))
                            };
                        }
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
            thread::sleep(Duration::from_millis(40));
        }
        Err(io::Error::new(io::ErrorKind::TimedOut, CONNECT))
    })();
    for f in [tmp, req, ack] {
        let _ = fs::remove_file(f);
    }
    result
}

fn run() -> io::Result<()> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    let (root, file) = match args.as_slice() {
        [s] if s == "--help" || s == "-h" => {
            println!("{USAGE}");
            return Ok(());
        }
        [s] if s == "--version" => {
            println!("oi {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        [file] if !file.starts_with('-') => (attached_project(), file),
        [dash, file] if dash == "--" => (attached_project(), file),
        [flag, root, file] if flag == "--project" => (Some(fs::canonicalize(root)?), file),
        _ => return Err(io::Error::other(USAGE)),
    };
    let path = fs::canonicalize(file)?;
    if !path.is_file() {
        return Err(io::Error::other("Expected a regular file"));
    }
    let text = path
        .to_str()
        .filter(|p| !p.contains(['\n', '\r']))
        .ok_or_else(|| io::Error::other("Expected a UTF-8 path without line breaks"))?;

    let manifest = include_str!("../../plugin.toml");
    let id = manifest
        .lines()
        .find_map(|line| line.strip_prefix("id = "))
        .unwrap()
        .trim_matches('"');
    let dir = PathBuf::from(env::var_os("HOME").ok_or_else(|| io::Error::other("HOME not set"))?)
        .join(".openidea/data/remote-plugins/.data")
        .join(id)
        .join("files");
    let root = match root {
        Some(root) => Some(root),
        None => live_project(Path::new("/proc"), &env::current_dir()?, &path)?,
    };
    send(&mailbox(&dir, root.as_deref(), &path)?, text, TIMEOUT)
}
fn main() {
    if let Err(err) = run() {
        eprintln!("oi: {err}");
        std::process::exit(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn daemon_shell_ignores_stale_roots_and_prefers_deepest_live_project() {
        let dir = env::temp_dir().join(nonce().unwrap());
        let nested = dir.join("my scripts");
        fs::create_dir_all(&nested).unwrap();
        let file = nested.join("lru.py");
        let server = |pid: &str, mode: &str, root: &Path| {
            let proc = dir.join(pid);
            fs::create_dir(&proc).unwrap();
            fs::write(proc.join("comm"), "openidea-server\n").unwrap();
            fs::write(
                proc.join("cmdline"),
                format!("/bin/openidea-server\x00{mode}\x00{}\x00", root.display()),
            )
            .unwrap();
        };
        server("1", "--daemon", &nested);
        server("2", "--attach", &dir);
        for (name, root) in [
            ("old", Path::new("/")),
            ("home", dir.as_path()),
            ("nested", nested.as_path()),
        ] {
            fs::write(dir.join(format!("oi-{name}.root")), root.to_str().unwrap()).unwrap();
        }
        let select = || {
            mailbox(
                &dir,
                live_project(&dir, &nested, &file).unwrap().as_deref(),
                &file,
            )
            .unwrap()
        };
        assert_eq!(select(), dir.join("oi-home"));
        let outside = Path::new("/tmp/outside file.py");
        assert_eq!(
            live_project(&dir, Path::new("/"), outside).unwrap(),
            Some(dir.clone())
        );
        server("3", "--attach", &nested);
        assert!(live_project(&dir, Path::new("/"), outside).is_err());
        assert_eq!(live_project(&dir, &dir, &file).unwrap(), Some(dir.clone()));
        let selected = live_project(&dir, &nested, outside).unwrap();
        assert_eq!(
            mailbox(&dir, selected.as_deref(), outside).unwrap(),
            dir.join("oi-nested")
        );
        assert_eq!(
            mailbox(&dir, Some(&dir), outside).unwrap(),
            dir.join("oi-home")
        );
        assert_eq!(select(), dir.join("oi-nested"));
        assert_eq!(
            live_project(&dir, Path::new("/"), &dir.join("my scripts2/a")).unwrap(),
            Some(dir.clone())
        );
        assert_eq!(
            mailbox(&dir, Some(&dir), &file).unwrap(),
            dir.join("oi-home")
        );
        fs::remove_dir_all(dir.join("3")).unwrap();
        assert_eq!(select(), dir.join("oi-home"));
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn external_file_without_proc_needs_a_unique_window() {
        let dir = env::temp_dir().join(nonce().unwrap());
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("oi-bad.root"), [255]).unwrap();
        fs::write(dir.join("oi-one.root"), "/work/app").unwrap();
        let file = Path::new("/tmp/file.py");
        assert_eq!(mailbox(&dir, None, file).unwrap(), dir.join("oi-one"));
        assert!(mailbox(&dir, Some(Path::new("/other")), file).is_err());
        fs::write(dir.join("oi-two.root"), "/work/service").unwrap();
        assert!(mailbox(&dir, None, file).is_err());
        assert_eq!(
            mailbox(&dir, Some(Path::new("/work/service")), file).unwrap(),
            dir.join("oi-two")
        );
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn overlapping_roots() {
        let dir = env::temp_dir().join(nonce().unwrap());
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("oi-a.root"), "/").unwrap();
        fs::write(dir.join("oi-b.root"), "/home").unwrap();
        let file = Path::new("/home/文件 a.cpp");
        assert!(mailbox(&dir, None, file).is_err());
        assert_eq!(
            mailbox(&dir, Some(Path::new("/home")), file).unwrap(),
            dir.join("oi-b")
        );
        assert!(mailbox(&dir, Some(Path::new("/abc")), file).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn request_and_timeout() {
        let dir = env::temp_dir().join(nonce().unwrap());
        fs::create_dir(&dir).unwrap();
        let base = dir.join("oi-demo");
        let path = "/tmp/文件 a.cpp";
        let req = base.with_extension("request");
        let ack = base.with_extension("ack");
        thread::scope(|scope| {
            scope.spawn(|| {
                let start = Instant::now();
                while !req.exists() {
                    assert!(start.elapsed() < TIMEOUT);
                    thread::sleep(Duration::from_millis(5));
                }
                let data = fs::read_to_string(&req).unwrap();
                let (token, file) = data.split_once('\n').unwrap();
                assert_eq!(file, path);
                assert_eq!(token.len(), 32);
                fs::write(&ack, format!("{token}\nok")).unwrap();
            });
            send(&base, path, TIMEOUT).unwrap();
        });
        fs::write(&ack, "stale\nok").unwrap();
        assert_eq!(
            send(&base, path, Duration::from_millis(50))
                .unwrap_err()
                .kind(),
            io::ErrorKind::TimedOut
        );
        assert!(!req.exists() && !ack.exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
