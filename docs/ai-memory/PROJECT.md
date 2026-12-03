---
name: project-overview
description: ETerminal 的定位、Rust 技术栈、运行方式、架构与已知限制
type: project
updated: 2026-12-02
---

# ETerminal

## 是什么

一个原生 Rust 桌面终端：真实 PTY、多标签、回滚、选区/复制粘贴、搜索、10 套主题和可持久化设置。渲染使用 `winit + wgpu + glyphon`，不依赖 Electron/Node/WebView。旧的 Electron 实现保留在 tag `electron-legacy`。

## 技术栈与命令

- 语言/运行时：Rust 1.100（edition 2024），单进程，无 GC
- 窗口/输入：`winit` 0.30
- GPU：`wgpu` 30（Metal / DX12 / Vulkan）
- 文本：`glyphon` 0.12 + `cosmic-text` 0.19（系统字体 + fallback）
- PTY：`portable-pty` 0.9（Windows ConPTY）
- 终端状态：`vt100` 0.18（基于 `vte`）
- 剪贴板：`arboard` 3.7
- 配置：`serde` + `serde_json` + `dirs`
- 运行：`cargo run --release`
- 测试：`cargo test`（当前 6 个：搜索列映射、OSC 7 解码/分片、xterm 256 色立方体、主题 JSON 往返）
- 打包：尚未配置；当前产物是 `target/release/eterminal`（约 6.8 MB，stripped）

## 目录地图

- `src/main.rs` — winit 事件循环、App 状态、标签管理、快捷键、鼠标、剪贴板、配置保存、`--bench`/`--fill`
- `src/pty.rs` — PTY 启动、读取线程、resize、退出清理、`UserEvent`
- `src/session.rs` — 单标签：vt100 Parser、OSC 2 标题回调、OSC 7 扫描、回滚偏移、选区、搜索、复制文本
- `src/renderer.rs` — wgpu surface/矩形管线、glyphon 行缓冲与 UI 文本、光标/选区/搜索/滚动条
- `src/ui.rs` — 工具栏、标签栏、状态栏、搜索框、设置页布局与命中测试
- `src/shell.rs` — profile 检测、OSC 7 扫描/解码、git 分支、`~` 路径显示
- `src/theme.rs` — 10 套主题（含系统深/浅）、终端调色板、UI 表面色
- `src/config.rs` — JSON 配置读写与范围约束
- `src/rect.wgsl` — 纯色矩形 shader（NDC 顶点 + alpha blend）
- `Cargo.toml` / `Cargo.lock` — 依赖与锁定
- `measure.ps1` — Windows 工作集/子进程测量脚本
- `scripts/make-macos-app.sh` — 生成最小 macOS `.app` bundle（不提交二进制）
- `build/` — 旧图标资源，尚未接入 Rust 打包

## 架构与数据流

1. `App::resumed` 创建窗口与 `Renderer`，计算首次网格，创建第一个 `Session`。
2. `Session` 为每个标签创建独立 PTY 和 `vt100::Parser`；PTY 读取线程把字节经 `mpsc` 发送并以 `UserEvent::Wake` 唤醒 winit。
3. `App::redraw` 先 drain 所有标签通道并 `feed` 解析器，再构建 `UiFrame`，最后调用 `Renderer::render`。
4. `vt100` 提供可见屏幕与回滚偏移；回滚浏览用 `Screen::set_scrollback`，搜索会临时遍历回滚偏移并在结束后恢复。
5. 选区保存在视口坐标；滚轮/新输出会清除选区，避免复制到错位文本。
6. `Renderer` 用矩形顶点绘制所有背景/面板/选区/高亮/光标，用 glyphon 绘制终端行与 UI 文本；设置页打开时跳过终端文字。
7. 配置变更即时应用并写 JSON；窗口尺寸在关闭时保存。

## 约定与坑

- **终端行文本使用 rich text spans**：按 (fg,bold,italic) 合并，尾部空格裁掉，避免逐 cell 建 TextArea。
- **回滚是惰性分配**：`vt100` 每 cell 32 B，约 1.85 KB/行（127 列）；空跑时调大 scrollback 不占内存。
- **搜索映射要考虑宽字符**：`search_line` 记录每个字符的起始 cell 列与宽度；CJK 占 2 列。
- **UI 全部物理像素**：布局以 `scale` 乘逻辑尺寸；glyphon 的 TextArea 坐标也是物理像素。
- **设置页不渲染终端文字**：避免 glyphon 单 pass 下覆盖层与终端文字互相穿透；搜索框放在标签栏，不覆盖终端。
- **winit 0.30**：`Window::set_cursor`、`ApplicationHandler`、`CurrentSurfaceTexture` 是当前 API。
- **Windows ConPTY**：每个会话会额外拉起 `conhost.exe`，不计入应用自身 RSS。
- **Shell integration 未注入**：只有 shell 主动发 OSC 7 时 cwd 才更新；PowerShell/Git Bash 的 prompt 钩子尚未实现。

## 关键入口

- `src/main.rs` — `App::redraw`、`new_tab_with_grid`、`handle_key`、`handle_mouse`、`build_ui`、`save_config`
- `src/session.rs` — `Session::feed`、`Session::search`、`Session::selection_text`、`Session::scroll`
- `src/renderer.rs` — `Renderer::render`、`update_row_buffers`、`collect_cell_background`
- `src/ui.rs` — `ui::build`、`build_settings`
- `src/shell.rs` — `profiles`、`Osc7Scanner::scan`、`git_branch`

## 已知限制

- 玻璃背景与 AI 阅读器尚未迁移。
- 无自定义标题栏、链接打开、bracketed paste、滚动条拖拽、标签重命名/排序、命令面板、常用命令。
- 字体族不可配置；CJK 受系统 fallback 影响。
- Windows 代码路径未在真实 Windows 上回归。
- 尚未做代码签名、安装包、自动更新、CI。
