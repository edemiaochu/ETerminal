---
name: terminal-core
description: PTY、vt100 解析、多标签、回滚、选区、搜索与 IME 的实现和坑
type: topic
updated: 2026-12-02
related: [[ui-renderer]], [[shell-config]]
---

# 终端核心

## 当前实现

- 每个标签一个 `Session`：独立 `Pty`、`vt100::Parser<TermCallbacks>`、`mpsc::Receiver<Vec<u8>>`、writer、cwd/branch、回滚偏移、选区和搜索状态。
- PTY 读取线程读 16 KiB 块，发送字节后发 `UserEvent::Wake`；EOF 发 `Exited(id)`。UI 只在事件到来时 redraw，空闲不跑循环。
- `vt100` 回调提取 OSC 2 窗口标题；OSC 7 由 `shell::Osc7Scanner` 在原始字节流上增量扫描，更新 cwd 并重算 git 分支。
- 回滚浏览：`Screen::set_scrollback(offset)`；输出到达时若 offset>0，则按 `scrollback_len` 增量补偿，保持视图稳定。
- 搜索：先用 `scrollback_len` 遍历偏移（offset>0 读 row 0，offset=0 读全部可见行），再恢复原偏移；匹配保存绝对行号与 cell 列区间。`search_line` 为每个字符记录起始列和宽度，CJK 宽字符按 2 列高亮。
- 选区：视口坐标 (row,col)；拖拽更新，双击选词；`selection_text` 按行读取，跳过宽字符延续 cell，未 soft-wrap 的行之间插入换行。
- 复制/粘贴：arboard；粘贴时 `\r\n`/`\n` 统一为 `\r`。IME Commit 写入 PTY，Preedit 存在 `App.ime_preedit` 并在光标处绘制。
- 快捷键编码：Named keys 映射 ANSI；Ctrl+字母映射 0x01–0x1A；Alt+文本加 ESC 前缀；Cmd/Ctrl 快捷键在 `main.rs` 先拦截。
- 方块字符（U+2580–259F）由 renderer 用象限矩形按前景色绘制；不要依赖字体 glyph 的覆盖率，否则 Claude logo/进度条会变暗。
- 颜色：16 色前景用 `theme.fg_palette`、背景用 `theme.palette`（macOS Terminal 的前景文字更亮）；256 色的 6×6×6 立方体使用 xterm 标准级别 `0,95,135,175,215,255`；232–255 为灰阶 `8 + n*10`；**bold 不切 bright**（Terminal Basic 实测 BOLD 行与 FG16 行同色）。

## 关键文件

- `src/session.rs` — `Session`、`search_line`、`map_match`、`Selection`、`SearchState`
- `src/pty.rs` — `Pty::spawn`、读取线程、`UserEvent`
- `src/main.rs` — `drain_sessions`、`redraw`、`handle_key`、`handle_mouse`、`handle_ime`
- `src/shell.rs` — `Osc7Scanner`、`git_branch`

## 约束与坑

- **不能把回滚容量当成已用内存**：`vt100` 惰性分配，每行约 1.85 KB（127 列，32 B/cell）。
- **搜索会临时改变 scrollback 偏移**：必须在所有分支恢复；`visible_search_ranges` 用 `scrollback_len - offset` 换算可见行。
- **宽字符不能按字符串偏移高亮**：必须用 cell 列映射，否则 CJK 选区/搜索会错位。
- **新输出会清除选区**：避免复制到已滚走的文本；若要做稳定选区，需要绝对行锚点 + 输出时补偿。
- **`vt100` 没有内置 OSC 7**：必须自己扫描原始字节，注意序列可能跨 chunk。
- **IME 私有锚点**：winit 的 `set_ime_cursor_area` 要按物理像素和真实 cell 位置设置；macOS 上还需允许 IME。
- **`ime_committed` 去重**：Commit 后可能再收到带 text 的 KeyboardInput，当前用一次性标志抑制；长按/连续输入要回归。

## 未决问题

- Shell integration 注入（PowerShell/Git Bash/zsh）。
- 选区在滚动/输出时的稳定锚定。
- bracketed paste 与 TUI 鼠标模式。
- 搜索的增量/去抖（大回滚时每次输入全量扫描）。
