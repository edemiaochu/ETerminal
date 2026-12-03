# ETerminal

一个用 Rust 写的原生桌面终端：真实 PTY、多标签、回滚浏览、鼠标选区、搜索、10 套主题和可持久化设置。渲染使用 `winit + wgpu + glyphon`，不依赖 Electron、Node 或 WebView。

> 旧的 Electron 实现保留在 git tag `electron-legacy` 中。

## 功能

- **真实 PTY**：`portable-pty`，Windows 走 ConPTY，macOS/Linux 走原生 PTY。
- **多标签**：新建、关闭、切换、Ctrl+1..9 跳转，标签标题跟随 shell 的 OSC 2。
- **回滚**：默认 10,000 行；滚轮、Shift+PageUp/PageDown、状态栏滚动位置和右侧滚动条指示。
- **选区与剪贴板**：拖拽选择、双击选词、复制/粘贴；跨行选择保留软换行语义。
- **搜索**：搜索可见屏幕与全部回滚内容，高亮全部命中并跳转到当前命中。
- **缩放**：9–28 号字，布局和 PTY 行列同步调整。
- **字体**：macOS 下运行时从 Terminal.app 资源加载 Apple 私有 **SF Mono Terminal**（Terminal 专用字形，方块/制表符填满单元格），默认 24pt、行高 1.25，与系统 Terminal Basic 对齐；其他平台回退系统等宽字体。
- **主题**：极光 / 深海 / 森林 / 熔岩 / 紫罗兰 / 纯黑 / 黑灰 / 明亮 / **系统深色** / **系统浅色**。系统深色按 macOS Terminal 的 Basic 配置实测对齐：`#282828` 深灰底、纯白字、灰光标和 Basic 16 色；系统浅色为白底黑字；首次运行按 macOS 深/浅色自动选择。
- **设置页**：主题、字号、默认 Shell，点击即生效并写入配置。
- **Shell profiles**：Windows 自动检测 PowerShell 7、PowerShell 5.1、Git Bash、cmd、WSL；macOS/Linux 检测 `$SHELL`、zsh、bash、sh。
- **路径与分支**：解析 shell 发出的 OSC 7，读取 `.git/HEAD` 显示分支；状态栏显示 profile、路径、网格大小和滚动位置。
- **IME**：组合输入提交、预编辑文本跟随光标、候选框锚定到终端光标。
- **配置持久化**：主题、字号、默认 Shell、窗口尺寸和最大化状态保存到用户配置目录。

## 快捷键

| 操作 | macOS | Windows / Linux |
|---|---|---|
| 新建标签 | ⌘T | Ctrl+Shift+T |
| 关闭标签 | ⌘W | Ctrl+Shift+W |
| 下一个 / 上一个标签 | Ctrl+Tab / Ctrl+Shift+Tab | Ctrl+Tab / Ctrl+Shift+Tab |
| 跳到标签 1–9 | Ctrl+1…9 | Ctrl+1…9 |
| 搜索 | ⌘F | Ctrl+F |
| 设置 | ⌘, | Ctrl+, |
| 放大 / 缩小 / 重置字号 | ⌘= / ⌘- / ⌘0 | Ctrl+= / Ctrl+- / Ctrl+0 |
| 复制 | ⌘C | Ctrl+Shift+C（有选区时 Ctrl+C 也可） |
| 粘贴 | ⌘V | Ctrl+Shift+V |
| 回滚 | Shift+PageUp / Shift+PageDown / 滚轮 | 同左 |
| 退出 | ⌘Q | 关闭窗口 |

搜索框打开时：Enter 下一个、Shift+Enter 上一个、Esc 关闭；输入会实时搜索。

## 构建与运行

需要 Rust 1.89+（edition 2024）。

```bash
# macOS / Linux
cargo run --release

# 单元测试
cargo test

# 性能模式：每秒打印 RSS，N 秒后退出
cargo run --release -- --bench 10

# 先填充 10,000 行回滚再测
cargo run --release -- --fill 10000 --bench 5

# 启动时直接打开设置页（截图/调试用）
cargo run --release -- --settings

# 覆盖主题 / 打印颜色色板（调试配色）
cargo run --release -- --theme systemdark
cargo run --release -- --color-test --theme systemdark --bench 10
```

Windows（需要 MSVC Build Tools）：

```powershell
cargo build --release
.\target\release\eterminal.exe
.\measure.ps1 -Seconds 10
```

macOS 想要正常 Dock 图标/聚焦，可以生成一个最小 `.app`：

```bash
bash scripts/make-macos-app.sh
open build/macos/ETerminal.app
```

`measure.ps1` 会打印 ETerminal 自身的工作集/私有内存，以及子进程总量（ConPTY 的 `conhost.exe` 不计入应用自身）。

## 配置

配置写入系统配置目录下的 `ETerminal/config.json`：

- macOS: `~/Library/Application Support/ETerminal/config.json`
- Windows: `%APPDATA%\ETerminal\config.json`
- Linux: `~/.config/ETerminal/config.json`

```json
{
  "theme": "systemdark",
  "font_size": 24.0,
  "scrollback": 10000,
  "profile": "zsh",
  "window_width": 1400.0,
  "window_height": 900.0,
  "window_maximized": false
}
```

删除该文件即可恢复默认。

## 代码结构

| 文件 | 职责 |
|---|---|
| `src/main.rs` | winit 事件循环、标签管理、快捷键、鼠标、剪贴板、配置保存 |
| `src/pty.rs` | portable-pty 启动、读取线程、resize、退出清理 |
| `src/session.rs` | 单个标签：vt100 解析、OSC 7/标题、回滚、选区、搜索 |
| `src/renderer.rs` | wgpu surface、矩形管线、glyphon 文本、光标/选区/滚动条 |
| `src/ui.rs` | 工具栏、标签栏、状态栏、搜索框、设置页布局与命中测试 |
| `src/shell.rs` | Shell profile 检测、OSC 7 扫描、路径解码、git 分支 |
| `src/theme.rs` | 10 套主题与终端调色板 |
| `src/config.rs` | JSON 配置读写与范围约束 |

渲染只在输入、PTY 输出、鼠标/键盘和窗口事件时发生；空闲时不跑渲染循环。

## 实测（macOS）

Apple M2 Pro / 32 GB / macOS 27.2.1 / Metal 4 / Retina 2×，窗口 1100×700，网格 128×31，默认主题：

| 场景 | RSS |
|---|---|
| 空终端（一个标签，前台可见） | **98.6 MiB**（phys_footprint 69 MB） |
| 空终端 30 秒空闲（窗口被遮挡） | **91.6 MiB**，保持平稳 |
| 填充 10,000 行回滚 | **115.4–121.8 MiB** |
| Release 二进制 | **6.8 MB** |

窗口被遮挡或最小化时渲染会降到约 8 fps 并跳过字形准备，避免后台空转和被遮挡循环导致的内存增长；空闲可见时仍由事件驱动，不跑常驻渲染循环。

作为参考，旧的 Electron 版本安装包约 119 MB，运行内存按架构估算在 350–550 MB 量级。macOS 上约 45 MB 来自窗口/AppKit 栈、约 13 MB 来自首帧 GPU 资源；终端逻辑本身很小。
## 已知限制与下一步

- **玻璃和 AI 阅读器尚未迁移**。当前是扁平 UI；光学玻璃、主题背景渐变和 AI 输出阅读器在后续阶段。
- **Shell integration 只读取 shell 主动发出的 OSC 7**；尚未向 PowerShell/Git Bash 注入 prompt 钩子，cmd/WSL 的实时 cwd 也还没有。
- 没有自定义标题栏、标签重命名/拖拽排序、链接打开、bracketed paste、滚动条拖拽、命令面板和常用命令。
- 字体族暂不可配置，CJK 宽字符对齐依赖系统字体回退，可能有轻微偏差。
- Windows 构建路径已实现但只在这台 macOS 上验证过；建议在 Windows 上跑 `measure.ps1` 和真实 PowerShell/Git Bash 回归。

## 许可证

MIT。第三方依赖见 `Cargo.lock` 与各 crate 的许可证。
