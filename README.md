# OI Tab

Open an existing file in the OpenIDEA window that owns your WSL project. No mouse automation, clipboard access or network listener.

```bash
oi main.cpp
oi ../CMakeLists.txt
oi 'public/my page.html'
```

## Split tabs in 1.2

Update **both** the plugin and WSL command. Use a filename to target a file, or omit it to act on the active editor.

| Command | OpenIDEA action | 中文 |
| --- | --- | --- |
| `oi -b main.cpp` | Split Down | 向下拆分，保留原标签 |
| `oi -r main.cpp` | Split Right | 向右拆分，保留原标签 |
| `oi -bm main.cpp` | Split and Move Down | 向下拆分并移动标签 |
| `oi -rm main.cpp` | Split and Move Right | 向右拆分并移动标签 |

An active file is split directly. Otherwise OI Tab asks OpenIDEA to open or select it and waits for the active path to match. If focus never matches, the request times out. OpenIDEA 0.1.62 enables Split and Move only when another tab remains in the source pane. With one tab, use `-b` or `-r` to keep both panes.

插件和 WSL 命令都需要更新。省略文件名会操作当前标签，例如 `oi -bm`。文件已打开时会选中它，未打开时会先打开。移动时原窗格至少要有两个标签，否则 OpenIDEA 会禁用移动操作。

## Setup

1. Open a WSL project in OpenIDEA (plugin API 1.25, tested against 0.1.62). Install **OI Tab** from the marketplace when listed, or choose **Settings → Plugins → Install Plugin from Package File** and select the signed [.oiplugin release](https://github.com/Hhwtbhacker/openidea-oi-tab/releases/latest).
2. In WSL, install the companion Rust command (Rust 1.89 or newer). Check for an existing command first.
   ```bash
   git clone --branch v1.2.0 https://github.com/Hhwtbhacker/openidea-oi-tab.git
   cargo install --locked --path openidea-oi-tab/cli
   ```
   Alternatively, download the Linux x86-64 binary from the release, verify its SHA-256 and install it as `oi` in a directory on your PATH.
3. Run **OI: Connect Terminal** in Find Action, or switch editor tabs. Run `oi FILE` inside the project's WSL terminal. With multiple overlapping projects use `oi --project /absolute/project/root FILE`.

**中文** 在 OpenIDEA 中打开 WSL 项目并安装插件，再按上述命令将Rust 命令安装到 WSL。切换一次编辑器标签页，或通过“查找操作”运行 **OI: Connect Terminal**，然后在终端执行 `oi 文件名`。仅支持项目内已存在的文件。

## Scope and permissions

- **ide.commands** is a high-risk permission that allows arbitrary IDE actions. OI Tab passes only four hardcoded IDs (`editor.splitDown`, `editor.splitRight`, `editor.splitAndMoveDown`, `editor.splitAndMoveRight`) with no arguments. The terminal cannot supply an action ID.
- **editor.read** checks the active editor path before splitting. The plugin does not request document text.
- **events** binds a 350 ms timer to a window after a file opens or the focused editor changes. The timer checks for a request even while the window is idle. Closing the window stops it.
- **project.read** obtains the project root and authorizes OpenIDEA's editor.open call. No project files are modified.
- The Rust client uses the default WSL server data directory under `~/.openidea/data/remote-plugins/.data/hhwtbhacker.oi-tab/files`. Project markers and lock files remain there. Requests with absolute paths and matching replies are temporary. Other programs running as the same user can also send requests.
- The client looks for an OpenIDEA server ancestor, falling back to an unambiguous project marker. Reconnect after a timeout. Custom data directories and multiple windows for exactly the same root are unsupported. A successful reply means the IDE accepted the request.
- To uninstall, run `cargo uninstall oi` or remove the manually installed binary and uninstall OI Tab from Settings.

## Build and test

Install Rust 1.89+ and the [OpenIDEA plugin CLI](https://github.com/l0ng-ai/openidea/releases/tag/v0.1.62). Run from the repository root.

```bash
rustup target add wasm32-wasip2
./build.sh
```

Licensed under Apache-2.0. The unmodified plugin interface definitions in [wit](wit) come from [OpenIDEA v0.1.62](https://github.com/l0ng-ai/openidea/tree/v0.1.62/wit).
