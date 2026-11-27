use std::ffi::c_void;
use std::num::NonZeroU32;
use std::ptr::NonNull;
use std::sync::Arc;

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawDisplayHandle,
    RawWindowHandle, WindowHandle, XcbDisplayHandle, XcbWindowHandle,
};
use trame::desk::{Desk, Grids};
use trame::geometry::{Point, Rect};
use trame::render::{Frame, Gpu, Renderer, Scene, WindowSurface};
use trame::text::{DEFAULT_LINE_HEIGHT, TextSystem};
use trame::theme::Rgba;
use trame::ui::terminal::{ScreenCopy, TerminalPaint, draw_terminal};
use trame::workspace::{PaneId, PaneLayout};

const GAP: f32 = 4.0;
const PADDING: f32 = 6.0;
const ATLAS_ATTEMPTS: usize = 2;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Native {
    window: u32,
    connection: *mut c_void,
    screen: i32,
}

unsafe impl Send for Native {}
unsafe impl Sync for Native {}

unsafe extern "C" {
    fn trame_embed_pane(out: *mut Native) -> bool;
    fn trame_place_pane(x: i32, y: i32, width: i32, height: i32);
    fn trame_show_pane(visible: bool);
}

impl HasWindowHandle for Native {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let id = NonZeroU32::new(self.window).ok_or(HandleError::Unavailable)?;
        let raw = RawWindowHandle::Xcb(XcbWindowHandle::new(id));
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

impl HasDisplayHandle for Native {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        let display = XcbDisplayHandle::new(NonNull::new(self.connection), self.screen);
        Ok(unsafe { DisplayHandle::borrow_raw(RawDisplayHandle::Xcb(display)) })
    }
}

pub struct Canvas {
    native: Arc<Native>,
    gpu: Gpu,
    surface: WindowSurface,
    renderer: Renderer,
    text: TextSystem,
    scene: Scene,
    size: (u32, u32),
    ratio: f32,
}

impl Canvas {
    pub fn open(font_px: f32, size: (u32, u32)) -> Result<Self, String> {
        let mut native = Native {
            window: 0,
            connection: std::ptr::null_mut(),
            screen: 0,
        };
        if !unsafe { trame_embed_pane(&mut native) } {
            return Err(String::from("the native pane could not be created"));
        }
        let native = Arc::new(native);
        let mut text = TextSystem::new(font_px, DEFAULT_LINE_HEIGHT).map_err(|e| e.to_string())?;
        let (gpu, surface) = connect(&native, size)?;
        let renderer = Renderer::new(&gpu, surface.format(), text.atlas_mut());
        Ok(Self {
            native,
            gpu,
            surface,
            renderer,
            text,
            scene: Scene::new(size.0 as f32, size.1 as f32),
            size,
            ratio: 1.0,
        })
    }

    pub fn show(&self, visible: bool) {
        unsafe { trame_show_pane(visible) };
    }

    pub fn sync(&mut self, desk: &Desk) {
        let font = desk.preferences.font_pixels(self.ratio);
        self.text.set_terminal_font(font, DEFAULT_LINE_HEIGHT);
    }

    pub fn place(&mut self, (x, y, width, height): (i32, i32, i32, i32), ratio: f32) {
        self.ratio = ratio;
        unsafe { trame_place_pane(x, y, width, height) };
        let size = (
            (width as f32 * ratio).round().max(1.0) as u32,
            (height as f32 * ratio).round().max(1.0) as u32,
        );
        if size != self.size {
            self.size = size;
            self.surface.resize(size.0, size.1);
        }
    }

    pub fn grids(&self, desk: &Desk) -> Grids {
        let mut grids = Grids::default();
        let cell = self.text.cell_metrics();
        let Some(instance) = desk.workspace.active_instance() else {
            return grids;
        };
        for (id, rect) in self.layout(desk) {
            let Some(pane) = instance.panes.get(&id) else {
                continue;
            };
            let inner = rect.inset(PADDING);
            let rows = (inner.height / cell.height).floor().max(1.0) as usize;
            let cols = (inner.width / cell.width).floor().max(1.0) as usize;
            grids.add_pane(&pane.tabs, pane.active_tab(), (rows, cols));
        }
        grids
    }

    pub fn paint(&mut self, desk: &Desk) {
        let theme = &desk.theme;
        let panes = self.layout(desk);
        let active = desk.workspace.active_instance().map(|i| i.active_pane);
        for _ in 0..ATLAS_ATTEMPTS {
            self.scene.reset(self.size.0 as f32, self.size.1 as f32);
            for (id, rect) in &panes {
                self.scene.push_clip(*rect);
                self.scene.fill(*rect, theme.terminal, 0.0);
                if let Some(sid) = desk
                    .workspace
                    .active_instance()
                    .and_then(|i| i.panes.get(id))
                    .and_then(|pane| pane.active_tab())
                    && let Some(session) = desk.sessions.get(sid)
                {
                    let copy = ScreenCopy::of(session.terminal().screen(), 0.0).with_session(sid.0);
                    let paint = TerminalPaint {
                        screen: &copy,
                        origin: Point::new(rect.x + PADDING, rect.y + PADDING),
                        focused: Some(*id) == active,
                        scroll: 0.0,
                        selected: &|row, col| copy.is_selected(row, col),
                        links: &[],
                    };
                    draw_terminal(&mut self.scene, &mut self.text, theme, &paint);
                }
                self.scene.pop_clip();
            }
            if !self.text.end_frame() {
                break;
            }
        }
        self.present(theme.border);
    }

    fn layout(&self, desk: &Desk) -> Vec<(PaneId, Rect)> {
        let Some(instance) = desk.workspace.active_instance() else {
            return Vec::new();
        };
        let area = Rect::new(0.0, 0.0, self.size.0 as f32, self.size.1 as f32);
        PaneLayout::compute(&instance.root, area, GAP).panes
    }

    fn present(&mut self, clear: Rgba) {
        let native = self.native.clone();
        let Frame::Ready(texture) = self
            .surface
            .acquire(&self.gpu, |instance| instance.create_surface(native.clone()))
        else {
            return;
        };
        self.renderer.sync_atlas(&self.gpu, self.text.atlas_mut());
        let view = texture.texture.create_view(&Default::default());
        self.renderer.render(&self.gpu, &view, &self.scene, clear);
        self.gpu.queue.present(texture);
    }
}

fn connect(native: &Arc<Native>, size: (u32, u32)) -> Result<(Gpu, WindowSurface), String> {
    let mut last = String::new();
    for software in [false, true] {
        let mut descriptor =
            wgpu::InstanceDescriptor::new_with_display_handle(Box::new(*native.as_ref()));
        descriptor.backends = wgpu::Backends::VULKAN;
        let instance = wgpu::Instance::new(descriptor);
        let surface = instance
            .create_surface(native.clone())
            .map_err(|e| e.to_string())?;
        let gpu = match Gpu::new_with(instance, Some(&surface), software, Arc::new(|| {})) {
            Ok(gpu) => gpu,
            Err(error) => {
                last = error.to_string();
                continue;
            }
        };
        match WindowSurface::new(&gpu, surface, size.0, size.1) {
            Some(surface) => return Ok((gpu, surface)),
            None => last = String::from("the graphics card cannot draw into the pane"),
        }
    }
    Err(last)
}
