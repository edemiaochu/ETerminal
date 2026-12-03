---
name: packaging
description: 构建命令、性能测量、Windows 打包与平台注意事项
type: topic
updated: 2026-12-02
related: [[ui-renderer]], [[shell-config]]
---

# 构建与测量

## 当前实现

- 构建：`cargo build --release` → `target/release/eterminal`（stripped，约 6.8 MB）。
- 运行：`cargo run --release`；Windows 直接运行 exe。
- 测试：`cargo test`（当前 4 个：搜索列映射、宽字符、OSC 7 解码/分片）。
- 检查：`cargo check` 无 warning（保持这个状态）。
- 测量：
  - `cargo run --release -- --bench N`：每秒打印进程 RSS，N 秒后退出；启动时打印 `window_ready_ms` 与网格。
  - `--fill N`：预填 N 行回滚，配合 `--bench` 测回滚成本。
  - `measure.ps1`：Windows 上测自身工作集/私有内存和后代进程总量。
- 依赖：`wgpu` 只开 `std/parking_lot/metal/dx12/vulkan/wgsl`，避免多余后端。
- Release profile：`strip=true`、`lto="thin"`、`codegen-units=1`。

## 实测（macOS M2 Pro / 32 GB / macOS 27.2.1 / Metal 4）

- 窗口 1100×700，Retina 2×，网格 128×31，默认极光主题：
  - 空终端前台：RSS **98.6 MiB**（phys_footprint **69 MB**）。
  - 遮挡空闲 30 秒：RSS **91.6 MiB**，平稳（120 ms 降频、跳过字形准备）。
  - 填充 10,000 行：RSS **115.4–121.8 MiB**。
  - 冷启动 `window_ready_ms` 约 419 ms；热启动 160–174 ms（字体/着色器缓存）。
- 内存大头是 macOS 窗口/AppKit 栈（约 45 MB）和首帧 GPU 资源（约 13 MB），终端逻辑与字体约 2 MB。
- 回滚成本：`vt100` 32 B/cell，127 列约 1.85 KB/行；100k 行约 +185 MiB。
- Windows 上每个 ConPTY 会话还会拉起 `conhost.exe`（约 15–40 MB），不计入应用自身 RSS。

## 关键文件

- `Cargo.toml` — 依赖、features、release profile
- `measure.ps1` — Windows 内存测量
- `build/` — 旧图标资源（Rust 打包尚未接入）

## 约束与坑

- **首次 release 编译较慢**（wgpu/glyphon LTO 约 50 s+）；增量 check 很快。
- **`cargo check` 与 `cargo build` 结果可能不同步**：以 build + 实跑为准。
- **前台运行 GUI 会阻塞**：测量用 `--bench` 或后台运行；不要用 `sleep` 轮询输出。
- **Windows 打包未配置**：需要 icon（`.ico`）、资源文件、NSIS/WiX 或 cargo-bundle/tauri-bundler 方案；`build/icon.ico` 可复用。
- **签名/更新/CI 均未做**：Windows SmartScreen 会提示未签名。
- **RSS 包含共享框架页**：Activity Monitor 的“内存”（phys_footprint）通常更低；比较时注明指标。

## 未决问题

- Windows 真实构建/安装包/图标/签名。
- macOS `.app` bundle 与图标。
- CI（build + test + clippy）。
- 长时间运行、超大日志、100k 回滚压力测试。
