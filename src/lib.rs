wit_bindgen::generate!({world:"plugin"});
use exports::openidea::plugin::{commands, event_handler, lifecycle};
use openidea::plugin::{
    command_runner, editor,
    events::{self, Event},
    fs,
    invocation::Invocation,
    types::{Context, Error},
    workspace,
};
use std::path::Path;

mod split;
use split::Split;
struct Oi;
export!(Oi);

fn key(root: &str) -> String {
    let hash = root.bytes().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x100000001b3)
    });
    format!("oi-{hash:016x}")
}

fn parse<'a>(root: &str, request: &'a str) -> Option<(&'a str, Option<Split>, &'a str)> {
    let (id, path) = request.split_once('\n')?;
    let (split, path) = match path.split_once('\n') {
        Some((flag, file)) => (Some(Split::parse(flag)?), file),
        None => (None, path),
    };
    let target = Path::new(path);
    if id.len() != 32
        || !id.bytes().all(|b| b.is_ascii_hexdigit())
        || path.contains(['\n', '\r'])
        || (!(split.is_some() && path.is_empty())
            && (!target.is_absolute()
                || !target.starts_with(root)
                || target
                    .components()
                    .any(|c| c == std::path::Component::ParentDir)))
    {
        return None;
    }
    Some((id, split, path))
}

#[derive(Debug, PartialEq)]
enum Step {
    Focus,
    Wait,
    Run(&'static str),
    NoEditor,
}

fn next_step(split: Split, path: &str, active: Option<&str>, pending: bool) -> Step {
    if path.is_empty() && active.is_none() {
        return Step::NoEditor;
    }
    if !path.is_empty() && active != Some(path) {
        return if pending { Step::Wait } else { Step::Focus };
    }
    Step::Run(match split {
        Split::Down => "editor.splitDown",
        Split::Right => "editor.splitRight",
        Split::MoveDown => "editor.splitAndMoveDown",
        Split::MoveRight => "editor.splitAndMoveRight",
    })
}

fn dispatch(split: Option<Split>, path: &str, pending: bool) -> Result<&'static str, Error> {
    let Some(split) = split else {
        editor::open(path, None)?;
        return Ok("ok");
    };
    let tabs = editor::open_editors()?;
    let active = tabs.iter().find(|t| t.active).map(|t| t.path.as_str());
    match next_step(split, path, active, pending) {
        Step::NoEditor => Ok("No active editor"),
        Step::Focus => {
            // Opening also selects an existing tab. Wait for the window to confirm focus.
            editor::open(path, None)?;
            Ok("pending")
        }
        Step::Wait => Ok("pending"),
        Step::Run(action) => {
            command_runner::execute(action, None)?;
            Ok("ok")
        }
    }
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
    if let Some((nonce, split, path)) = parse(&root, &data) {
        let ack = format!("{base}.ack");
        let reply = fs::read_file(&ack).unwrap_or_default();
        let pending = match reply.split_once('\n') {
            Some((token, status)) if token == nonce => {
                if status != "pending" {
                    return Ok(());
                }
                true
            }
            _ => false,
        };
        let status = match dispatch(split, path, pending) {
            Ok("pending") if pending => return Ok(()),
            Ok(s) => s.to_owned(),
            Err(e) => format!("{e:?}"),
        };
        fs::write_file(&ack, &format!("{nonce}\n{status}"))?;
    }
    Ok(())
}
impl lifecycle::Guest for Oi {
    fn activate(_: Context) -> Result<(), Error> {
        Ok(())
    }
    fn deactivate() {}
}
impl commands::Guest for Oi {
    fn run(_: String, _: &Invocation, _: Option<String>) -> Result<Option<String>, Error> {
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
        assert!(parse("/", &format!("{n}\n/home/文件 a")).is_some());
        assert!(parse("/a", &format!("{n}\n/ab/x")).is_none());
        assert!(parse("/a", &format!("{n}\n/a/../b")).is_none());
        assert!(parse("/", "bad").is_none());
    }
    #[test]
    fn split_requests() {
        let n = "a".repeat(32);
        for (flag, action) in [
            ("-b", "editor.splitDown"),
            ("-r", "editor.splitRight"),
            ("-bm", "editor.splitAndMoveDown"),
            ("-rm", "editor.splitAndMoveRight"),
        ] {
            let req = format!("{n}\n{flag}\n/a");
            let (_, Some(mode), file) = parse("/", &req).unwrap() else {
                panic!()
            };
            assert_eq!(next_step(mode, file, None, false), Step::Focus);
            assert_eq!(next_step(mode, file, Some("/b"), false), Step::Focus);
            assert_eq!(next_step(mode, file, Some("/b"), true), Step::Wait);
            for pending in [false, true] {
                assert_eq!(
                    next_step(mode, file, Some("/a"), pending),
                    Step::Run(action)
                );
            }
            assert_eq!(next_step(mode, "", Some("/b"), false), Step::Run(action));
            assert_eq!(next_step(mode, "", None, false), Step::NoEditor);
            assert!(parse("/", &format!("{n}\n{flag}\n")).is_some());
        }
        for bad in [
            "editor.closeAll\n/a",
            "-b\n../a",
            "-rm\n/a\n/b",
            "-m\n/a",
            "",
        ] {
            assert!(parse("/", &format!("{n}\n{bad}")).is_none());
        }
    }
}
