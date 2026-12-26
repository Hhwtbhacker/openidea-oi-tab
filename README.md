# OI Tab

Open an existing file in the OpenIDEA window that owns your WSL project. No mouse automation, clipboard access or network listener.

```bash
oi main.cpp
oi ../CMakeLists.txt
oi 'public/my page.html'
```

## External files (development build)

This build requires the matching OpenIDEA patch on the desktop and WSL server. Stock OpenIDEA 0.1.62 and 0.1.63 cannot load the new capability. Enable the optional high-risk `editor.open-external` grant for OI Tab in Settings → Plugins to open existing regular files outside the project. Saving edits changes the original. A symlink opens its canonical target. Other programs running as your user can also submit paths through the mailbox.

此开发版需要配套的 OpenIDEA 桌面端和 WSL 服务端。在插件设置中允许 `editor.open-external` 后，`oi /tmp/test.py` 可打开原文件，保存直接写回原路径。文件权限和编辑器支持的格式仍然有效。多窗口时可使用 `oi --project "$HOME" /tmp/test.py` 明确指定窗口。

## Setup on x86-64 WSL

1. Install the matching OI Tab development package using Settings → Plugins → Install Plugin from Package File. Approve the listed permissions for a trusted WSL project. The signed component includes the Rust CLI. No separate download, compiler or shell script is required.
2. Open a file in that project or expand a folder in the Project view. In its WSL terminal, type `oi main.cpp`. To override automatic project selection, use `oi --project /absolute/project/root FILE`.

**中文** 在可信的 x86-64 WSL 项目中安装 OI Tab 并确认权限。打开一个文件或展开项目目录后，在 WSL 终端执行 `oi 文件名`。多个项目重叠时自动选择包含文件的最深层活动项目，也可用 `oi --project 目录 文件名` 指定。插件已内置命令，无需另装 Rust 或下载二进制文件。

### If the command is missing

- Check `type -a oi`. An existing `~/.local/bin/oi` is preserved, even if it points to a different plugin. Try `~/.local/bin/.hhwtbhacker.oi-tab/oi main.cpp` directly. Back up a conflicting command before running **OI: Connect Terminal** in Find Action to retry setup.
- If `~/.local/bin` is missing from PATH, restart your login shell or run `export PATH="$HOME/.local/bin:$PATH"` in the terminal. OI Tab never edits shell startup files.
- Run **OI: Connect Terminal** to repair a missing link or reconnect after a timeout. Setup assumes the patched host, the default WSL data directory, GNU coreutils and an x86-64 Linux environment compatible with the bundled binary. Other architectures can build the CLI from `cli/` with Rust 1.89+.
- 如果终端找不到命令，请先试 `~/.local/bin/oi 文件名`。如果旧命令占用了名称，请先备份旧命令，再运行 **OI: Connect Terminal**。插件不会覆盖已有的同名命令。

## Scope and permissions

- **process:install** and **process:ln** are high-risk grants. They allow running these programs with your user privileges. During activation or explicit repair, [setup.rs](src/setup.rs) stages the embedded executable in private plugin storage. GNU `install` copies it to `~/.local/bin/.hhwtbhacker.oi-tab/oi` with executable permissions and creates missing parent directories. GNU `ln -sT` creates `~/.local/bin/oi` without replacing an existing entry. Neither call invokes a shell or uses project filenames as arguments. Later releases update the plugin-owned binary.
- **process:install** 和 **process:ln** 是高风险权限，仅用于安装内置的 Rust 命令、创建符号链接。不会修改 shell 配置或执行项目脚本。
- **events** binds a 350 ms timer to a window when a file opens, editor focus changes or the project tree expands. The timer checks for a request even while the window is idle. Closing the window stops it.
- **project.read** obtains the project root and authorizes OpenIDEA's editor.open call. No project files are modified.
- The Rust client uses the default WSL server data directory under `~/.openidea/data/remote-plugins/.data/hhwtbhacker.oi-tab/files`. Project markers and lock files remain there. Requests with absolute paths and matching replies are temporary. Other programs running as the same user can also send requests.
- An explicit project takes priority, followed by an attached ancestor. For shells started by the WSL daemon, the client checks OpenIDEA server attachments in /proc and prioritizes the deepest root containing the working directory, then the file, then the only active window. When no attachment is visible, a single project marker also accepts external files. With multiple markers, specify the target using `--project ROOT` if ambiguous. Reconnect after a timeout. Custom data directories and multiple windows for exactly the same root are unsupported. A successful reply means the IDE accepted the request.
- Uninstall OI Tab in Settings. The IDE does not remove external commands. In WSL, remove only the link owned by OI Tab and its binary:
  ```bash
  if [ "$(readlink "$HOME/.local/bin/oi")" = ".hhwtbhacker.oi-tab/oi" ]; then
      unlink "$HOME/.local/bin/oi"
  fi
  rm -f "$HOME/.local/bin/.hhwtbhacker.oi-tab/oi"
  ```

## Build and test

On x86-64 Linux, install GNU coreutils, `file`, Rust 1.89+ and the [OpenIDEA plugin CLI](https://github.com/l0ng-ai/openidea/releases/tag/v0.1.62). Run from the repository root.

```bash
rustup target add wasm32-wasip2
./build.sh
```

Licensed under Apache-2.0. The unmodified plugin interface definitions in [wit](wit) come from [OpenIDEA v0.1.62](https://github.com/l0ng-ai/openidea/tree/v0.1.62/wit).
