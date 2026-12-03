# Third-Party Notices

ETerminal is licensed under the MIT License (see `LICENSE`).

This Rust implementation links the following direct dependencies. Each is used
under its own license; the full dependency graph and versions are pinned in
`Cargo.lock`.

| Crate | License |
|---|---|
| `winit` | Apache-2.0 OR MIT |
| `wgpu` | Apache-2.0 OR MIT |
| `glyphon` | MIT OR Apache-2.0 OR Zlib |
| `cosmic-text` | MIT OR Apache-2.0 |
| `portable-pty` | MIT |
| `vt100` | MIT |
| `arboard` | MIT OR Apache-2.0 |
| `serde` / `serde_json` | MIT OR Apache-2.0 |
| `dirs` | MIT OR Apache-2.0 |
| `bytemuck` | Zlib OR Apache-2.0 OR MIT |
| `unicode-width` | MIT OR Apache-2.0 |
| `memory-stats` | MIT OR Apache-2.0 |
| `anyhow` | MIT OR Apache-2.0 |
| `pollster` | MIT OR Apache-2.0 |

No fonts are bundled; the terminal renders with the operating system's
monospace and fallback fonts via `fontdb` / `cosmic-text`.

The previous Electron implementation (kept at git tag `electron-legacy`)
included its own set of JavaScript dependencies; their notices remain available
in that tag's `THIRD_PARTY_NOTICES.md`.
