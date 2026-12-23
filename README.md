# OI Tab

Open an existing file in the OpenIDEA window that owns your WSL project. No mouse automation, clipboard access or network listener.

```bash
oi main.cpp
oi ../CMakeLists.txt
oi 'public/my page.html'
```

## Setup

1. Open a WSL project in OpenIDEA (plugin API 1.25, tested against 0.1.62). Install **OI Tab** from the marketplace when listed, or choose **Settings → Plugins → Install Plugin from Package File** and select the signed [.oiplugin release](https://github.com/Hhwtbhacker/openidea-oi-tab/releases/latest).
2. In WSL, install the matching Python 3.9+ command from this repository. Check for an existing command first. The example will not overwrite it.
   ```bash
   git clone --branch v1.0.0 https://github.com/Hhwtbhacker/openidea-oi-tab.git
   mkdir -p ~/.local/bin
   ln -s "$PWD/openidea-oi-tab/oi" ~/.local/bin/oi
   export PATH="$HOME/.local/bin:$PATH"
   ```
3. Run **OI: Connect Terminal** in Find Action, or switch editor tabs. Run `oi FILE` inside the project's WSL terminal. With multiple overlapping projects use `oi --project /absolute/project/root FILE`.

**中文** 在 OpenIDEA 中打开 WSL 项目并安装插件，再按上述命令将配套脚本添加到 WSL 的 PATH。切换一次编辑器标签页，或通过“查找操作”运行 **OI: Connect Terminal**，然后在终端执行 `oi 文件名`。仅支持项目内已存在的文件。

## Scope and permissions

- **events** binds a 350 ms timer to a window after a file opens or the focused editor changes. The timer checks for a request even while the window is idle. Closing the window stops it.
- **project.read** obtains the project root and authorizes OpenIDEA's editor.open call. No project files are modified.
- The script uses the default WSL server data directory under `~/.openidea/data/remote-plugins/.data/hhwtbhacker.oi-tab/files`. Project markers and lock files remain there. Requests with absolute paths and matching replies are temporary. Other programs running as the same user can also send requests.
- The client looks for an OpenIDEA server ancestor, falling back to an unambiguous project marker. Reconnect after a timeout. Custom data directories and multiple windows for exactly the same root are unsupported. A successful reply means the IDE accepted the request.
- To uninstall, remove the symlink you created and uninstall OI Tab from Settings.

## Build and test

Install Rust, Python and the [OpenIDEA plugin CLI](https://github.com/l0ng-ai/openidea/releases/tag/v0.1.62). Run from the repository root.

```bash
rustup target add wasm32-wasip2
./build.sh
# Optional component test with a mock host
python3 -m venv .venv
.venv/bin/pip install wasmtime==51.0.0
.venv/bin/python smoke.py
```

Licensed under Apache-2.0. The unmodified plugin interface definitions in [wit](wit) come from [OpenIDEA v0.1.62](https://github.com/l0ng-ai/openidea/tree/v0.1.62/wit).
