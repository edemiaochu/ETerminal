use std::sync::Arc;

use glyphon::{
    Attrs, Buffer, Cache, Color as TextColor, ColorMode, Family, FontSystem, Metrics, Resolution,
    Shaping, SwashCache, TextArea, TextAtlas, TextBounds, TextRenderer, Viewport, Weight, Wrap,
};
use vt100::{Color as TermColor, Screen};
use wgpu::{
    BufferDescriptor, BufferUsages, ColorTargetState, ColorWrites, CommandEncoderDescriptor,
    CompositeAlphaMode, Device, DeviceDescriptor, FragmentState, Instance, InstanceDescriptor,
    LoadOp, MultisampleState, Operations, PipelineCompilationOptions, PowerPreference, PresentMode,
    PrimitiveState, Queue, RenderPassColorAttachment, RenderPassDescriptor, RenderPipeline,
    RenderPipelineDescriptor, RequestAdapterOptions, ShaderModuleDescriptor, ShaderSource, StoreOp,
    Surface, SurfaceColorSpace, SurfaceConfiguration, TextureFormat, TextureUsages,
    TextureViewDescriptor, VertexBufferLayout, VertexState, VertexStepMode,
};
use winit::{dpi::PhysicalSize, event_loop::ActiveEventLoop, window::Window};

use crate::session::Selection;
use crate::theme::{Rgb, Rgba, Theme};
use crate::ui::UiFrame;

const RECT_ATTRS: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![
    0 => Float32x2,
    1 => Float32x4,
];

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct RectVertex {
    pos: [f32; 2],
    color: [f32; 4],
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct GridKey {
    rows: u16,
    cols: u16,
    font_bits: u32,
}

pub struct Renderer {
    instance: Instance,
    device: Device,
    queue: Queue,
    surface: Surface<'static>,
    config: SurfaceConfiguration,
    rect_pipeline: RenderPipeline,

    font_system: FontSystem,
    swash_cache: SwashCache,
    viewport: Viewport,
    atlas: TextAtlas,
    text_renderer: TextRenderer,
    row_buffers: Vec<Buffer>,
    grid: Option<GridKey>,

    pub cell_w: f32,
    pub cell_h: f32,
    pub font_px: f32,
    pub line_px: f32,

    // Window last so the surface drops first.
    window: Arc<Window>,
}

pub struct RenderView<'a> {
    pub theme: &'a Theme,
    pub ui: &'a UiFrame,
    pub screen: Option<&'a Screen>,
    pub selection: Option<Selection>,
    pub search: &'a [(u16, u16, u16, bool)],
    pub cursor: Option<(u16, u16)>,
    pub preedit: Option<(&'a str, (u16, u16))>,
    pub scroll: (usize, usize),
    pub focused: bool,
}

impl Renderer {
    pub async fn new(
        window: Arc<Window>,
        event_loop: &ActiveEventLoop,
        scale: f32,
        font_size: f32,
    ) -> Self {
        let physical_size = window.inner_size();
        let instance = Instance::new(InstanceDescriptor::new_with_display_handle(Box::new(
            event_loop.owned_display_handle(),
        )));
        let adapter = instance
            .request_adapter(&RequestAdapterOptions {
                power_preference: PowerPreference::LowPower,
                ..Default::default()
            })
            .await
            .expect("no wgpu adapter");
        let (device, queue) = adapter
            .request_device(&DeviceDescriptor::default())
            .await
            .expect("no wgpu device");

        let surface = instance.create_surface(window.clone()).expect("surface");
        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| *f == TextureFormat::Bgra8Unorm)
            .or_else(|| {
                caps.formats
                    .iter()
                    .copied()
                    .find(|f| *f == TextureFormat::Rgba8Unorm)
            })
            .unwrap_or(caps.formats[0]);

        let config = SurfaceConfiguration {
            usage: TextureUsages::RENDER_ATTACHMENT,
            format,
            width: physical_size.width.max(1),
            height: physical_size.height.max(1),
            present_mode: PresentMode::Fifo,
            alpha_mode: CompositeAlphaMode::Opaque,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
            color_space: SurfaceColorSpace::Auto,
        };
        surface.configure(&device, &config);

        let rect_pipeline = build_rect_pipeline(&device, format);

        let mut font_system = FontSystem::new();
        #[cfg(target_os = "macos")]
        {
            // Apple Terminal ships SF Mono privately; load it at runtime so the
            // terminal matches Terminal.app without bundling Apple fonts.
            // Terminal ships its own "SF Mono Terminal" face; its box-drawing
            // and block glyphs fill the cell, unlike the normal SF Mono cuts.
            let path = "/System/Applications/Utilities/Terminal.app/Contents/Resources/Fonts/SFMono-Terminal.ttf";
            if std::path::Path::new(path).exists() {
                let _ = font_system.db_mut().load_font_file(path);
            }
            font_system
                .db_mut()
                .set_monospace_family("SF Mono Terminal");
        }
        let swash_cache = SwashCache::new();
        let cache = Cache::new(&device);
        let viewport = Viewport::new(&device, &cache);
        let mut atlas = TextAtlas::with_color_mode(&device, &queue, &cache, format, ColorMode::Web);
        let text_renderer =
            TextRenderer::new(&mut atlas, &device, MultisampleState::default(), None);

        let font_px = font_size * scale;
        let line_px = (font_size * 1.25 * scale).max(font_px);
        let cell_w = measure_cell(&mut font_system, font_px, line_px);

        Self {
            instance,
            device,
            queue,
            surface,
            config,
            rect_pipeline,
            font_system,
            swash_cache,
            viewport,
            atlas,
            text_renderer,
            row_buffers: Vec::new(),
            grid: None,
            cell_w,
            cell_h: line_px,
            font_px,
            line_px,
            window,
        }
    }

    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        if size.width == 0 || size.height == 0 {
            return;
        }
        self.config.width = size.width;
        self.config.height = size.height;
        self.surface.configure(&self.device, &self.config);
    }

    pub fn set_font_metrics(&mut self, scale: f32, font_size: f32) {
        let font_px = font_size * scale;
        let line_px = (font_size * 1.25 * scale).max(font_px);
        if (font_px - self.font_px).abs() < 0.01 {
            return;
        }
        self.font_px = font_px;
        self.line_px = line_px;
        self.cell_w = measure_cell(&mut self.font_system, font_px, line_px);
        self.cell_h = line_px;
        self.grid = None;
    }

    pub fn render(&mut self, view: RenderView<'_>) {
        self.ensure_grid(view.ui.rows, view.ui.cols);

        let Renderer {
            instance,
            device,
            queue,
            surface,
            config,
            rect_pipeline,
            font_system,
            swash_cache,
            viewport,
            atlas,
            text_renderer,
            row_buffers,
            cell_w,
            cell_h,
            font_px,
            line_px,
            window,
            ..
        } = self;

        let theme = view.theme;
        let ui = view.ui;

        let frame = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => frame,
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                // Do not spin at full speed while hidden or minimized, and do
                // not rebuild the glyph atlas for a frame nobody will see.
                std::thread::sleep(std::time::Duration::from_millis(120));
                window.request_redraw();
                return;
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Suboptimal(_) => {
                surface.configure(device, config);
                window.request_redraw();
                return;
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                *surface = instance.create_surface(window.clone()).expect("surface");
                surface.configure(device, config);
                window.request_redraw();
                return;
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                eprintln!("surface validation error");
                return;
            }
        };

        let screen_w = config.width as f32;
        let screen_h = config.height as f32;
        let mut vertices: Vec<RectVertex> = Vec::new();

        for rect in &ui.rects {
            push_rect(
                &mut vertices,
                rect.rect.x,
                rect.rect.y,
                rect.rect.w,
                rect.rect.h,
                rect.color,
                screen_w,
                screen_h,
            );
        }

        let term_origin_x = ui.terminal.x + ui.term_pad;
        let term_origin_y = ui.terminal.y + ui.term_pad;

        if let Some(screen) = view.screen.filter(|_| ui.terminal_visible) {
            collect_cell_background(
                screen,
                theme,
                term_origin_x,
                term_origin_y,
                *cell_w,
                *cell_h,
                screen_w,
                screen_h,
                &mut vertices,
            );

            if let Some(selection) = view.selection {
                let (start, end) = selection.normalized();
                for row in start.row..=end.row {
                    if row >= ui.rows {
                        break;
                    }
                    let first = if row == start.row { start.col } else { 0 };
                    let last = if row == end.row {
                        end.col.min(ui.cols.saturating_sub(1))
                    } else {
                        ui.cols.saturating_sub(1)
                    };
                    if last < first {
                        continue;
                    }
                    push_rect(
                        &mut vertices,
                        term_origin_x + first as f32 * *cell_w,
                        term_origin_y + row as f32 * *cell_h,
                        (last - first + 1) as f32 * *cell_w,
                        *cell_h,
                        theme.selection,
                        screen_w,
                        screen_h,
                    );
                }
            }

            for (row, start_col, end_col, current) in view.search {
                if *row >= ui.rows {
                    continue;
                }
                let color = if *current {
                    theme.search_current
                } else {
                    theme.search_hit
                };
                let start = (*start_col).min(ui.cols);
                let end = (*end_col).min(ui.cols);
                if end > start {
                    push_rect(
                        &mut vertices,
                        term_origin_x + start as f32 * *cell_w,
                        term_origin_y + *row as f32 * *cell_h,
                        (end - start) as f32 * *cell_w,
                        *cell_h,
                        color,
                        screen_w,
                        screen_h,
                    );
                }
            }

            // Cursor outline so glyphs stay readable.
            if view.focused {
                if let Some((row, col)) = view.cursor {
                    if row < ui.rows && col < ui.cols {
                        let x = term_origin_x + col as f32 * *cell_w;
                        let y = term_origin_y + row as f32 * *cell_h;
                        let thickness = (1.5 * (*cell_h / *line_px).max(1.0)).max(1.0);
                        let cursor = theme.cursor;
                        for rect in [
                            (x, y, *cell_w, thickness),
                            (x, y + *cell_h - thickness, *cell_w, thickness),
                            (x, y, thickness, *cell_h),
                            (x + *cell_w - thickness, y, thickness, *cell_h),
                        ] {
                            push_rect(
                                &mut vertices,
                                rect.0,
                                rect.1,
                                rect.2,
                                rect.3,
                                Rgba(cursor.0, cursor.1, cursor.2, 1.0),
                                screen_w,
                                screen_h,
                            );
                        }
                    }
                }
            }

            // Scrollbar.
            let (offset, total) = view.scroll;
            if total > 0 {
                let track_x = ui.terminal.right() - 7.0 * (screen_w / 1100.0).max(1.0);
                let track_y = ui.terminal.y + ui.term_pad;
                let track_h = (ui.terminal.h - ui.term_pad * 2.0).max(1.0);
                let visible = ui.rows as f32;
                let full = total as f32 + visible;
                let thumb_h = (track_h * visible / full).max(12.0);
                let travel = (track_h - thumb_h).max(0.0);
                let ratio = if total == 0 {
                    0.0
                } else {
                    offset as f32 / total as f32
                };
                let thumb_y = track_y + travel * ratio;
                push_rect(
                    &mut vertices,
                    track_x,
                    track_y,
                    4.0,
                    track_h,
                    Rgba(255, 255, 255, 0.04),
                    screen_w,
                    screen_h,
                );
                push_rect(
                    &mut vertices,
                    track_x,
                    thumb_y,
                    4.0,
                    thumb_h,
                    Rgba(theme.ui_fg.0, theme.ui_fg.1, theme.ui_fg.2, 0.28),
                    screen_w,
                    screen_h,
                );
            }
        }

        // Preedit underline.
        if let Some((_, (row, col))) = view.preedit {
            if row < ui.rows && col < ui.cols {
                push_rect(
                    &mut vertices,
                    term_origin_x + col as f32 * *cell_w,
                    term_origin_y + (row + 1) as f32 * *cell_h - 2.0,
                    *cell_w,
                    2.0,
                    Rgba(theme.accent.0, theme.accent.1, theme.accent.2, 0.8),
                    screen_w,
                    screen_h,
                );
            }
        }

        let mut text_areas_owned_buffers: Vec<Buffer> = Vec::new();
        if let Some(screen) = view.screen.filter(|_| ui.terminal_visible) {
            update_row_buffers(screen, row_buffers, font_system, theme);
        }

        for text in &ui.texts {
            let mut buffer = Buffer::new(font_system, Metrics::new(text.size, text.line_height));
            buffer.set_wrap(Wrap::None);
            buffer.set_size(Some(text.max_width.max(1.0)), Some(text.line_height * 1.8));
            let family = if text.monospace {
                Family::Monospace
            } else {
                Family::SansSerif
            };
            let attrs = Attrs::new().family(family).weight(if text.bold {
                Weight::BOLD
            } else {
                Weight::NORMAL
            });
            buffer.set_text(&text.text, &attrs, Shaping::Advanced, None);
            buffer.shape_until_scroll(font_system, false);
            text_areas_owned_buffers.push(buffer);
        }

        let mut preedit_buffer = None;
        if let Some((text, (row, col))) = view.preedit {
            if !text.is_empty() {
                let mut buffer = Buffer::new(font_system, Metrics::new(*font_px, *line_px));
                buffer.set_wrap(Wrap::None);
                buffer.set_size(
                    Some(*cell_w * text.chars().count() as f32 + 8.0),
                    Some(*line_px),
                );
                buffer.set_text(
                    text,
                    &Attrs::new().family(Family::Monospace),
                    Shaping::Advanced,
                    None,
                );
                buffer.shape_until_scroll(font_system, false);
                preedit_buffer = Some((buffer, row, col));
            }
        }

        let mut areas: Vec<TextArea<'_>> = Vec::new();
        if ui.terminal_visible {
            for (row, buffer) in row_buffers.iter().enumerate() {
                if row >= ui.rows as usize {
                    break;
                }
                let top = term_origin_y + row as f32 * *cell_h;
                areas.push(TextArea {
                    buffer,
                    left: term_origin_x,
                    top,
                    scale: 1.0,
                    bounds: TextBounds {
                        left: term_origin_x as i32,
                        top: top as i32,
                        right: (term_origin_x + ui.cols as f32 * *cell_w).ceil() as i32,
                        bottom: (top + *cell_h).ceil() as i32,
                    },
                    default_color: TextColor::rgb(theme.fg.0, theme.fg.1, theme.fg.2),
                    custom_glyphs: &[],
                });
            }
        }

        for (text, buffer) in ui.texts.iter().zip(text_areas_owned_buffers.iter()) {
            areas.push(TextArea {
                buffer,
                left: text.x,
                top: text.y,
                scale: 1.0,
                bounds: TextBounds {
                    left: text.x as i32,
                    top: text.y as i32,
                    right: (text.x + text.max_width).ceil() as i32,
                    bottom: (text.y + text.line_height * 1.8).ceil() as i32,
                },
                default_color: TextColor::rgb(text.color.0, text.color.1, text.color.2),
                custom_glyphs: &[],
            });
        }

        if let Some((buffer, row, col)) = preedit_buffer.as_ref() {
            let x = term_origin_x + *col as f32 * *cell_w;
            let y = term_origin_y + *row as f32 * *cell_h;
            areas.push(TextArea {
                buffer,
                left: x,
                top: y,
                scale: 1.0,
                bounds: TextBounds {
                    left: x as i32,
                    top: y as i32,
                    right: (x + *cell_w * 32.0).ceil() as i32,
                    bottom: (y + *line_px).ceil() as i32,
                },
                default_color: TextColor::rgb(theme.fg.0, theme.fg.1, theme.fg.2),
                custom_glyphs: &[],
            });
        }

        viewport.update(
            queue,
            Resolution {
                width: config.width,
                height: config.height,
            },
        );
        if let Err(error) = text_renderer.prepare(
            device,
            queue,
            font_system,
            atlas,
            viewport,
            areas,
            swash_cache,
        ) {
            eprintln!("glyphon prepare failed: {error}");
            return;
        }

        let view = frame.texture.create_view(&TextureViewDescriptor::default());
        let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: None });
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("terminal"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(wgpu::Color {
                            r: theme.base.0 as f64 / 255.0,
                            g: theme.base.1 as f64 / 255.0,
                            b: theme.base.2 as f64 / 255.0,
                            a: 1.0,
                        }),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            if !vertices.is_empty() {
                let bytes = bytemuck::cast_slice(&vertices);
                let vbuf = device.create_buffer(&BufferDescriptor {
                    label: Some("rects"),
                    size: bytes.len() as u64,
                    usage: BufferUsages::VERTEX,
                    mapped_at_creation: true,
                });
                vbuf.slice(..)
                    .get_mapped_range_mut()
                    .expect("map rect vertex buffer")
                    .copy_from_slice(bytes);
                vbuf.unmap();
                pass.set_pipeline(rect_pipeline);
                pass.set_vertex_buffer(0, vbuf.slice(..));
                pass.draw(0..vertices.len() as u32, 0..1);
            }

            if let Err(error) = text_renderer.render(atlas, viewport, &mut pass) {
                eprintln!("glyphon render failed: {error}");
            }
        }

        queue.submit(Some(encoder.finish()));
        queue.present(frame);
        atlas.trim();
    }

    fn ensure_grid(&mut self, rows: u16, cols: u16) {
        let key = GridKey {
            rows,
            cols,
            font_bits: self.font_px.to_bits(),
        };
        if self.grid == Some(key) && self.row_buffers.len() == rows as usize {
            return;
        }
        self.row_buffers = make_row_buffers(
            &mut self.font_system,
            rows,
            cols,
            self.font_px,
            self.line_px,
            self.cell_w,
        );
        self.grid = Some(key);
    }
}

fn build_rect_pipeline(device: &Device, format: TextureFormat) -> RenderPipeline {
    let shader = device.create_shader_module(ShaderModuleDescriptor {
        label: Some("rect shader"),
        source: ShaderSource::Wgsl(include_str!("rect.wgsl").into()),
    });
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("rect pipeline"),
        layout: None,
        vertex: VertexState {
            module: &shader,
            entry_point: Some("vs"),
            compilation_options: PipelineCompilationOptions::default(),
            buffers: &[Some(VertexBufferLayout {
                array_stride: std::mem::size_of::<RectVertex>() as u64,
                step_mode: VertexStepMode::Vertex,
                attributes: &RECT_ATTRS,
            })],
        },
        primitive: PrimitiveState::default(),
        depth_stencil: None,
        multisample: MultisampleState::default(),
        fragment: Some(FragmentState {
            module: &shader,
            entry_point: Some("fs"),
            compilation_options: PipelineCompilationOptions::default(),
            targets: &[Some(ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn measure_cell(font_system: &mut FontSystem, font_px: f32, line_px: f32) -> f32 {
    let mut probe = Buffer::new(font_system, Metrics::new(font_px, line_px));
    probe.set_size(Some(10_000.0), Some(line_px));
    probe.set_text(
        "0000000000",
        &Attrs::new().family(Family::Monospace),
        Shaping::Advanced,
        None,
    );
    probe.shape_until_scroll(font_system, false);
    let mut width: f32 = 0.0;
    for run in probe.layout_runs() {
        for glyph in run.glyphs {
            width = width.max(glyph.x + glyph.w);
        }
    }
    (width / 10.0).max(1.0)
}

fn make_row_buffers(
    font_system: &mut FontSystem,
    rows: u16,
    cols: u16,
    font_px: f32,
    line_px: f32,
    cell_w: f32,
) -> Vec<Buffer> {
    (0..rows)
        .map(|_| {
            let mut buffer = Buffer::new(font_system, Metrics::new(font_px, line_px));
            buffer.set_wrap(Wrap::None);
            buffer.set_size(Some(cols as f32 * cell_w + 4.0), Some(line_px));
            buffer
        })
        .collect()
}

fn update_row_buffers(
    screen: &Screen,
    buffers: &mut [Buffer],
    font_system: &mut FontSystem,
    theme: &Theme,
) {
    let (rows, cols) = screen.size();
    let default_attrs = Attrs::new().family(Family::Monospace);

    for row in 0..rows.get() {
        let Some(buffer) = buffers.get_mut(row as usize) else {
            continue;
        };
        let mut spans: Vec<(String, Attrs<'_>)> = Vec::new();
        let mut last_key: Option<(Rgb, bool, bool)> = None;

        for col in 0..cols.get() {
            let Some(cell) = screen.cell(row, col) else {
                continue;
            };
            if cell.is_wide_continuation() {
                continue;
            }
            let text = if cell.contents().is_empty() || block_mask(cell.contents()).is_some() {
                " "
            } else {
                cell.contents()
            };
            let (fg, _) = resolve_colors(cell, theme);
            let bold = cell.bold();
            let italic = cell.italic();
            let key = (fg, bold, italic);
            if last_key != Some(key) {
                let attrs = Attrs::new()
                    .family(Family::Monospace)
                    .color(TextColor::rgb(fg.0, fg.1, fg.2))
                    .weight(if bold { Weight::BOLD } else { Weight::NORMAL })
                    .style(if italic {
                        glyphon::Style::Italic
                    } else {
                        glyphon::Style::Normal
                    });
                spans.push((String::new(), attrs));
                last_key = Some(key);
            }
            if let Some((text_out, _)) = spans.last_mut() {
                text_out.push_str(text);
            }
        }

        if let Some((text, _)) = spans.last_mut() {
            let trimmed = text.trim_end_matches(' ').len();
            text.truncate(trimmed);
            if text.is_empty() {
                spans.pop();
            }
        }

        if spans.is_empty() {
            buffer.set_text(" ", &default_attrs, Shaping::Advanced, None);
        } else {
            buffer.set_rich_text(
                spans
                    .iter()
                    .map(|(text, attrs)| (text.as_str(), attrs.clone())),
                &default_attrs,
                Shaping::Advanced,
                None,
            );
        }
        buffer.shape_until_scroll(font_system, false);
    }
}

/// Quadrant mask for terminal block elements, ordered TL, TR, BL, BR.
fn block_mask(text: &str) -> Option<[bool; 4]> {
    let ch = text.chars().next()?;
    let mask = match ch {
        '\u{2588}' => [true, true, true, true],    // full
        '\u{2580}' => [true, true, false, false],  // upper half
        '\u{2584}' => [false, false, true, true],  // lower half
        '\u{258C}' => [true, false, true, false],  // left half
        '\u{2590}' => [false, true, false, true],  // right half
        '\u{2596}' => [false, false, true, false], // lower left
        '\u{2597}' => [false, false, false, true], // lower right
        '\u{2598}' => [true, false, false, false], // upper left
        '\u{2599}' => [true, false, true, true],   // upper left + lower both
        '\u{259A}' => [true, false, false, true],  // upper left + lower right
        '\u{259B}' => [true, true, true, false],   // upper both + lower left
        '\u{259C}' => [true, true, false, true],   // upper both + lower right
        '\u{259D}' => [false, true, false, false], // upper right
        '\u{259E}' => [false, true, true, false],  // upper right + lower left
        '\u{259F}' => [false, true, true, true],   // upper right + lower both
        _ => return None,
    };
    Some(mask)
}

fn collect_cell_background(
    screen: &Screen,
    theme: &Theme,
    origin_x: f32,
    origin_y: f32,
    cell_w: f32,
    cell_h: f32,
    screen_w: f32,
    screen_h: f32,
    vertices: &mut Vec<RectVertex>,
) {
    let (rows, cols) = screen.size();
    for row in 0..rows.get() {
        let mut run: Option<(u16, Rgb)> = None;
        for col in 0..cols.get() {
            let Some(cell) = screen.cell(row, col) else {
                continue;
            };
            let (_, bg) = resolve_colors(cell, theme);
            match run {
                Some((_start, color)) if color == bg => {}
                Some((start, color)) => {
                    if color != theme.terminal_bg {
                        push_rect(
                            vertices,
                            origin_x + start as f32 * cell_w,
                            origin_y + row as f32 * cell_h,
                            (col - start) as f32 * cell_w,
                            cell_h,
                            Rgba(color.0, color.1, color.2, 1.0),
                            screen_w,
                            screen_h,
                        );
                    }
                    run = Some((col, bg));
                }
                None => run = Some((col, bg)),
            }
        }
        if let Some((start, color)) = run {
            if color != theme.terminal_bg {
                push_rect(
                    vertices,
                    origin_x + start as f32 * cell_w,
                    origin_y + row as f32 * cell_h,
                    (cols.get() - start) as f32 * cell_w,
                    cell_h,
                    Rgba(color.0, color.1, color.2, 1.0),
                    screen_w,
                    screen_h,
                );
            }
        }
    }

    // Blocks and underlines must be drawn after all cell backgrounds,
    // otherwise a background run can paint over a full-block glyph.
    for row in 0..rows.get() {
        for col in 0..cols.get() {
            let Some(cell) = screen.cell(row, col) else {
                continue;
            };
            let (fg, _) = resolve_colors(cell, theme);
            if let Some(mask) = block_mask(cell.contents()) {
                let x = origin_x + col as f32 * cell_w;
                let y = origin_y + row as f32 * cell_h;
                let half_w = cell_w / 2.0;
                let half_h = cell_h / 2.0;
                let quadrants = [
                    (x, y),
                    (x + half_w, y),
                    (x, y + half_h),
                    (x + half_w, y + half_h),
                ];
                for (index, (qx, qy)) in quadrants.iter().enumerate() {
                    if mask[index] {
                        push_rect(
                            vertices,
                            *qx,
                            *qy,
                            half_w,
                            half_h,
                            Rgba(fg.0, fg.1, fg.2, 1.0),
                            screen_w,
                            screen_h,
                        );
                    }
                }
            }
            if cell.underline() {
                push_rect(
                    vertices,
                    origin_x + col as f32 * cell_w,
                    origin_y + (row + 1) as f32 * cell_h - 2.0,
                    cell_w,
                    1.5,
                    Rgba(fg.0, fg.1, fg.2, 0.9),
                    screen_w,
                    screen_h,
                );
            }
        }
    }
}

fn resolve_colors(cell: &vt100::Cell, theme: &Theme) -> (Rgb, Rgb) {
    let mut fg = match cell.fgcolor() {
        TermColor::Default => theme.fg,
        TermColor::Idx(index) if index < 16 => theme.fg_palette[index as usize],
        TermColor::Idx(index) => palette(theme, index),
        TermColor::Rgb(r, g, b) => (r, g, b),
    };
    let mut bg = match cell.bgcolor() {
        TermColor::Default => theme.terminal_bg,
        TermColor::Idx(index) => palette(theme, index),
        TermColor::Rgb(r, g, b) => (r, g, b),
    };
    if cell.inverse() {
        std::mem::swap(&mut fg, &mut bg);
    }
    (fg, bg)
}

fn palette(theme: &Theme, index: u8) -> Rgb {
    // xterm's 256-color cube uses these non-linear levels, not multiples of 51.
    const CUBE: [u8; 6] = [0, 95, 135, 175, 215, 255];
    if index < 16 {
        theme.palette[index as usize]
    } else if index < 232 {
        let n = (index - 16) as usize;
        (CUBE[n / 36], CUBE[(n % 36) / 6], CUBE[n % 6])
    } else {
        let v = 8 + (index - 232) * 10;
        (v, v, v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xterm_256_color_cube_uses_standard_levels() {
        let theme = Theme::get(crate::theme::ThemeName::Aurora);
        assert_eq!(palette(&theme, 16), (0, 0, 0));
        assert_eq!(palette(&theme, 17), (0, 0, 95));
        assert_eq!(palette(&theme, 21), (0, 0, 255));
        assert_eq!(palette(&theme, 196), (255, 0, 0));
        assert_eq!(palette(&theme, 231), (255, 255, 255));
        assert_eq!(palette(&theme, 232), (8, 8, 8));
        assert_eq!(palette(&theme, 255), (238, 238, 238));
    }
}

fn push_rect(
    vertices: &mut Vec<RectVertex>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: Rgba,
    screen_w: f32,
    screen_h: f32,
) {
    if w <= 0.0 || h <= 0.0 || screen_w <= 0.0 || screen_h <= 0.0 {
        return;
    }
    let x0 = x / screen_w * 2.0 - 1.0;
    let x1 = (x + w) / screen_w * 2.0 - 1.0;
    let y0 = 1.0 - y / screen_h * 2.0;
    let y1 = 1.0 - (y + h) / screen_h * 2.0;
    let c = [
        color.0 as f32 / 255.0,
        color.1 as f32 / 255.0,
        color.2 as f32 / 255.0,
        color.3.clamp(0.0, 1.0),
    ];
    let v = |px: f32, py: f32| RectVertex {
        pos: [px, py],
        color: c,
    };
    vertices.extend_from_slice(&[
        v(x0, y0),
        v(x1, y0),
        v(x1, y1),
        v(x0, y0),
        v(x1, y1),
        v(x0, y1),
    ]);
}
