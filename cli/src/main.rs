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

#[path = "../../src/split.rs"]
mod split;
const USAGE: &str = "oi [--project ROOT] [--] FILE
oi [--project ROOT] (-b|-r|-bm|-rm) [--] [FILE]
  -b   split down       -bm   split and move down
  -r   split right      -rm   split and move right
Omit FILE to split the active editor.";
const CONNECT:&str="Run OI: Connect Terminal in the WSL project, or specify --project ROOT for overlapping projects.";
const TIMEOUT: Duration = Duration::from_secs(4);

fn attached_project() -> Option<PathBuf> {
    let mut pid = std::process::id();
    while pid > 1 {
        let proc = PathBuf::from(format!("/proc/{pid}"));
        let cmd = fs::read_to_string(proc.join("cmdline")).ok()?;
        let mut args = cmd.split('\0');
        if Path::new(args.next()?).file_name()? == "openidea-server" && args.next()? == "--attach" {
            let root = Path::new(args.next()?);
            if root.is_absolute() {
                return root.canonicalize().ok();
            }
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
    let mut found = None;
    for entry in entries {
        let marker = entry?.path();
        let name = marker.file_name().unwrap().to_string_lossy();
        if !name.starts_with("oi-") || !name.ends_with(".root") {
            continue;
        }
        let root = PathBuf::from(fs::read_to_string(&marker)?);
        if root.is_absolute() && path.starts_with(&root) && project.is_none_or(|p| p == root) {
            if found.is_some() {
                return Err(io::Error::other(CONNECT));
            }
            found = Some(marker.with_extension(""));
        }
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
                        if token == id && status != "pending" {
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

#[derive(Debug, Default, PartialEq)]
struct Options<'a> {
    root: Option<&'a str>,
    flag: Option<&'a str>,
    file: Option<&'a str>,
}

fn options<'a>(mut args: impl Iterator<Item = &'a str>) -> Option<Options<'a>> {
    let mut opts = Options::default();
    while let Some(arg) = args.next() {
        match arg {
            "--project" if opts.root.is_none() => opts.root = Some(args.next()?),
            "--" if opts.file.is_none() => {
                opts.file = Some(args.next()?);
                if args.next().is_some() {
                    return None;
                }
                break;
            }
            f if split::Split::parse(f).is_some() && opts.flag.is_none() => opts.flag = Some(f),
            file if !file.starts_with('-') && opts.file.is_none() => opts.file = Some(file),
            _ => return None,
        }
    }
    (opts.file.is_some() || opts.flag.is_some()).then_some(opts)
}

fn run() -> io::Result<()> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    match args.as_slice() {
        [s] if s == "--help" || s == "-h" => {
            println!("{USAGE}");
            return Ok(());
        }
        [s] if s == "--version" => {
            println!("oi {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        _ => {}
    }
    let opts = options(args.iter().map(String::as_str)).ok_or_else(|| io::Error::other(USAGE))?;
    let root = opts
        .root
        .map(fs::canonicalize)
        .transpose()?
        .or_else(attached_project);
    let (path, payload) = if let Some(file) = opts.file {
        let path = fs::canonicalize(file)?;
        if !path.is_file() {
            return Err(io::Error::other("Expected a regular file"));
        }
        let text = path
            .to_str()
            .filter(|p| !p.contains(['\n', '\r']))
            .ok_or_else(|| io::Error::other("Expected a UTF-8 path without line breaks"))?;
        if root.as_ref().is_some_and(|p| !path.starts_with(p)) {
            return Err(io::Error::other("File outside this project"));
        }
        let payload = match opts.flag {
            Some(flag) => format!("{flag}\n{text}"),
            None => text.to_owned(),
        };
        (path, payload)
    } else {
        (
            match &root {
                Some(p) => p.clone(),
                None => env::current_dir()?,
            },
            format!("{}\n", opts.flag.unwrap()),
        )
    };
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
    send(&mailbox(&dir, root.as_deref(), &path)?, &payload, TIMEOUT)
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
    fn flags() {
        for flag in ["-b", "-r", "-bm", "-rm"] {
            let opts = options([flag, "--project", "/", "--", "-file"].into_iter()).unwrap();
            assert_eq!(
                opts,
                Options {
                    root: Some("/"),
                    flag: Some(flag),
                    file: Some("-file")
                }
            );
            assert_eq!(options([flag].into_iter()).unwrap().file, None);
        }
        for bad in [
            "",
            "-m",
            "-br",
            "-b -r",
            "-rm -rm",
            "a b",
            "--project",
            "--",
        ] {
            assert!(options(bad.split_whitespace()).is_none());
        }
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
    fn pending_is_not_success() {
        let dir = env::temp_dir().join(nonce().unwrap());
        fs::create_dir(&dir).unwrap();
        let base = dir.join("oi-test");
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
                let (token, payload) = data.split_once('\n').unwrap();
                assert_eq!(payload, "-bm\n/a");
                fs::write(&ack, format!("{token}\npending")).unwrap();
                thread::sleep(Duration::from_millis(120));
                assert!(req.exists());
                fs::write(&ack, format!("{token}\nok")).unwrap();
            });
            send(&base, "-bm\n/a", TIMEOUT).unwrap();
        });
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
