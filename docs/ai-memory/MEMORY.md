# 项目记忆索引

> 给 AI：先读这里。按下方顺序读取，不要一次性读全部历史。
> 读取顺序：PROJECT.md → STATE.md → 相关 topics → 最近 1–3 个 history。

## 项目
- [项目概览](PROJECT.md) — Rust 原生终端，winit + wgpu + glyphon + portable-pty，Electron 版在 tag `electron-legacy`
- [当前状态](STATE.md) — 终端核心第一阶段完成；玻璃/AI 阅读器与 shell integration 待继续

## 主题
- [终端核心](topics/terminal-core.md) — PTY、vt100、多标签、回滚、选区、搜索、IME
- [UI 与渲染](topics/ui-renderer.md) — winit/wgpu/glyphon、物理像素布局、命中测试、设置页/搜索框
- [Shell 与配置](topics/shell-config.md) — profile 检测、OSC 7、git 分支、10 主题、config.json
- [构建与测量](topics/packaging.md) — cargo 命令、bench、内存、Windows 构建与打包待办

## 历史
- [2026-12-03](history/2026-12-03.md) — 对齐系统 Terminal 配色/字体，修复 Claude logo 与文字颜色
- [2026-12-02](history/2026-12-02.md) — 从 Electron 迁移到 Rust，完成终端核心与仓库清理
- [2026-11-25](history/2026-11-25.md) — Electron 版全量实现（legacy，tag `electron-legacy`）
- [历史归档](history/ARCHIVE.md) — 初始化之前的压缩历史
