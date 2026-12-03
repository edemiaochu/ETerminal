---
name: shell-config
description: Shell profile 检测、OSC 7/git 分支、8 套主题与 JSON 配置
type: topic
updated: 2026-12-02
related: [[terminal-core]], [[ui-renderer]]
---

# Shell 与配置

## 当前实现

- `shell::profiles()`：
  - Windows：`pwsh.exe` → PowerShell 7；`powershell.exe` → 5.1；`ProgramFiles`/`ProgramFiles(x86)`/`LOCALAPPDATA` 下的 Git `bash.exe`；`cmd.exe`；`wsl.exe`。
  - Unix：`$SHELL` 为 zsh/bash 时优先，否则探测 `/bin/zsh`、`/bin/bash`、`/bin/sh`；均带 `-l`。
- Windows Git Bash 参数 `--login -i`（长选项在前）。
- `find_in_path` 自行遍历 `PATH`（Windows 自动补 `.exe`），不依赖外部 which。
- OSC 7 扫描：`Osc7Scanner` 在原始 PTY 字节流上增量查找 `ESC ] 7 ; file://...`，支持 BEL 或 `ESC \` 终止、跨 chunk；解析后 percent-decode，Windows 去掉 `/C:` 前导斜杠。
- git 分支：从 cwd 向上找 `.git`（目录或 worktree 的 `gitdir:` 文件），读 `HEAD`，`ref: refs/heads/x` → x，否则短 hash。
- 主题：10 套（aurora/ocean/forest/ember/violet/black/graphite/light/systemdark/systemlight），`Theme` 包含终端底色、16 色 ANSI 调色板、前景/光标、UI bg/fg/border、激活标签、选区/搜索高亮色。系统深色按 Terminal Basic 实测：`#282828` 背景、白字、灰光标、Basic 16 色；系统浅色为白底黑字。首次运行按窗口主题自动选择。macOS 字体从 Terminal.app 动态加载 SF Mono Terminal，默认 24pt。
- 配置：`dirs::config_dir()/ETerminal/config.json`，`serde(default)` 容错；`font_size_clamped` 限制 9–28、scrollback 1k–200k、窗口 480×320 起。
- 保存时机：主题/字号/默认 profile 变更即时保存；窗口尺寸/最大化在关闭时保存。

## 关键文件

- `src/shell.rs` — `profiles`、`find_in_path`、`Osc7Scanner`、`parse_osc7`、`git_branch`、`display_cwd`
- `src/theme.rs` — `ThemeName`、`Theme::get`、`Theme::all`、`mix/rgba`
- `src/config.rs` — `Config::load/save/path`
- `src/main.rs` — `set_theme`、`adjust_font`、`save_config`

## 约束与坑

- **OSC 7 只有 shell 主动发才有效**：当前未注入 prompt 钩子，PowerShell/Git Bash/cmd/WSL 的 `cd` 不会实时更新状态栏。
- **Git Bash 的 `--rcfile` 若实现，必须放在 `-i` 前**（旧 Electron 版踩过坑）。
- **`config.json` 解析失败会整体回默认**：手改坏了会丢设置；后续可做逐字段容错。
- **主题切换只改颜色，不改布局几何**；终端调色板与 UI 表面色需同时切换。
- **浅色主题对比度**：terminal_bg 为 `#fbfaf6`，前景深色；不要直接把深色主题的白色文字复用。
- **Windows 路径显示**：OSC 7 是 URL 形式，解析后是 `C:/...`；`display_cwd` 的 `~` 替换同时处理 `/` 和 `\`。

## 未决问题

- Shell integration：PowerShell `-EncodedCommand` 包装 prompt；Git Bash 生成 rcfile；zsh `ZDOTDIR` + precmd；cmd/WSL。
- 字体族设置、profile 参数自定义。
- 主题编辑/导入导出。
