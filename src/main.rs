#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod pty;
mod renderer;
mod session;
mod shell;
mod theme;
mod ui;

use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow};
use arboard::Clipboard;
use config::Config;
use pty::UserEvent;
use renderer::{RenderView, Renderer};
use session::Session;
use shell::Profile;
use theme::Theme;
use ui::{Action, TabInfo, UiFrame, UiInput};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
    event::{ElementState, Ime, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    keyboard::{Key, ModifiersState, NamedKey},
    window::{CursorIcon, Window},
};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let bench_secs = number_arg(&args, "--bench");
    let fill_lines = number_arg(&args, "--fill");
    let start_settings = args.iter().any(|arg| arg == "--settings");
    let color_test = args.iter().any(|arg| arg == "--color-test");
    let theme_override = args
        .iter()
        .position(|arg| arg == "--theme")
        .and_then(|index| args.get(index + 1))
        .cloned();
    let exec_override = args
        .iter()
        .position(|arg| arg == "--exec")
        .and_then(|index| args.get(index + 1))
        .cloned();

    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .build()
        .expect("failed to create event loop");
    event_loop.set_control_flow(ControlFlow::Wait);
    let proxy = event_loop.create_proxy();
    let mut app = App::new(
        proxy,
        bench_secs,
        fill_lines,
        start_settings,
        color_test,
        theme_override,
        exec_override,
    );
    event_loop.run_app(&mut app).expect("event loop failed");
}

fn number_arg(args: &[String], flag: &str) -> Option<usize> {
    let position = args.iter().position(|arg| arg == flag)?;
    args.get(position + 1)?.parse().ok()
}

struct WindowState {
    window: Arc<Window>,
    renderer: Renderer,
    scale: f32,
}

struct App {
    proxy: EventLoopProxy<UserEvent>,
    start: Instant,
    bench_secs: Option<usize>,
    fill_lines: Option<usize>,
    start_settings: bool,
    color_test: bool,
    exec_override: Option<String>,
    config: Config,
    theme: Theme,
    profiles: Vec<Profile>,
    tabs: Vec<Session>,
    active: usize,
    next_id: u64,
    settings_open: bool,
    ime_preedit: String,
    ime_active: bool,
    ime_committed: bool,
    modifiers: ModifiersState,
    focused: bool,
    mouse: (f32, f32),
    mouse_down: bool,
    drag_moved: bool,
    drag_origin: (f32, f32),
    double_click: bool,
    last_click: Option<(Instant, f32, f32)>,
    scroll_accum: f32,
    clipboard: Option<Clipboard>,
    state: Option<WindowState>,
    last_window_title: String,
    hover_kind: u8,
}

impl App {
    fn new(
        proxy: EventLoopProxy<UserEvent>,
        bench_secs: Option<usize>,
        fill_lines: Option<usize>,
        start_settings: bool,
        color_test: bool,
        theme_override: Option<String>,
        exec_override: Option<String>,
    ) -> Self {
        let mut config = Config::load().font_size_clamped();
        if let Some(id) = theme_override {
            if let Ok(name) =
                serde_json::from_value::<theme::ThemeName>(serde_json::Value::String(id))
            {
                config.theme = name;
            }
        }
        let theme = Theme::get(config.theme);
        let profiles = shell::profiles();
        Self {
            proxy,
            start: Instant::now(),
            bench_secs,
            fill_lines,
            start_settings,
            color_test,
            exec_override,
            config,
            theme,
            profiles,
            tabs: Vec::new(),
            active: 0,
            next_id: 1,
            settings_open: false,
            ime_preedit: String::new(),
            ime_active: false,
            ime_committed: false,
            modifiers: ModifiersState::empty(),
            focused: true,
            mouse: (0.0, 0.0),
            mouse_down: false,
            drag_moved: false,
            drag_origin: (0.0, 0.0),
            double_click: false,
            last_click: None,
            scroll_accum: 0.0,
            clipboard: None,
            state: None,
            last_window_title: String::new(),
            hover_kind: 0,
        }
    }

    fn request_redraw(&self) {
        if let Some(state) = &self.state {
            state.window.request_redraw();
        }
    }

    fn active_session(&self) -> Option<&Session> {
        self.tabs.get(self.active)
    }

    fn active_session_mut(&mut self) -> Option<&mut Session> {
        self.tabs.get_mut(self.active)
    }

    fn build_ui(&self) -> Option<UiFrame> {
        let state = self.state.as_ref()?;
        let size = state.window.inner_size();
        let tab_infos: Vec<TabInfo> = self
            .tabs
            .iter()
            .map(|tab| TabInfo {
                title: tab.title(),
                exited: tab.exited,
            })
            .collect();
        let active = self.active_session();
        let cwd = active.map(|tab| tab.cwd_display()).unwrap_or_default();
        let branch = active
            .and_then(|tab| tab.branch.clone())
            .unwrap_or_default();
        let search_open = active.map(|tab| tab.search.open).unwrap_or(false);
        let search_query = active
            .map(|tab| tab.search.query.as_str())
            .unwrap_or_default();
        let search_total = active
            .map(|tab| tab.search.matches.len())
            .unwrap_or_default();
        let search_current = active.map(|tab| tab.search.current).unwrap_or_default();
        let active_profile = active.map(|tab| tab.profile_id.as_str());
        let profile_id = if self.settings_open {
            self.config
                .profile
                .as_deref()
                .or(active_profile)
                .unwrap_or_default()
        } else {
            active_profile.unwrap_or_default()
        };
        let (scroll_offset, scroll_total) = active
            .map(|tab| (tab.view_offset, tab.screen().scrollback_len()))
            .unwrap_or((0, 0));
        let grid = active.map(|tab| (tab.cols, tab.rows)).unwrap_or((0, 0));

        Some(ui::build(&UiInput {
            width: size.width as f32,
            height: size.height as f32,
            scale: state.scale,
            cell_w: state.renderer.cell_w,
            cell_h: state.renderer.cell_h,
            theme: &self.theme,
            tabs: &tab_infos,
            active: self.active,
            settings_open: self.settings_open,
            search_open,
            search_query,
            search_current,
            search_total,
            profiles: &self.profiles,
            profile_id,
            font_size: self.config.font_size,
            cwd: &cwd,
            branch: &branch,
            grid,
            scroll: (scroll_offset, scroll_total),
            exited: active.map(|tab| tab.exited).unwrap_or(false),
        }))
    }

    fn relayout_all(&mut self) {
        if let Some(ui) = self.build_ui() {
            for tab in &mut self.tabs {
                tab.resize(ui.cols, ui.rows);
            }
        }
    }

    fn drain_sessions(&mut self) {
        for tab in &mut self.tabs {
            let mut chunks = Vec::new();
            while let Ok(chunk) = tab.rx().try_recv() {
                chunks.push(chunk);
            }
            for chunk in chunks {
                tab.feed(&chunk);
            }
        }
    }

    fn redraw(&mut self) {
        self.drain_sessions();
        let Some(ui) = self.build_ui() else {
            return;
        };
        let Some(tab) = self
            .tabs
            .get(self.active.min(self.tabs.len().saturating_sub(1)))
        else {
            return;
        };

        let search = tab.visible_search_ranges();
        let cursor = tab.cursor();
        let selection = if ui.terminal_visible {
            tab.selection
        } else {
            None
        };
        let preedit = if self.ime_preedit.is_empty() {
            None
        } else {
            cursor.map(|position| (self.ime_preedit.as_str(), position))
        };
        let scroll = (tab.view_offset, tab.screen().scrollback_len());
        let title = format!("{} — ETerminal", tab.title());

        let Some(state) = self.state.as_mut() else {
            return;
        };
        if title != self.last_window_title {
            state.window.set_title(&title);
            self.last_window_title = title;
        }
        if ui.terminal_visible {
            if let Some((row, col)) = cursor {
                let x = ui.terminal.x + ui.term_pad + col as f32 * ui.cell_w;
                let y = ui.terminal.y + ui.term_pad + row as f32 * ui.cell_h;
                state.window.set_ime_cursor_area(
                    PhysicalPosition::new(x.round() as i32, y.round() as i32),
                    PhysicalSize::new(
                        ui.cell_w.round().max(1.0) as u32,
                        ui.cell_h.round().max(1.0) as u32,
                    ),
                );
            }
        }
        state.renderer.render(RenderView {
            theme: &self.theme,
            ui: &ui,
            screen: if ui.terminal_visible {
                Some(tab.screen())
            } else {
                None
            },
            selection,
            search: &search,
            cursor,
            preedit,
            scroll,
            focused: self.focused,
        });
    }

    fn new_tab(&mut self, inherit_cwd: bool) {
        let (cols, rows) = self
            .build_ui()
            .map(|ui| (ui.cols, ui.rows))
            .unwrap_or((100, 30));
        if let Err(error) = self.new_tab_with_grid(cols, rows, inherit_cwd) {
            eprintln!("failed to create tab: {error:#}");
        }
    }

    fn new_tab_with_grid(&mut self, cols: u16, rows: u16, inherit_cwd: bool) -> Result<()> {
        let profile = if let Some(program) = &self.exec_override {
            Profile {
                id: "exec",
                name: "Exec",
                program: shell::find_in_path(program)
                    .unwrap_or_else(|| std::path::PathBuf::from(program)),
                args: Vec::new(),
            }
        } else {
            shell::find_profile(self.config.profile.as_deref())
                .or_else(|| self.profiles.first().cloned())
                .ok_or_else(|| anyhow!("no shell profile available"))?
        };
        let cwd = if inherit_cwd {
            self.active_session().and_then(|tab| tab.cwd.clone())
        } else {
            None
        };
        let id = self.next_id;
        self.next_id += 1;
        let session = Session::new(
            id,
            &profile,
            cols,
            rows,
            self.config.scrollback,
            cwd,
            self.proxy.clone(),
        )?;
        self.tabs.push(session);
        self.active = self.tabs.len() - 1;
        self.settings_open = false;
        self.request_redraw();
        Ok(())
    }

    fn close_tab(&mut self, index: usize) {
        if index >= self.tabs.len() {
            return;
        }
        self.tabs.remove(index);
        if self.tabs.is_empty() {
            self.active = 0;
            self.new_tab(false);
            return;
        }
        if index < self.active {
            self.active -= 1;
        }
        if self.active >= self.tabs.len() {
            self.active = self.tabs.len() - 1;
        }
        self.request_redraw();
    }

    fn activate_tab(&mut self, index: usize) {
        if index < self.tabs.len() {
            self.active = index;
            self.settings_open = false;
            self.request_redraw();
        }
    }

    fn cycle_tab(&mut self, delta: i32) {
        if self.tabs.len() < 2 {
            return;
        }
        let len = self.tabs.len() as i32;
        self.active = ((self.active as i32 + delta).rem_euclid(len)) as usize;
        self.request_redraw();
    }

    fn toggle_search(&mut self) {
        if self.settings_open {
            self.settings_open = false;
        }
        if let Some(tab) = self.active_session_mut() {
            if tab.search.open {
                tab.close_search();
            } else {
                tab.search.open = true;
                tab.search.stale = false;
                if !tab.search.query.is_empty() {
                    tab.search();
                }
            }
        }
        self.request_redraw();
    }

    fn close_search(&mut self) {
        if let Some(tab) = self.active_session_mut() {
            tab.close_search();
            tab.search.query.clear();
        }
        self.request_redraw();
    }

    fn append_search_text(&mut self, text: &str) {
        if let Some(tab) = self.active_session_mut() {
            tab.search.query.push_str(text);
            tab.search();
        }
        self.request_redraw();
    }

    fn pop_search_char(&mut self) {
        if let Some(tab) = self.active_session_mut() {
            tab.search.query.pop();
            tab.search();
        }
        self.request_redraw();
    }

    fn search_next(&mut self, forward: bool) {
        if let Some(tab) = self.active_session_mut() {
            tab.search_next(forward);
        }
        self.request_redraw();
    }

    fn adjust_font(&mut self, delta: i32) {
        let next = (self.config.font_size + delta as f32).clamp(9.0, 28.0);
        if (next - self.config.font_size).abs() < 0.01 {
            return;
        }
        self.config.font_size = next;
        if let Some(state) = &mut self.state {
            state
                .renderer
                .set_font_metrics(state.scale, self.config.font_size);
        }
        self.relayout_all();
        self.config.save();
        self.request_redraw();
    }

    fn reset_font(&mut self) {
        self.config.font_size = 14.0;
        if let Some(state) = &mut self.state {
            state
                .renderer
                .set_font_metrics(state.scale, self.config.font_size);
        }
        self.relayout_all();
        self.config.save();
        self.request_redraw();
    }

    fn set_theme(&mut self, index: usize) {
        let names = Theme::all();
        let Some(name) = names.get(index).copied() else {
            return;
        };
        self.config.theme = name;
        self.theme = Theme::get(name);
        self.config.save();
        self.request_redraw();
    }

    fn copy_selection(&mut self) {
        let text = self.active_session().and_then(|tab| tab.selection_text());
        let Some(text) = text.filter(|text| !text.is_empty()) else {
            return;
        };
        if let Some(clipboard) = self.clipboard_mut() {
            let _ = clipboard.set_text(text);
        }
        if let Some(tab) = self.active_session_mut() {
            tab.clear_selection();
        }
        self.request_redraw();
    }

    fn paste(&mut self) {
        let text = self
            .clipboard_mut()
            .and_then(|clipboard| clipboard.get_text().ok());
        if let Some(text) = text {
            if let Some(tab) = self.active_session_mut() {
                tab.paste(&text);
                tab.scroll_to_bottom();
            }
            self.request_redraw();
        }
    }

    fn clipboard_mut(&mut self) -> Option<&mut Clipboard> {
        if self.clipboard.is_none() {
            self.clipboard = Clipboard::new().ok();
        }
        self.clipboard.as_mut()
    }

    fn hit_at(&self, position: (f32, f32)) -> Option<Action> {
        let ui = self.build_ui()?;
        ui.hits
            .iter()
            .rev()
            .find(|hit| hit.rect.contains(position.0, position.1))
            .map(|hit| hit.action)
    }

    fn apply_action(&mut self, action: Action, event_loop: &ActiveEventLoop) {
        if self.settings_open && matches!(action, Action::ActivateTab(_) | Action::CloseTab(_)) {
            return;
        }
        match action {
            Action::NewTab => self.new_tab(true),
            Action::CloseTab(index) => self.close_tab(index),
            Action::ActivateTab(index) => self.activate_tab(index),
            Action::ToggleSearch => self.toggle_search(),
            Action::CloseSearch => self.close_search(),
            Action::ToggleSettings => {
                self.settings_open = !self.settings_open;
                if self.settings_open {
                    if let Some(tab) = self.active_session_mut() {
                        tab.close_search();
                    }
                }
                self.request_redraw();
            }
            Action::CloseSettings => {
                self.settings_open = false;
                self.request_redraw();
            }
            Action::Theme(index) => self.set_theme(index),
            Action::FontDelta(delta) => self.adjust_font(delta as i32),
            Action::Profile(index) => {
                if let Some(profile) = self.profiles.get(index) {
                    self.config.profile = Some(profile.id.to_string());
                    self.config.save();
                }
                self.request_redraw();
            }
        }
        let _ = event_loop;
    }

    fn on_resize(&mut self, size: PhysicalSize<u32>) {
        if size.width == 0 || size.height == 0 {
            return;
        }
        if let Some(state) = &mut self.state {
            state.renderer.resize(size);
            state.scale = state.window.scale_factor() as f32;
            state
                .renderer
                .set_font_metrics(state.scale, self.config.font_size);
        }
        self.relayout_all();
        self.request_redraw();
    }

    fn on_scale_changed(&mut self) {
        if let Some(state) = &mut self.state {
            let size = state.window.inner_size();
            state.renderer.resize(size);
            state.scale = state.window.scale_factor() as f32;
            state
                .renderer
                .set_font_metrics(state.scale, self.config.font_size);
        }
        self.relayout_all();
        self.request_redraw();
    }

    fn handle_ime(&mut self, ime: Ime) {
        match ime {
            Ime::Commit(text) => {
                self.ime_active = false;
                self.ime_committed = true;
                self.ime_preedit.clear();
                let search_open = self
                    .active_session()
                    .map(|tab| tab.search.open)
                    .unwrap_or(false);
                if search_open {
                    self.append_search_text(&text);
                } else if !self.settings_open {
                    if let Some(tab) = self.active_session_mut() {
                        tab.write_input(text.as_bytes());
                        tab.scroll_to_bottom();
                    }
                }
                self.request_redraw();
            }
            Ime::Preedit(text, _) => {
                self.ime_active = !text.is_empty();
                self.ime_preedit = text;
                self.request_redraw();
            }
            Ime::Enabled | Ime::Disabled => {
                self.ime_active = false;
                self.ime_preedit.clear();
                self.request_redraw();
            }
        }
    }

    fn handle_key(&mut self, event: &winit::event::KeyEvent, event_loop: &ActiveEventLoop) {
        let ctrl = self.modifiers.control_key();
        let shift = self.modifiers.shift_key();
        let alt = self.modifiers.alt_key();
        let sup = self.modifiers.super_key();
        let primary = if cfg!(target_os = "macos") { sup } else { ctrl };
        let character = match &event.logical_key {
            Key::Character(text) => Some(text.to_lowercase()),
            _ => None,
        };

        if self.settings_open {
            if matches!(event.logical_key, Key::Named(NamedKey::Escape))
                || (primary && character.as_deref() == Some(","))
            {
                self.settings_open = false;
                self.request_redraw();
            }
            return;
        }

        let search_open = self
            .active_session()
            .map(|tab| tab.search.open)
            .unwrap_or(false);
        if search_open {
            if matches!(event.logical_key, Key::Named(NamedKey::Escape))
                || (primary && character.as_deref() == Some("f"))
            {
                self.close_search();
                return;
            }
            if matches!(event.logical_key, Key::Named(NamedKey::Enter)) {
                self.search_next(!shift);
                return;
            }
            if matches!(event.logical_key, Key::Named(NamedKey::Backspace)) {
                self.pop_search_char();
                return;
            }
            if !ctrl && !alt && !sup {
                if let Some(text) = event.text.as_ref() {
                    self.append_search_text(text);
                }
            }
            return;
        }

        if cfg!(target_os = "macos") && sup && character.as_deref() == Some("q") {
            self.save_config();
            event_loop.exit();
            return;
        }

        let is_new_tab = if cfg!(target_os = "macos") {
            sup && !shift && character.as_deref() == Some("t")
        } else {
            ctrl && shift && character.as_deref() == Some("t")
        };
        if is_new_tab {
            self.new_tab(true);
            return;
        }
        let is_close_tab = if cfg!(target_os = "macos") {
            sup && !shift && character.as_deref() == Some("w")
        } else {
            ctrl && shift && character.as_deref() == Some("w")
        };
        if is_close_tab {
            self.close_tab(self.active);
            return;
        }
        if primary && character.as_deref() == Some("f") {
            self.toggle_search();
            return;
        }
        if primary && character.as_deref() == Some(",") {
            self.settings_open = true;
            if let Some(tab) = self.active_session_mut() {
                tab.close_search();
            }
            self.request_redraw();
            return;
        }
        if primary && matches!(character.as_deref(), Some("=") | Some("+")) {
            self.adjust_font(1);
            return;
        }
        if primary && character.as_deref() == Some("-") {
            self.adjust_font(-1);
            return;
        }
        if primary && character.as_deref() == Some("0") {
            self.reset_font();
            return;
        }
        if ctrl && matches!(event.logical_key, Key::Named(NamedKey::Tab)) {
            self.cycle_tab(if shift { -1 } else { 1 });
            return;
        }
        if ctrl && !shift && !alt {
            if let Some(text) = character.as_deref() {
                if text.len() == 1 {
                    let ch = text.as_bytes()[0];
                    if ch.is_ascii_digit() && ch != b'0' {
                        let index = (ch - b'1') as usize;
                        self.activate_tab(index);
                        return;
                    }
                }
            }
        }
        if shift && matches!(event.logical_key, Key::Named(NamedKey::PageUp)) {
            if let Some(tab) = self.active_session_mut() {
                tab.scroll((tab.rows as i32) - 2);
            }
            self.request_redraw();
            return;
        }
        if shift && matches!(event.logical_key, Key::Named(NamedKey::PageDown)) {
            if let Some(tab) = self.active_session_mut() {
                tab.scroll(-((tab.rows as i32) - 2));
            }
            self.request_redraw();
            return;
        }

        let copy_key = (cfg!(target_os = "macos") && sup && character.as_deref() == Some("c"))
            || (ctrl && shift && character.as_deref() == Some("c"));
        if copy_key {
            self.copy_selection();
            return;
        }
        let paste_key = (cfg!(target_os = "macos") && sup && character.as_deref() == Some("v"))
            || (ctrl && shift && character.as_deref() == Some("v"));
        if paste_key {
            self.paste();
            return;
        }
        if !cfg!(target_os = "macos")
            && ctrl
            && !shift
            && character.as_deref() == Some("c")
            && self
                .active_session()
                .and_then(|tab| tab.normalized_selection())
                .is_some()
        {
            self.copy_selection();
            return;
        }

        let bytes = encode_key(
            event,
            ctrl,
            alt,
            sup,
            shift,
            self.ime_active,
            &mut self.ime_committed,
        );
        if let Some(bytes) = bytes {
            if let Some(tab) = self.active_session_mut() {
                tab.write_input(&bytes);
                tab.scroll_to_bottom();
            }
            self.request_redraw();
        }
    }

    fn cell_at(&self, ui: &UiFrame, position: (f32, f32)) -> Option<(u16, u16)> {
        if !ui.terminal.contains(position.0, position.1) {
            return None;
        }
        let x = position.0 - (ui.terminal.x + ui.term_pad);
        let y = position.1 - (ui.terminal.y + ui.term_pad);
        let col = (x / ui.cell_w).floor().clamp(0.0, (ui.cols - 1) as f32) as u16;
        let row = (y / ui.cell_h).floor().clamp(0.0, (ui.rows - 1) as f32) as u16;
        Some((row, col))
    }

    fn cell_at_clamped(&self, ui: &UiFrame, position: (f32, f32)) -> (u16, u16) {
        let x = (position.0 - (ui.terminal.x + ui.term_pad))
            .clamp(0.0, (ui.cols as f32 * ui.cell_w - 0.01).max(0.0));
        let y = (position.1 - (ui.terminal.y + ui.term_pad))
            .clamp(0.0, (ui.rows as f32 * ui.cell_h - 0.01).max(0.0));
        (
            (y / ui.cell_h).floor() as u16,
            (x / ui.cell_w).floor() as u16,
        )
    }

    fn handle_mouse(&mut self, state: ElementState, event_loop: &ActiveEventLoop) {
        if state == ElementState::Released {
            if self.mouse_down {
                self.mouse_down = false;
                if !self.drag_moved && !self.double_click {
                    if let Some(tab) = self.active_session_mut() {
                        tab.clear_selection();
                    }
                    self.request_redraw();
                }
            }
            return;
        }

        if let Some(action) = self.hit_at(self.mouse) {
            self.apply_action(action, event_loop);
            return;
        }
        if self.settings_open {
            return;
        }
        let Some(ui) = self.build_ui() else {
            return;
        };
        let Some((row, col)) = self.cell_at(&ui, self.mouse) else {
            return;
        };
        let now = Instant::now();
        let double = self
            .last_click
            .map(|(time, x, y)| {
                now.duration_since(time) < Duration::from_millis(420)
                    && (x - self.mouse.0).abs() < 5.0
                    && (y - self.mouse.1).abs() < 5.0
            })
            .unwrap_or(false);
        if let Some(tab) = self.active_session_mut() {
            if double {
                tab.select_word_at(row, col);
            } else {
                tab.start_selection(row, col);
            }
        }
        self.double_click = double;
        self.drag_moved = false;
        self.mouse_down = true;
        self.drag_origin = self.mouse;
        self.last_click = Some((now, self.mouse.0, self.mouse.1));
        self.request_redraw();
    }

    fn handle_cursor_moved(&mut self, position: PhysicalPosition<f64>) {
        self.mouse = (position.x as f32, position.y as f32);
        let Some(ui) = self.build_ui() else {
            return;
        };
        let over_terminal = ui.terminal.contains(self.mouse.0, self.mouse.1) && !self.settings_open;
        let hover_kind = if over_terminal {
            1
        } else if ui
            .hits
            .iter()
            .any(|hit| hit.rect.contains(self.mouse.0, self.mouse.1))
        {
            2
        } else {
            0
        };
        if hover_kind != self.hover_kind {
            self.hover_kind = hover_kind;
            if let Some(state) = &self.state {
                state.window.set_cursor(match hover_kind {
                    1 => CursorIcon::Text,
                    2 => CursorIcon::Pointer,
                    _ => CursorIcon::Default,
                });
            }
        }
        if self.mouse_down {
            let (row, col) = self.cell_at_clamped(&ui, self.mouse);
            if (self.mouse.0 - self.drag_origin.0).abs() > 3.0
                || (self.mouse.1 - self.drag_origin.1).abs() > 3.0
            {
                self.drag_moved = true;
            }
            if let Some(tab) = self.active_session_mut() {
                tab.update_selection(row, col);
            }
            self.request_redraw();
        }
    }

    fn handle_wheel(&mut self, delta: MouseScrollDelta) {
        if self.settings_open {
            return;
        }
        let Some(ui) = self.build_ui() else {
            return;
        };
        if !ui.terminal.contains(self.mouse.0, self.mouse.1) {
            return;
        }
        let lines = match delta {
            MouseScrollDelta::LineDelta(_, y) => y * 3.0,
            MouseScrollDelta::PixelDelta(position) => position.y as f32 / ui.cell_h,
        };
        self.scroll_accum += lines;
        let steps = self.scroll_accum.trunc() as i32;
        self.scroll_accum -= steps as f32;
        if steps != 0 {
            if let Some(tab) = self.active_session_mut() {
                tab.scroll(steps);
            }
            self.request_redraw();
        }
    }

    fn save_config(&mut self) {
        if let Some(state) = &self.state {
            let size = state.window.inner_size();
            let scale = state.scale.max(0.5);
            self.config.window_width = size.width as f32 / scale;
            self.config.window_height = size.height as f32 / scale;
            self.config.window_maximized = state.window.is_maximized();
        }
        self.config.save();
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title("ETerminal")
            .with_inner_size(LogicalSize::new(
                self.config.window_width as f64,
                self.config.window_height as f64,
            ))
            .with_min_inner_size(LogicalSize::new(640.0, 400.0));
        let window = Arc::new(event_loop.create_window(attributes).expect("create window"));
        window.set_ime_allowed(true);
        if Config::path().map(|path| !path.exists()).unwrap_or(false) {
            let system_theme = match window.theme() {
                Some(winit::window::Theme::Light) => theme::ThemeName::SystemLight,
                _ => theme::ThemeName::SystemDark,
            };
            self.config.theme = system_theme;
            self.theme = Theme::get(system_theme);
            self.config.save();
        }
        let scale = window.scale_factor() as f32;
        let renderer = pollster::block_on(Renderer::new(
            window.clone(),
            event_loop,
            scale,
            self.config.font_size,
        ));
        self.state = Some(WindowState {
            window: window.clone(),
            renderer,
            scale,
        });
        if self.config.window_maximized {
            window.set_maximized(true);
        }

        let (cols, rows) = self
            .build_ui()
            .map(|ui| (ui.cols, ui.rows))
            .unwrap_or((100, 30));
        let _ = self.new_tab_with_grid(cols, rows, false);
        self.settings_open = self.start_settings;
        if self.color_test {
            if let Some(tab) = self.active_session_mut() {
                tab.feed(color_chart().as_bytes());
                tab.scroll_to_bottom();
            }
        }
        if let Some(lines) = self.fill_lines {
            if let Some(tab) = self.active_session_mut() {
                tab.fill_scrollback(lines);
            }
        }
        window.request_redraw();
        println!(
            "[bench] window_ready_ms={} grid={}x{}",
            self.start.elapsed().as_millis(),
            cols,
            rows
        );

        if let Some(seconds) = self.bench_secs {
            let proxy = self.proxy.clone();
            std::thread::spawn(move || {
                for second in 1..=seconds {
                    std::thread::sleep(Duration::from_secs(1));
                    if let Some(stats) = memory_stats::memory_stats() {
                        println!(
                            "[bench] t={second}s rss={:.1} MiB",
                            stats.physical_mem as f64 / 1_048_576.0
                        );
                    }
                }
                let _ = proxy.send_event(UserEvent::Exit);
            });
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => {
                self.save_config();
                event_loop.exit();
            }
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::Resized(size) => self.on_resize(size),
            WindowEvent::ScaleFactorChanged { .. } => self.on_scale_changed(),
            WindowEvent::Focused(focused) => {
                self.focused = focused;
                self.request_redraw();
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed {
                    self.handle_key(&event, event_loop);
                }
            }
            WindowEvent::Ime(ime) => self.handle_ime(ime),
            WindowEvent::CursorMoved { position, .. } => self.handle_cursor_moved(position),
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => self.handle_mouse(state, event_loop),
            WindowEvent::MouseWheel { delta, .. } => self.handle_wheel(delta),
            _ => {}
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Wake => self.request_redraw(),
            UserEvent::Exited(id) => {
                if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
                    tab.mark_exited();
                }
                self.request_redraw();
            }
            UserEvent::Exit => event_loop.exit(),
        }
    }
}

fn encode_key(
    event: &winit::event::KeyEvent,
    ctrl: bool,
    alt: bool,
    sup: bool,
    shift: bool,
    ime_active: bool,
    ime_committed: &mut bool,
) -> Option<Vec<u8>> {
    if ctrl && !alt && !sup {
        if let Key::Character(text) = &event.logical_key {
            if let Some(ch) = text.chars().next() {
                let ch = ch.to_ascii_lowercase();
                if ch.is_ascii_lowercase() {
                    return Some(vec![ch as u8 - b'a' + 1]);
                }
            }
        }
    }

    let named = match &event.logical_key {
        Key::Named(NamedKey::Enter) => Some(b"\r".to_vec()),
        Key::Named(NamedKey::Backspace) => Some(b"\x7f".to_vec()),
        Key::Named(NamedKey::Delete) => Some(b"\x1b[3~".to_vec()),
        Key::Named(NamedKey::Tab) if shift => Some(b"\x1b[Z".to_vec()),
        Key::Named(NamedKey::Tab) => Some(b"\t".to_vec()),
        Key::Named(NamedKey::Escape) => Some(b"\x1b".to_vec()),
        Key::Named(NamedKey::ArrowUp) => Some(b"\x1b[A".to_vec()),
        Key::Named(NamedKey::ArrowDown) => Some(b"\x1b[B".to_vec()),
        Key::Named(NamedKey::ArrowRight) => Some(b"\x1b[C".to_vec()),
        Key::Named(NamedKey::ArrowLeft) => Some(b"\x1b[D".to_vec()),
        Key::Named(NamedKey::Home) => Some(b"\x1b[H".to_vec()),
        Key::Named(NamedKey::End) => Some(b"\x1b[F".to_vec()),
        Key::Named(NamedKey::PageUp) => Some(b"\x1b[5~".to_vec()),
        Key::Named(NamedKey::PageDown) => Some(b"\x1b[6~".to_vec()),
        Key::Named(NamedKey::Insert) => Some(b"\x1b[2~".to_vec()),
        _ => None,
    };
    if named.is_some() {
        return named;
    }

    if ctrl || sup || ime_active {
        return None;
    }
    if *ime_committed {
        *ime_committed = false;
        return None;
    }
    let text = event.text.as_ref()?;
    if alt {
        let mut bytes = Vec::with_capacity(text.len() + 1);
        bytes.push(0x1b);
        bytes.extend_from_slice(text.as_bytes());
        return Some(bytes);
    }
    Some(text.as_bytes().to_vec())
}

fn color_chart() -> String {
    let mut out = String::from("\x1b[2J\x1b[HNORMAL TEXT 0123456789 你好\r\nFG16: ");
    for code in (30..=37).chain(90..=97) {
        out.push_str(&format!("\x1b[{code}m██\x1b[0m "));
    }
    out.push_str("\r\nBG16: ");
    for code in (40..=47).chain(100..=107) {
        out.push_str(&format!("\x1b[{code}m  \x1b[0m "));
    }
    out.push_str("\r\n256:  ");
    for index in [
        16, 17, 21, 33, 39, 45, 51, 63, 75, 81, 87, 93, 99, 105, 111, 117, 123, 129, 135, 141, 147,
        153, 159, 165, 171, 177, 183, 189, 195, 201, 207, 213, 219, 225, 231, 232, 240, 248, 255,
    ] {
        out.push_str(&format!("\x1b[48;5;{index}m  \x1b[0m"));
    }
    out.push_str("\r\nTRUE: ");
    for color in [
        "215;119;87",
        "245;158;11",
        "239;68;68",
        "226;232;240",
        "10;132;255",
    ] {
        out.push_str(&format!("\x1b[48;2;{color}m  \x1b[0m "));
    }
    out.push_str("\r\nBOLD: ");
    for code in (30..=37).chain(90..=97) {
        out.push_str(&format!("\x1b[1;{code}m██\x1b[0m "));
    }
    out.push_str("\r\nBOLDT: ");
    for color in [
        "215;119;87",
        "245;158;11",
        "239;68;68",
        "226;232;240",
        "10;132;255",
    ] {
        out.push_str(&format!("\x1b[1;38;2;{color}m██\x1b[0m "));
    }
    out.push_str("\r\n");
    out
}
