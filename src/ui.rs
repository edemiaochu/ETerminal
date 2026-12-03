use crate::shell::Profile;
use crate::theme::{Rgb, Rgba, Theme};

#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            x,
            y,
            w: w.max(0.0),
            h: h.max(0.0),
        }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x <= self.right() && y >= self.y && y <= self.bottom()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    NewTab,
    CloseTab(usize),
    ActivateTab(usize),
    ToggleSearch,
    CloseSearch,
    ToggleSettings,
    CloseSettings,
    Theme(usize),
    FontDelta(i8),
    Profile(usize),
}

#[derive(Clone, Debug)]
pub struct Hit {
    pub rect: Rect,
    pub action: Action,
}

#[derive(Clone, Debug)]
pub struct UiText {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub line_height: f32,
    pub color: Rgb,
    pub bold: bool,
    pub max_width: f32,
    pub monospace: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct UiRect {
    pub rect: Rect,
    pub color: Rgba,
}

#[derive(Clone, Debug)]
pub struct TabInfo {
    pub title: String,
    pub exited: bool,
}

pub struct UiInput<'a> {
    pub width: f32,
    pub height: f32,
    pub scale: f32,
    pub cell_w: f32,
    pub cell_h: f32,
    pub theme: &'a Theme,
    pub tabs: &'a [TabInfo],
    pub active: usize,
    pub settings_open: bool,
    pub search_open: bool,
    pub search_query: &'a str,
    pub search_current: usize,
    pub search_total: usize,
    pub profiles: &'a [Profile],
    pub profile_id: &'a str,
    pub font_size: f32,
    pub cwd: &'a str,
    pub branch: &'a str,
    pub grid: (u16, u16),
    pub scroll: (usize, usize),
    pub exited: bool,
}

pub struct UiFrame {
    pub rects: Vec<UiRect>,
    pub texts: Vec<UiText>,
    pub hits: Vec<Hit>,
    pub toolbar: Rect,
    pub terminal: Rect,
    pub status: Rect,
    pub term_pad: f32,
    pub cols: u16,
    pub rows: u16,
    pub cell_w: f32,
    pub cell_h: f32,
    pub terminal_visible: bool,
}

pub fn build(input: &UiInput<'_>) -> UiFrame {
    let s = input.scale;
    let theme = input.theme;
    let toolbar_h = 42.0 * s;
    let tabbar_h = 34.0 * s;
    let status_h = 24.0 * s;
    let pad = 10.0 * s;
    let ui_size = 13.0 * s;
    let ui_line = ui_size * 1.25;
    let small = 11.0 * s;

    let toolbar = Rect::new(0.0, 0.0, input.width, toolbar_h);
    let tabbar = Rect::new(0.0, toolbar_h, input.width, tabbar_h);
    let status = Rect::new(0.0, input.height - status_h, input.width, status_h);
    let content_top = toolbar.bottom() + tabbar_h;
    let content_height = (status.y - content_top).max(0.0);
    let terminal = Rect::new(0.0, content_top, input.width, content_height);

    let mut frame = UiFrame {
        rects: Vec::new(),
        texts: Vec::new(),
        hits: Vec::new(),
        toolbar,
        terminal,
        status,
        term_pad: pad,
        cols: 2,
        rows: 2,
        cell_w: input.cell_w,
        cell_h: input.cell_h,
        terminal_visible: !input.settings_open,
    };

    let cols =
        (((terminal.w - 2.0 * pad) / input.cell_w).floor() as i64).clamp(2, u16::MAX as i64) as u16;
    let rows =
        (((terminal.h - 2.0 * pad) / input.cell_h).floor() as i64).clamp(2, u16::MAX as i64) as u16;
    frame.cols = cols;
    frame.rows = rows;

    // Base chrome.
    frame.rects.push(UiRect {
        rect: toolbar,
        color: rgba(theme.toolbar_bg, 1.0),
    });
    frame.rects.push(UiRect {
        rect: tabbar,
        color: rgba(theme.tabbar_bg, 1.0),
    });
    frame.rects.push(UiRect {
        rect: terminal,
        color: rgba(theme.terminal_bg, 1.0),
    });
    frame.rects.push(UiRect {
        rect: status,
        color: rgba(theme.status_bg, 1.0),
    });

    // Toolbar: brand.
    push_text(
        &mut frame,
        "ETerminal",
        16.0 * s,
        center_y(toolbar, 16.0 * s),
        16.0 * s,
        20.0 * s,
        theme.ui_fg,
        true,
        input.width,
        false,
    );

    // Toolbar: new tab + search + settings buttons on the right.
    let button = 28.0 * s;
    let gap = 6.0 * s;
    let mut bx = input.width - 12.0 * s - button;
    let settings_rect = Rect::new(bx, toolbar.y + (toolbar.h - button) / 2.0, button, button);
    bx -= button + gap;
    let search_rect = Rect::new(bx, toolbar.y + (toolbar.h - button) / 2.0, button, button);
    bx -= button + gap;
    let new_rect = Rect::new(bx, toolbar.y + (toolbar.h - button) / 2.0, button, button);
    for (rect, label, action) in [
        (new_rect, "+", Action::NewTab),
        (search_rect, "⌕", Action::ToggleSearch),
        (settings_rect, "⚙", Action::ToggleSettings),
    ] {
        frame.rects.push(UiRect {
            rect,
            color: theme.inactive_tab,
        });
        push_text(
            &mut frame,
            label,
            rect.x + button * 0.28,
            center_y(rect, 16.0 * s),
            15.0 * s,
            18.0 * s,
            theme.ui_fg,
            false,
            button,
            false,
        );
        frame.hits.push(Hit { rect, action });
    }

    // Tab bar or search bar. The settings page covers this row, so skip its
    // text/hits entirely while settings are open.
    if !input.settings_open && input.search_open {
        let inner = Rect::new(
            pad,
            tabbar.y + 3.0 * s,
            tabbar.w - pad * 2.0 - 28.0 * s,
            tabbar.h - 6.0 * s,
        );
        frame.rects.push(UiRect {
            rect: inner,
            color: rgba(theme.panel_bg, 1.0),
        });
        push_border(&mut frame, inner, theme.ui_border, 1.0 * s);
        let query = if input.search_query.is_empty() {
            "搜索终端内容…".to_string()
        } else {
            format!("{}▌", input.search_query)
        };
        push_text(
            &mut frame,
            &query,
            inner.x + 10.0 * s,
            center_y(inner, ui_size),
            ui_size,
            ui_line,
            if input.search_query.is_empty() {
                theme.ui_dim
            } else {
                theme.ui_fg
            },
            false,
            inner.w - 100.0 * s,
            false,
        );
        let count = if input.search_total > 0 {
            format!("{}/{}", input.search_current + 1, input.search_total)
        } else if input.search_query.is_empty() {
            String::new()
        } else {
            "0/0".to_string()
        };
        if !count.is_empty() {
            let width = text_width(&count, small);
            push_text(
                &mut frame,
                &count,
                inner.right() - width - 12.0 * s,
                center_y(inner, small),
                small,
                small * 1.25,
                theme.ui_dim,
                false,
                width + 4.0,
                false,
            );
        }
        let close = Rect::new(
            tabbar.right() - pad - 24.0 * s,
            tabbar.y + (tabbar.h - 24.0 * s) / 2.0,
            24.0 * s,
            24.0 * s,
        );
        frame.rects.push(UiRect {
            rect: close,
            color: theme.inactive_tab,
        });
        push_text(
            &mut frame,
            "×",
            close.x + 7.0 * s,
            center_y(close, 14.0 * s),
            14.0 * s,
            16.0 * s,
            theme.ui_fg,
            false,
            close.w,
            false,
        );
        frame.hits.push(Hit {
            rect: close,
            action: Action::CloseSearch,
        });
    } else if !input.settings_open {
        let tabs_area = Rect::new(pad, tabbar.y, (tabbar.w - pad * 2.0).max(1.0), tabbar.h);
        let count = input.tabs.len().max(1) as f32;
        let gap = 4.0 * s;
        let max_w = 210.0 * s;
        let available = tabs_area.w;
        let mut tab_w = ((available - gap * (count - 1.0)) / count).min(max_w);
        tab_w = tab_w.max(70.0 * s);
        let close_w = 20.0 * s;
        for (index, tab) in input.tabs.iter().enumerate() {
            let active = index == input.active;
            let x = tabs_area.x + index as f32 * (tab_w + gap);
            if x >= tabs_area.right() {
                break;
            }
            let rect = Rect::new(x, tabbar.y + 3.0 * s, tab_w, tabbar.h - 3.0 * s);
            frame.rects.push(UiRect {
                rect,
                color: if active {
                    rgba(
                        (theme.active_tab.0, theme.active_tab.1, theme.active_tab.2),
                        theme.active_tab.3,
                    )
                } else {
                    theme.inactive_tab
                },
            });
            if active {
                frame.rects.push(UiRect {
                    rect: Rect::new(rect.x, rect.bottom() - 2.0 * s, rect.w, 2.0 * s),
                    color: rgba(theme.accent, 1.0),
                });
            }
            let title_color = if tab.exited {
                theme.ui_dim
            } else if active {
                theme.ui_fg
            } else {
                theme.ui_dim
            };
            push_text(
                &mut frame,
                &tab.title,
                rect.x + 10.0 * s,
                center_y(rect, ui_size),
                ui_size,
                ui_line,
                title_color,
                active,
                rect.w - close_w - 18.0 * s,
                false,
            );
            let close = Rect::new(
                rect.right() - close_w - 4.0 * s,
                rect.y + (rect.h - close_w) / 2.0,
                close_w,
                close_w,
            );
            if index > 0 || input.tabs.len() > 1 {
                push_text(
                    &mut frame,
                    "×",
                    close.x + 5.0 * s,
                    center_y(close, 12.0 * s),
                    12.0 * s,
                    14.0 * s,
                    theme.ui_dim,
                    false,
                    close.w,
                    false,
                );
                frame.hits.push(Hit {
                    rect: close,
                    action: Action::CloseTab(index),
                });
            }
            frame.hits.push(Hit {
                rect: Rect::new(rect.x, rect.y, rect.w - close_w - 6.0 * s, rect.h),
                action: Action::ActivateTab(index),
            });
        }
    }

    // Status bar.
    let profile = input
        .profiles
        .iter()
        .find(|profile| profile.id == input.profile_id)
        .map(|profile| profile.name)
        .unwrap_or("Shell");
    let left = if input.exited {
        format!("{profile}  ·  {}  ·  已退出", input.cwd)
    } else {
        format!("{profile}  ·  {}", input.cwd)
    };
    push_text(
        &mut frame,
        &left,
        pad,
        center_y(status, small),
        small,
        small * 1.25,
        theme.ui_dim,
        false,
        status.w * 0.62,
        false,
    );
    let scroll = if input.scroll.1 > 0 {
        format!(" ↑{}", input.scroll.0)
    } else {
        String::new()
    };
    let right = format!(
        "{}  {}x{}{}",
        if input.branch.is_empty() {
            ""
        } else {
            input.branch
        },
        input.grid.0,
        input.grid.1,
        scroll
    );
    let width = text_width(&right, small);
    push_text(
        &mut frame,
        right.trim(),
        status.right() - width - pad,
        center_y(status, small),
        small,
        small * 1.25,
        theme.ui_dim,
        false,
        width + 4.0,
        false,
    );

    if input.settings_open {
        build_settings(&mut frame, input, s);
    }

    frame
}

fn build_settings(frame: &mut UiFrame, input: &UiInput<'_>, s: f32) {
    let theme = input.theme;
    let page = Rect::new(
        frame.toolbar.x,
        frame.toolbar.bottom(),
        frame.toolbar.w,
        (frame.status.y - frame.toolbar.bottom()).max(0.0),
    );
    frame.rects.push(UiRect {
        rect: page,
        color: rgba(theme.panel_bg, 1.0),
    });

    let panel_w = 620.0 * s;
    let panel_w = panel_w.min(page.w - 48.0 * s);
    let theme_rows = (Theme::all().len() + 3) / 4;
    let content_h = 182.0 + 58.0 * theme_rows as f32 + 28.0 * input.profiles.len() as f32;
    let panel_h = (content_h * s).min(page.h - 48.0 * s);
    let panel = Rect::new(
        page.x + (page.w - panel_w) / 2.0,
        page.y + (page.h - panel_h) / 2.0,
        panel_w,
        panel_h,
    );
    frame.rects.push(UiRect {
        rect: panel,
        color: rgba(theme.base, 1.0),
    });
    push_border(frame, panel, theme.ui_border, 1.0 * s);

    let pad = 26.0 * s;
    let ui_size = 13.0 * s;
    let small = 11.0 * s;

    push_text(
        frame,
        "设置",
        panel.x + pad,
        panel.y + 18.0 * s,
        18.0 * s,
        22.0 * s,
        theme.ui_fg,
        true,
        panel.w - pad * 2.0,
        false,
    );
    let close = Rect::new(
        panel.right() - pad - 28.0 * s,
        panel.y + 16.0 * s,
        28.0 * s,
        26.0 * s,
    );
    frame.rects.push(UiRect {
        rect: close,
        color: theme.inactive_tab,
    });
    push_text(
        frame,
        "×",
        close.x + 8.0 * s,
        center_y(close, 15.0 * s),
        15.0 * s,
        18.0 * s,
        theme.ui_fg,
        false,
        close.w,
        false,
    );
    frame.hits.push(Hit {
        rect: close,
        action: Action::CloseSettings,
    });

    let mut y = panel.y + 62.0 * s;
    push_text(
        frame,
        "主题",
        panel.x + pad,
        y,
        ui_size,
        ui_size * 1.25,
        theme.ui_dim,
        false,
        panel.w,
        false,
    );
    y += 24.0 * s;

    let names = Theme::all();
    let cols = 4usize;
    let rows = (names.len() + cols - 1) / cols;
    let gap = 14.0 * s;
    let inner_w = panel.w - pad * 2.0;
    let swatch_w = (inner_w - gap * (cols as f32 - 1.0)) / cols as f32;
    let swatch_h = 34.0 * s;
    for (index, name) in names.iter().enumerate() {
        let row = index / cols;
        let col = index % cols;
        let rect = Rect::new(
            panel.x + pad + col as f32 * (swatch_w + gap),
            y + row as f32 * (swatch_h + 24.0 * s),
            swatch_w,
            swatch_h,
        );
        let theme_def = Theme::get(*name);
        frame.rects.push(UiRect {
            rect: Rect::new(rect.x, rect.y, rect.w / 2.0, rect.h),
            color: rgba(theme_def.from, 1.0),
        });
        frame.rects.push(UiRect {
            rect: Rect::new(rect.x + rect.w / 2.0, rect.y, rect.w / 2.0, rect.h),
            color: rgba(theme_def.to, 1.0),
        });
        if *name == theme.name {
            push_border(frame, rect, rgba(theme.ui_fg, 0.85), 2.0 * s);
        }
        push_text(
            frame,
            theme_def.label,
            rect.x + 2.0 * s,
            rect.bottom() + 4.0 * s,
            small,
            small * 1.25,
            if *name == theme.name {
                theme.ui_fg
            } else {
                theme.ui_dim
            },
            *name == theme.name,
            rect.w,
            false,
        );
        frame.hits.push(Hit {
            rect,
            action: Action::Theme(index),
        });
    }
    y += rows as f32 * (swatch_h + 24.0 * s) + 8.0 * s;

    push_text(
        frame,
        "字号",
        panel.x + pad,
        y,
        ui_size,
        ui_size * 1.25,
        theme.ui_dim,
        false,
        80.0 * s,
        false,
    );
    let minus = Rect::new(panel.x + pad + 64.0 * s, y - 5.0 * s, 30.0 * s, 26.0 * s);
    let plus = Rect::new(minus.right() + 56.0 * s, y - 5.0 * s, 30.0 * s, 26.0 * s);
    for (rect, label, action) in [
        (minus, "-", Action::FontDelta(-1)),
        (plus, "+", Action::FontDelta(1)),
    ] {
        frame.rects.push(UiRect {
            rect,
            color: theme.inactive_tab,
        });
        push_text(
            frame,
            label,
            rect.x + 10.0 * s,
            center_y(rect, 15.0 * s),
            15.0 * s,
            18.0 * s,
            theme.ui_fg,
            false,
            rect.w,
            false,
        );
        frame.hits.push(Hit { rect, action });
    }
    let value = format!("{:.0}", input.font_size);
    push_text(
        frame,
        &value,
        minus.right() + 20.0 * s,
        y,
        ui_size,
        ui_size * 1.25,
        theme.ui_fg,
        true,
        30.0 * s,
        false,
    );
    y += 42.0 * s;

    push_text(
        frame,
        "默认 Shell",
        panel.x + pad,
        y,
        ui_size,
        ui_size * 1.25,
        theme.ui_dim,
        false,
        panel.w,
        false,
    );
    y += 22.0 * s;
    for (index, profile) in input.profiles.iter().enumerate() {
        if y + 26.0 * s > panel.bottom() - 12.0 * s {
            break;
        }
        let rect = Rect::new(panel.x + pad, y, inner_w, 24.0 * s);
        let active = profile.id == input.profile_id;
        frame.rects.push(UiRect {
            rect,
            color: if active {
                rgba(
                    (theme.active_tab.0, theme.active_tab.1, theme.active_tab.2),
                    theme.active_tab.3,
                )
            } else {
                theme.inactive_tab
            },
        });
        push_text(
            frame,
            &format!("{}  ·  {}", profile.name, profile.program.display()),
            rect.x + 10.0 * s,
            center_y(rect, small),
            small,
            small * 1.25,
            if active { theme.ui_fg } else { theme.ui_dim },
            active,
            rect.w - 20.0 * s,
            false,
        );
        frame.hits.push(Hit {
            rect,
            action: Action::Profile(index),
        });
        y += 28.0 * s;
    }
}

fn push_text(
    frame: &mut UiFrame,
    text: &str,
    x: f32,
    y: f32,
    size: f32,
    line_height: f32,
    color: Rgb,
    bold: bool,
    max_width: f32,
    monospace: bool,
) {
    frame.texts.push(UiText {
        text: text.to_string(),
        x,
        y,
        size,
        line_height,
        color,
        bold,
        max_width,
        monospace,
    });
}

fn push_border(frame: &mut UiFrame, rect: Rect, color: Rgba, thickness: f32) {
    frame.rects.push(UiRect {
        rect: Rect::new(rect.x, rect.y, rect.w, thickness),
        color,
    });
    frame.rects.push(UiRect {
        rect: Rect::new(rect.x, rect.bottom() - thickness, rect.w, thickness),
        color,
    });
    frame.rects.push(UiRect {
        rect: Rect::new(rect.x, rect.y, thickness, rect.h),
        color,
    });
    frame.rects.push(UiRect {
        rect: Rect::new(rect.right() - thickness, rect.y, thickness, rect.h),
        color,
    });
}

fn center_y(rect: Rect, line_height: f32) -> f32 {
    rect.y + (rect.h - line_height) / 2.0
}

fn text_width(text: &str, size: f32) -> f32 {
    text.chars()
        .map(|ch| if ch.is_ascii() { 0.60 } else { 1.0 })
        .sum::<f32>()
        * size
}

fn rgba(rgb: Rgb, alpha: f32) -> Rgba {
    Rgba(rgb.0, rgb.1, rgb.2, alpha)
}
