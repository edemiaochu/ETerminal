---
name: current-state
description: ETerminal Rust 版当前完成度、已知问题与下一步
type: state
updated: 2026-12-02
---

# 当前状态

## 已完成（第一阶段：终端核心）

- 仓库重组：删除 Electron/TypeScript 工程，Rust 工程移到根目录；旧实现保存在 tag `electron-legacy`。
- 真实 PTY：portable-pty，Windows ConPTY，macOS/Linux 原生 PTY；resize 与退出清理。
- 多标签：新建/关闭/切换/Ctrl+1..9；标签标题跟随 OSC 2，退出状态显示。
- 回滚：默认 10,000 行；滚轮、Shift+PageUp/PageDown、滚动条指示、状态栏位置。
- 选区：拖拽、双击选词、行软换行处理；复制/粘贴（arboard）。
- 搜索：遍历可见屏幕 + 回滚，宽字符列映射，全部命中高亮，Enter/Shift+Enter 跳转。
- 缩放：9–28 字号，网格/PTY 同步，配置持久化。
- 配色：前景/背景双调色板；bold 不切 bright；前景按 Terminal 实测更亮。
- 文字颜色：`TextAtlas` 使用 `ColorMode::Web`，避免 sRGB→linear 导致文字变暗。
- 方块/制表符：U+2580–259F 用矩形绘制（不依赖字体覆盖），Claude logo/进度条颜色准确。
- 字体：macOS 运行时加载 Terminal.app 的 SF Mono Terminal，默认 24pt / 行高 1.25（对齐 Terminal Basic）。
- 设置页：10 主题（含系统深色/浅色）、字号、默认 Shell；命中测试与关闭。首次运行按 macOS 深/浅色自动选择系统主题。
- Shell profiles：Windows PowerShell 7/5.1、Git Bash、cmd、WSL；macOS/Linux $SHELL、zsh、bash、sh。
- 状态栏：profile、cwd、git 分支、网格、滚动位置、已退出。
- IME：Commit 输入、Preedit 文本跟随光标、候选框锚定。
- 配置：`config.json`（主题、字号、scrollback、profile、窗口尺寸/最大化）。
- 测量：macOS M2 Pro，空终端前台 RSS 98.6 MiB / phys_footprint 69 MB；遮挡空闲 30 秒稳定 91.6 MiB；10k 回滚 115.4–121.8 MiB；二进制 6.8 MB。
- 修复窗口被遮挡时的高频重绘：先获取 surface，Occluded/Timeout 时 120 ms 后重试并跳过字形准备，避免后台内存增长（实测从 263 MB 回到 91.6 MiB 稳定）。
- 测试：`cargo test` 6/6（搜索 ASCII/宽字符列映射、OSC 7 解码/分片、xterm 256 色立方体、主题 JSON 往返）。

## 验证

- `cargo check` 无 warning；`cargo test` 6/6。
- 启动/渲染/PTY 冒烟：`--bench 8` 与 `--fill 10000 --bench 4` 均正常退出。
- 尚未人工回归：真实中文 IME、Windows ConPTY 各 profile、搜索 UI 输入、设置页全交互、长时间运行。

## 已知问题与限制

- Shell integration 未注入：cwd 只在 shell 主动发 OSC 7 时更新；PowerShell/Git Bash/cmd/WSL 实时 cwd 未接入。
- 设置页打开时终端文字不渲染（视觉上是全页设置，符合当前设计）。
- 关闭设置/搜索时行为：搜索关闭会清空查询并回到底部。
- 输出到达会清除当前选区；选中过程中若 shell 有输出会丢失选择。
- 回滚 100k 行时 `vt100` 的 32 B/cell 成本明显（约 280 MiB RSS 量级，见历史原型测量）。
- Windows 未实测；Windows 专属分支只做了编译层面的保守实现。
- 无玻璃、AI 阅读器、命令面板、常用命令、侧栏、链接、bracketed paste、自定义标题栏。

## 下一步

- [ ] Shell integration：PowerShell `-EncodedCommand` 包装 prompt；Git Bash `--rcfile`；macOS zsh `ZDOTDIR`/precmd。
- [ ] 链接识别与 Cmd/Ctrl+点击打开。
- [ ] 滚动条拖拽、选区在滚动/输出时的锚定。
- [ ] bracketed paste、终端鼠标模式（TUI 应用需要）。
- [ ] 字体族选择与更完整的 CJK fallback。
- [ ] 玻璃背景（wgpu 极光 + 折射）与主题表面。
- [ ] AI 阅读器：把 vt100 缓冲区解析为 Markdown/表格并渲染侧栏或面板。
- [ ] 命令面板、常用命令、会话侧栏、自定义标题栏。
- [ ] Windows 打包（icon、NSIS/MSI）、代码签名、CI。

## 最近变化

- 2026-12-03 — 对齐系统 Terminal Basic 的配色与字体：背景 `#282828`、前景/背景双色板、SF Mono Terminal 24pt、方块字符矩形绘制、glyphon `ColorMode::Web`；详见 [history/2026-12-03.md](history/2026-12-03.md)。
- 2026-12-02 — 从 Electron 全量迁移到 Rust 原生实现，完成终端核心第一阶段；详见 [history/2026-12-02.md](history/2026-12-02.md)。
- 2026-11-25 — Electron 版全量实现（legacy，tag `electron-legacy`）。
