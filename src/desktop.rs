//! One transparent, per-pixel hit-tested Win32 surface. No GPU context or webview.
mod pacing;
mod transition;
use crate::ui::{
    self,
    automatic::{Action, Automatic, View},
};
use egui::{Event, Pos2, RawInput, Rect, ViewportId};
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
use std::{
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*,
        },
    },
    core::w,
};

// The single window receives activation synchronously, outside GetMessage.
thread_local! { static ACTIVE:std::cell::Cell<bool>=const {std::cell::Cell::new(false)}; }

unsafe extern "system" fn procedure(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: Windows passes the window and message arguments to this callback.
    unsafe {
        // Activation and minimize messages are sent synchronously, bypassing
        // the queued input loop. Wake it to re-evaluate the navigation deadline.
        if message == WM_ACTIVATE {
            ACTIVE.set((w & 0xffff) != WA_INACTIVE as usize);
        }
        if matches!(message, WM_ACTIVATE | WM_SIZE) {
            PostMessageW(hwnd, WM_NULL, 0, 0);
        }
        if message == WM_DESTROY {
            PostQuitMessage(0);
            return 0;
        }
        DefWindowProcW(hwnd, message, w, l)
    }
}

struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut [u8; 4],
    size: SIZE,
}
impl Surface {
    fn new(size: SIZE) -> Self {
        // SAFETY: top-down 32-bit DIB rows require no padding. Keep the bitmap selected
        // until Drop so the backing pointer stays valid.
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            assert!(!dc.is_null());
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: size.cx,
                    biHeight: -size.cy,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            assert!(!bitmap.is_null() && !bits.is_null());
            let old = SelectObject(dc, bitmap);
            Self {
                dc,
                bitmap,
                old,
                bits: bits.cast(),
                size,
            }
        }
    }
    fn buffer(&mut self) -> BufferMutRef<'_> {
        let (w, h) = (self.size.cx as usize, self.size.cy as usize);
        // SAFETY: one mutable borrow for the exact DIB allocation, never retained by the renderer.
        let pixels = unsafe { std::slice::from_raw_parts_mut(self.bits, w * h) };
        pixels.fill([0; 4]);
        BufferMutRef::new(pixels, w, h)
    }
    fn present(&self, hwnd: HWND, size: SIZE, dock: f32) {
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        // SAFETY: all pointers refer to live values throughout the synchronous copy.
        unsafe {
            let dst = POINT {
                x: ((GetSystemMetrics(SM_CXSCREEN) - size.cx) as f32 * (0.5 + 0.5 * dock)).round()
                    as i32,
                y: (GetSystemMetrics(SM_CYSCREEN) - size.cy) / 2,
            };
            UpdateLayeredWindow(
                hwnd,
                null_mut(),
                &dst,
                &size,
                self.dc,
                &POINT::default(),
                0,
                &blend,
                ULW_ALPHA,
            );
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: release only the two objects allocated above, in reverse order.
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

pub fn run() {
    // SAFETY: the window, DIB and event queue all live on this thread.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = GetModuleHandleW(null());
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            hIcon: LoadIconW(instance, std::ptr::without_provenance(1)),
            lpszClassName: w!("OrbitWindow"),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..Default::default()
        };
        assert_ne!(RegisterClassW(&class), 0);
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_APPWINDOW,
            class.lpszClassName,
            w!("Orbit"),
            WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        assert!(!hwnd.is_null());
        // Explorer and Alt+Tab can request different window icons. The
        // resource is shared and remains valid for the process lifetime.
        for (kind, metric) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
            let side = GetSystemMetrics(metric);
            let icon = LoadImageW(
                instance,
                std::ptr::without_provenance(1),
                IMAGE_ICON,
                side,
                side,
                LR_SHARED,
            );
            if !icon.is_null() {
                SendMessageW(hwnd, WM_SETICON, kind as usize, icon as isize);
            }
        }
        let ctx = egui::Context::default();
        let mut animations = 1i32;
        if SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&raw mut animations).cast(),
            0,
        ) != 0
            && animations == 0
        {
            ctx.global_style_mut(|s| s.animation_time = 0.);
        }
        ui::install_fonts(&ctx);
        let mut app = ui::Island::new(&ctx);
        let mut renderer = EguiSoftwareRender::new(ColorFieldOrder::Bgra).with_caching(false);
        let start = Instant::now();
        let mut input = RawInput::default();
        let mut message = MSG::default();
        let mut last_check = Instant::now();
        let mut next = Instant::now();
        let mut pacer = pacing::Pacer::new();
        let auto_enabled = !std::env::args().any(|s| s == "--no-auto");
        let mut automatic = Automatic::default();
        let mut first = true;
        let mut minimized = false;
        let mut restoring_until = start;
        let mut dimensions = None;
        let mut surface: Option<Surface> = None;
        let mut scale = 1.0;
        let mut surrogate = None;
        let mut transition: Option<transition::Transition> = None;
        loop {
            let logical = if app.managing { ui::SIZE } else { ui::OPEN };
            let screen = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let bounds = (screen, app.managing, GetDpiForSystem());
            if dimensions != Some(bounds) {
                scale = (bounds.2 as f32 / 96.)
                    .min((screen.1 as f32 - 56.) / logical.y)
                    .min(screen.0 as f32 / logical.x);
                let mut allocation = logical * scale;
                if transition.is_some()
                    && let Some(old) = surface.as_ref()
                {
                    allocation = allocation.max(egui::vec2(old.size.cx as f32, old.size.cy as f32));
                }
                surface = Some(Surface::new(SIZE {
                    cx: allocation.x.round() as i32,
                    cy: allocation.y.round() as i32,
                }));
                SetWindowPos(
                    hwnd,
                    if app.managing {
                        HWND_NOTOPMOST
                    } else {
                        HWND_TOPMOST
                    },
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
                dimensions = Some(bounds);
                input.events.push(Event::PointerGone);
                next = Instant::now();
            }
            let surface = surface
                .as_mut()
                .expect("surface created for current display");
            let now = Instant::now();
            let changed = if last_check.elapsed() >= Duration::from_secs(1) {
                last_check = now;
                app.tick()
            } else {
                false
            };
            let iconic = IsIconic(hwnd) != 0;
            if minimized && !iconic {
                // Shell activation can bounce during restore. Discard the
                // pre-minimize deadline and wait for a stable focus signal.
                restoring_until = now + Duration::from_millis(500);
                next = now;
            }
            minimized = iconic;
            let focused = ACTIVE.get();
            let view = app.auto_view(focused);
            let suspended =
                first || iconic || now < restoring_until || transition.is_some() || !auto_enabled;
            let action = if suspended {
                automatic.reset();
                None
            } else {
                // A layered window is transparent outside the animated contour.
                // Hit testing its bounding rectangle would trap the pointer.
                let mut cursor = POINT::default();
                let inside = GetCursorPos(&mut cursor) != 0 && WindowFromPoint(cursor) == hwnd;
                let interacting =
                    input.events.iter().any(|e| {
                        matches!(
                            e,
                            Event::Key { .. }
                                | Event::PointerButton { .. }
                                | Event::Paste(_)
                                | Event::Text(_)
                        )
                    }) || (inside && focused && GetAsyncKeyState(VK_LBUTTON as i32) < 0);
                automatic.step(start.elapsed(), view, inside, app.editing() || interacting)
            };
            // Resizing a layered window can produce synthetic pointer motion.
            // Never let these messages drive a second render between deadlines.
            if now >= next
                || (transition.is_none()
                    && (changed || !input.events.is_empty() || action.is_some()))
            {
                if let Some(a @ (Action::Expand | Action::Collapse)) = action {
                    app.navigate(a);
                }
                input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, logical));
                input.time = Some(start.elapsed().as_secs_f64());
                input
                    .viewports
                    .get_mut(&ViewportId::ROOT)
                    .unwrap()
                    .native_pixels_per_point = Some(scale);
                if transition.is_some() {
                    input.events.clear();
                    input.events.push(Event::PointerGone);
                }
                let mut out = ctx.run_ui(input.take(), |ui| app.update(ui));
                let root = &out.viewport_output[&ViewportId::ROOT];
                if root
                    .commands
                    .iter()
                    .any(|c| matches!(c, egui::ViewportCommand::Close))
                {
                    break;
                }
                let minimize = root
                    .commands
                    .iter()
                    .any(|c| matches!(c, egui::ViewportCommand::Minimized(true)));
                // Dock only after painting the manager so the transition has
                // a complete source frame. Manual navigation takes priority.
                if app.managing
                    && !app.editing()
                    && (action == Some(Action::Dock) || (minimize && auto_enabled))
                {
                    app.navigate(Action::Dock);
                }
                if matches!(view, View::Widget)
                    && matches!(app.auto_view(focused), View::Pill)
                    && action.is_none()
                {
                    automatic.manual_collapse();
                }
                let mut size = surface.size;
                let mut dock = if bounds.1 { 0. } else { 1. };
                if let Some(motion) = &transition {
                    let frame = motion.frame(&mut out.shapes, bounds.1, scale);
                    size.cx = (frame.size.x.round() as i32).min(surface.size.cx);
                    size.cy = (frame.size.y.round() as i32).min(surface.size.cy);
                    dock = frame.dock;
                    if frame.done {
                        transition = None;
                        if size.cx != surface.size.cx || size.cy != surface.size.cy {
                            dimensions = None;
                        }
                    }
                }
                if app.managing != bounds.1 && ctx.global_style().animation_time > 0. {
                    transition = Some(transition::Transition::new(out.shapes.clone(), scale));
                }
                let jobs = ctx.tessellate(out.shapes, out.pixels_per_point);
                renderer.render(
                    &mut surface.buffer(),
                    &jobs,
                    &out.textures_delta,
                    out.pixels_per_point,
                );
                if !iconic {
                    surface.present(hwnd, size, dock);
                }
                for command in out.platform_output.commands {
                    if let egui::OutputCommand::CopyText(text) = command {
                        let _ = clipboard_win::set_clipboard_string(&text);
                    }
                }
                if minimize && !auto_enabled {
                    ShowWindow(hwnd, SW_MINIMIZE);
                }
                if app.managing != bounds.1 {
                    continue;
                }
                if first {
                    ShowWindow(
                        hwnd,
                        if app.managing {
                            SW_SHOW
                        } else {
                            SW_SHOWNOACTIVATE
                        },
                    );
                    first = false;
                }
                next = now
                    + if transition.is_some() {
                        pacer.period
                    } else {
                        root.repaint_delay
                            .clamp(pacer.period, Duration::from_secs(60))
                    };
            }
            let deadline = automatic
                .remaining(start.elapsed())
                .unwrap_or(Duration::MAX);
            let delay = next.saturating_duration_since(Instant::now()).min(deadline);
            pacer.wait(delay);
            if PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) == 0 {
                continue;
            }
            if message.message == WM_QUIT {
                break;
            }
            let pos = egui::pos2(
                (message.lParam as i16) as f32 / scale,
                ((message.lParam >> 16) as i16) as f32 / scale,
            );
            match message.message {
                WM_MOUSEMOVE => {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut track);
                    input.events.push(Event::PointerMoved(pos));
                }
                WM_MOUSELEAVE => input.events.push(Event::PointerGone),
                WM_LBUTTONDOWN | WM_LBUTTONUP => input.events.push(Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: message.message == WM_LBUTTONDOWN,
                    modifiers: Default::default(),
                }),
                WM_CHAR => {
                    let code = message.wParam as u16;
                    if (0xd800..=0xdbff).contains(&code) {
                        surrogate = Some(code);
                    } else {
                        let utf16 = surrogate.take().into_iter().chain([code]);
                        for ch in char::decode_utf16(utf16)
                            .flatten()
                            .filter(|c| !c.is_control())
                        {
                            input.events.push(Event::Text(ch.to_string()));
                        }
                    }
                }
                WM_KEYDOWN | WM_KEYUP => {
                    let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
                    let shift = GetKeyState(VK_SHIFT as i32) < 0;
                    input.modifiers = egui::Modifiers {
                        ctrl,
                        command: ctrl,
                        shift,
                        ..Default::default()
                    };
                    let pressed = message.message == WM_KEYDOWN;
                    let vk = message.wParam as u16;
                    if ctrl && pressed && matches!(vk, VK_C | VK_X | VK_V) {
                        match vk {
                            VK_C => input.events.push(Event::Copy),
                            VK_X => input.events.push(Event::Cut),
                            _ => {
                                if let Ok(text) = clipboard_win::get_clipboard_string() {
                                    input.events.push(Event::Paste(text))
                                }
                            }
                        }
                    } else {
                        use egui::Key;
                        let key = match vk {
                            VK_ESCAPE => Some(Key::Escape),
                            VK_SPACE => Some(Key::Space),
                            VK_BACK => Some(Key::Backspace),
                            VK_DELETE => Some(Key::Delete),
                            VK_TAB => Some(Key::Tab),
                            VK_RETURN => Some(Key::Enter),
                            VK_HOME => Some(Key::Home),
                            VK_END => Some(Key::End),
                            VK_LEFT => Some(Key::ArrowLeft),
                            VK_RIGHT => Some(Key::ArrowRight),
                            VK_UP => Some(Key::ArrowUp),
                            VK_DOWN => Some(Key::ArrowDown),
                            VK_A if ctrl => Some(Key::A),
                            VK_Z if ctrl => Some(Key::Z),
                            VK_Y if ctrl => Some(Key::Y),
                            _ => None,
                        };
                        if let Some(key) = key {
                            input.events.push(Event::Key {
                                key,
                                physical_key: None,
                                pressed,
                                repeat: message.lParam & (1 << 30) != 0,
                                modifiers: input.modifiers,
                            });
                        }
                    }
                    TranslateMessage(&message);
                }
                WM_DISPLAYCHANGE => {
                    pacer.refresh();
                    next = Instant::now();
                }
                _ => {}
            }
            DispatchMessageW(&message);
        }
        if IsWindow(hwnd) != 0 {
            DestroyWindow(hwnd);
        }
    }
}
