wit_bindgen::generate!({world:"plugin"});
use exports::openidea::plugin::{commands, event_handler, lifecycle};
use openidea::plugin::{
    editor,
    events::{self, Event},
    fs,
    invocation::Invocation,
    types::{Context, Error},
    workspace,
};
use std::path::Path;

mod setup;
struct Oi;
export!(Oi);

fn key(root: &str) -> String {
    let hash = root.bytes().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x100000001b3)
    });
    format!("oi-{hash:016x}")
}

fn parse(request: &str) -> Option<(&str, &str)> {
    let (id, path) = request.split_once('\n')?;
    let target = Path::new(path);
    if id.len() != 32
        || !id.bytes().all(|b| b.is_ascii_hexdigit())
        || !target.is_absolute()
        || path.contains(['\0', '\n', '\r'])
        || target
            .components()
            .any(|c| c == std::path::Component::ParentDir)
    {
        return None;
    }
    Some((id, path))
}

fn serve(tick: bool) -> Result<(), Error> {
    let Some(project) = workspace::invoking_project() else {
        return Ok(());
    };
    let root = project.root()?;
    if !root.starts_with('/') {
        return Ok(());
    }
    let id = key(&root);
    let base = format!("{}/{}", fs::plugin_dir()?, id);
    events::schedule(&id, 350)?;
    if !tick {
        return fs::write_file(&format!("{base}.root"), &root);
    }
    let request = format!("{base}.request");
    if fs::stat(&request).is_err() {
        return Ok(());
    }
    let data = fs::read_file(&request)?;
    if let Some((nonce, path)) = parse(&data) {
        let ack = format!("{base}.ack");
        if fs::read_file(&ack).is_ok_and(|r| r.starts_with(nonce)) {
            return Ok(());
        }
        let status = match editor::open(path, None) {
            Ok(()) => "ok".to_string(),
            Err(e) if !Path::new(path).starts_with(&root) => format!("Cannot open external file. Check OpenIDEA support and grant editor.open-external to OI Tab ({e:?})"),
            Err(e) => format!("{e:?}"),
        };
        fs::write_file(&ack, &format!("{nonce}\n{status}"))?;
    }
    Ok(())
}
impl lifecycle::Guest for Oi {
    fn activate(_: Context) -> Result<(), Error> {
        setup::setup(false);
        Ok(())
    }
    fn deactivate() {}
}
impl commands::Guest for Oi {
    fn run(_: String, _: &Invocation, _: Option<String>) -> Result<Option<String>, Error> {
        setup::setup(true);
        serve(false)?;
        Ok(Some(format!("OI: {}", fs::plugin_dir()?)))
    }
}
impl event_handler::Guest for Oi {
    fn handle(batch: Vec<Event>, _: &Invocation) {
        let tick = batch
            .iter()
            .any(|e| matches!(e,Event::Other(x) if x.kind=="timer"));
        let _ = serve(tick);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths() {
        let n = "a".repeat(32);
        assert!(parse(&format!("{n}\n/home/文件 a")).is_some());
        assert!(parse(&format!("{n}\n/ab/x")).is_some());
        assert!(parse(&format!("{n}\n/a/../b")).is_none());
        for path in ["relative.txt", "/tmp/a\nb", "/tmp/a\0b", "/tmp/a\rb"] {
            assert!(parse(&format!("{n}\n{path}")).is_none());
        }
        assert!(parse("bad").is_none());
    }
}
