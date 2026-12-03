---
name: ui-renderer
description: winit/wgpu/glyphon 渲染、物理像素布局、命中测试与设置/搜索 UI
type: topic
updated: 2026-12-02
related: [[terminal-core]], [[shell-config]]
---

# UI 与渲染

## 当前实现

- `Renderer` 持有 wgpu instance/device/queue/surface、矩形管线、glyphon `FontSystem/SwashCache/Viewport/TextAtlas/TextRenderer`、每行一个 `Buffer`。
- 布局全部用物理像素：`scale = window.scale_factor()`，逻辑尺寸乘 scale；终端 `font_px = font_size * scale`，行高 `1.3 * font_px`。
- 顶部 42px 工具栏（品牌、新建/搜索/设置按钮）、34px 标签栏、中间终端、底部 24px 状态栏（均为逻辑像素）。
- 设置页打开时 `terminal_visible=false`，终端文字不绘制；搜索框放在标签栏（不覆盖终端），避免 glyphon 单 pass 覆盖层穿透。
- 矩形：工具栏/标签栏/状态栏/终端底色、标签、按钮、设置面板、边框、cell 背景、选区、搜索命中、光标轮廓、滚动条。全部通过 `rect.wgsl`（NDC 顶点 + alpha blending）绘制。
- 文本：终端每个可见行一个持久 `Buffer`，按 (fg,bold,italic) 合并 rich-text spans；UI 文本每帧临时建 Buffer。所有 TextArea 按物理像素定位，`TextBounds` 裁剪。
- 打开设置/搜索、切换标签、主题/字号/窗口变化、PTY 输出都会 redraw；空闲 `ControlFlow::Wait`。

## 关键文件

- `src/renderer.rs` — `Renderer::new/render`、`update_row_buffers`、`collect_cell_background`、`push_rect`
- `src/ui.rs` — `Rect`、`Action`、`UiInput`、`UiFrame`、`ui::build`、`build_settings`
- `src/main.rs` — `build_ui`、`redraw`、`handle_key`、`handle_mouse`、`handle_cursor_moved`

## 约束与坑

- **坐标统一物理像素**：混用逻辑像素会导致 Retina 下按钮/文本错位。UI 尺寸常量都要乘 `scale`。
- **glyphon 颜色模式**：`TextAtlas::new` 默认 `ColorMode::Accurate` 会把 sRGB 文字色转线性，在非 sRGB surface 上整体变暗；与“矩形直接写 sRGB”混用时颜色不一致，必须用 `ColorMode::Web`。
- **方块字符用矩形**：U+2580–259F 映射到 2×2 象限矩形，必须在所有 cell 背景之后绘制，否则背景会盖住 `█`。
- **前景与背景色板分离**：`resolve_colors` 前景用 `fg_palette`、背景用 `palette`；不要把 bold 映射到 bright。
- **颜色立方体级别**：256 色不是 0/51/102/…，而是 xterm 的 `0,95,135,175,215,255`；写错会让 TUI（Claude Code 等）整体偏暗、偏饱和。
- **先取 surface 再 prepare**：`get_current_texture` 返回 Occluded/Timeout 时不要立刻重请求，否则后台/最小化会全速空转并让 glyph atlas/GPU 资源持续增长；当前实现 120 ms 后重试并跳过 prepare。
- **glyphon 单 pass**：所有文本在同一个 render pass 绘制，无法在两层文本之间插入矩形；因此设置页采用全页模式、搜索框放标签栏，而不是浮在终端上。
- **不要每 cell 一个 TextArea**：按颜色/粗斜体合并 span；否则几十行 × 上百列会创建上千 buffer。
- **矩形顶点每次重绘新建 buffer**：原型够用；高频滚动时可改为持久 buffer + `queue.write_buffer`。
- **CursorIcon API**：winit 0.30 用 `Window::set_cursor(CursorIcon::Text/Pointer)`。
- **点击命中**：`UiFrame.hits` 按绘制顺序追加，命中测试反向查找；设置页打开时过滤标签点击。
- **Tab 命中与关闭按钮重叠**：关闭按钮先加入，激活热区排除关闭宽度。

## 未决问题

- 持久顶点缓冲、脏区/行缓存以降低重绘成本。
- 自定义标题栏（frameless + 窗口控制 + 拖拽区域）。
- 玻璃背景与折射 shader 迁移。
- 设置页滚动（profile 很多/窗口很矮时）。
- 高 DPI 与非整数缩放回归。
