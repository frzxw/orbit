//! One transparent, per-pixel hit-tested Win32 surface. No GPU context or webview.
mod grab;
mod layout;
mod pacing;
mod rail;
mod transition;
mod tray;
use crate::ui::{
    self,
    automatic::{Action, Automatic, View},
};
use egui::{Event, Pos2, RawInput, Rect, Vec2, ViewportId};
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
        if message == tray::RESTART.get() {
            tray::install(hwnd);
            if !tray::READY.get() {
                PostMessageW(hwnd, tray::RESTORE, 0, 0);
            }
            return 0;
        }
        if message == tray::CALLBACK {
            tray::click(hwnd, l as u32);
            return 0;
        }
        if message == WM_CLOSE && tray::READY.get() {
            PostMessageW(hwnd, tray::HIDE, 0, 0);
            return 0;
        }
        if message == WM_ACTIVATE {
            ACTIVE.set((w & 0xffff) != WA_INACTIVE as usize);
        }
        if matches!(message, WM_ACTIVATE | WM_SIZE) {
            PostMessageW(hwnd, WM_NULL, 0, 0);
        }
        if message == WM_DESTROY {
            tray::remove(hwnd);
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
    fn buffer(&mut self, visible_height: i32) -> BufferMutRef<'_> {
        let (w, h) = (
            self.size.cx as usize,
            visible_height.min(self.size.cy) as usize,
        );
        // SAFETY: one mutable borrow for the exact DIB allocation, never retained by the renderer.
        let pixels = unsafe { std::slice::from_raw_parts_mut(self.bits, w * h) };
        pixels.fill([0; 4]);
        BufferMutRef::new(pixels, w, h)
    }
    fn present(&self, hwnd: HWND, size: SIZE, dock: f32, center: Vec2, edge: Vec2, left: bool) {
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        // SAFETY: all pointers refer to live values throughout the synchronous copy.
        unsafe {
            let docked_x = if left {
                edge.x
            } else {
                edge.x - size.cx as f32
            };
            let dst = POINT {
                x: egui::lerp(center.x - size.cx as f32 * 0.5..=docked_x, dock).round() as i32,
                y: (egui::lerp(center.y..=edge.y, dock) - size.cy as f32 * 0.5).round() as i32,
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
        // An interactive launch restores the existing dashboard, including
        // a hidden tray window. Test and read-only windows remain independent.
        let primary = !std::env::args()
            .any(|arg| matches!(arg.as_str(), "--demo" | "--passive" | "--no-tray"));
        let class_name = if primary {
            w!("Orbit.Primary.Window")
        } else {
            w!("OrbitWindow")
        };
        if primary {
            let other = FindWindowW(class_name, null());
            if !other.is_null() {
                let widget = std::env::args().any(|arg| arg == "--widget");
                PostMessageW(other, tray::RESTORE, if widget { 2 } else { 1 }, 0);
                SetForegroundWindow(other);
                return;
            }
        }
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            hIcon: LoadIconW(instance, std::ptr::without_provenance(1)),
            lpszClassName: class_name,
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
        if !std::env::args().any(|arg| arg == "--no-tray") {
            tray::install(hwnd);
        }
        let mut testing: Option<Instant> = None;
        let mut retry_at = Instant::now();
        let mut hidden = false;
        let mut rail = rail::Rail::new(hwnd);
        let grab = grab::Grab::new();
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
        let animation_time = ctx.global_style().animation_time;
        let allow_auto = !std::env::args().any(|s| s == "--no-auto");
        let mut automatic = Automatic::default();
        let mut first = true;
        let mut minimized = false;
        let mut restoring_until = start;
        let mut dock_requested = false;
        let mut shell_manager = true;
        let mut resize: Option<(Instant, Vec2, Vec2)> = None;
        let mut dimensions = None;
        let mut surface: Option<Surface> = None;
        let mut layout = layout::Layout::default();
        let mut surrogate = None;
        let mut transition: Option<transition::Transition> = None;
        loop {
            let preferences = app.manager.preferences();
            let auto_enabled = allow_auto && !preferences.manual_dock;
            let desired = if preferences.reduce_motion {
                0.
            } else {
                animation_time
            };
            if ctx.global_style().animation_time != desired {
                ctx.global_style_mut(|s| s.animation_time = desired);
            }
            let screen = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let (origin, available) = layout::work();
            let dpi = GetDpiForSystem() as f32 / 96.;
            if shell_manager != app.managing {
                // Explorer reevaluates taskbar eligibility on show. Keep the
                // tray icon and the same HWND across both presentation modes.
                shell_manager = app.managing;
                let visible = IsWindowVisible(hwnd) != 0 && !hidden;
                if visible {
                    ShowWindow(hwnd, SW_HIDE);
                }
                let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32
                    & !(WS_EX_APPWINDOW | WS_EX_TOOLWINDOW);
                SetWindowLongW(
                    hwnd,
                    GWL_EXSTYLE,
                    (ex | if shell_manager {
                        WS_EX_APPWINDOW
                    } else {
                        WS_EX_TOOLWINDOW
                    }) as i32,
                );
                if visible {
                    ShowWindow(
                        hwnd,
                        if shell_manager {
                            SW_SHOW
                        } else {
                            SW_SHOWNOACTIVATE
                        },
                    );
                }
            }
            let choice = preferences.scale();
            let mut window = layout.size(available, if choice > 1. { dpi * choice } else { dpi });
            let mut position = layout.position(window, available);
            if let Some((since, from, at)) = resize {
                let t = (since.elapsed().as_secs_f32() / 0.225).min(1.);
                if t >= 1. || !app.managing || hidden || desired == 0. {
                    resize = None;
                    dimensions = None;
                } else {
                    let blend = t * t * (3. - 2. * t);
                    window = (from + (window - from) * blend).round();
                    position = (at + (position - at) * blend).round();
                }
            }
            let zoom = ui::zoom(window, dpi, choice);
            let manager = window / zoom;
            let widget = app.widget_size(false);
            let logical = if app.managing { manager } else { widget };
            let margin = if app.managing {
                (manager - ui::SIZE) * 0.5
            } else {
                Vec2::ZERO
            };
            let scale = if app.managing {
                zoom
            } else {
                dpi.min(available.y / logical.y)
                    .min(available.x / logical.x)
            };
            let compact = matches!(app.auto_view(false), View::Pill);
            let visible = app.widget_size(compact)
                * dpi.min(available.y / widget.y).min(available.x / widget.x);
            rail.publish(if hidden || app.managing {
                Vec2::ZERO
            } else {
                visible
            });
            let (rail_origin, rail_available) = rail.active_work(origin, available);
            if !hidden && (!app.managing || transition.is_some()) {
                let moving = rail.moving();
                let changed = rail.update(
                    rail_origin,
                    rail_available,
                    visible,
                    desired > 0. && transition.is_none(),
                );
                if moving != rail.moving() || (changed && !moving) {
                    next = Instant::now();
                }
            }
            if compact && rail.drag.is_none() && !hidden {
                let mut point = POINT::default();
                if GetCursorPos(&mut point) != 0 && WindowFromPoint(point) == hwnd {
                    grab.show(false);
                }
            }
            if !app.managing {
                let gap = if rail.left {
                    (rail.center.x - rail_origin.x).max(0.)
                } else {
                    (rail_origin.x + rail_available.x - rail.center.x).max(0.)
                };
                app.rail_position = egui::vec2(gap, rail.center.y) / scale;
                app.rail_left = rail.left;
                app.rail_grab = rail.drag.is_some();
            }
            let bounds = (
                screen,
                app.managing,
                window,
                origin,
                available,
                dpi,
                layout.maximized,
                logical,
                position,
            );
            if dimensions != Some(bounds) && (resize.is_none() || dimensions.is_none()) {
                let mut allocation = if resize.is_some() {
                    available
                } else {
                    logical * scale
                };
                if layout.drag.is_some() {
                    // Reuse a small amount of spare space while the pointer moves.
                    allocation = layout::drag_buffer(allocation, available);
                }
                if transition.is_some()
                    && let Some(old) = surface.as_ref()
                {
                    allocation = allocation.max(egui::vec2(old.size.cx as f32, old.size.cy as f32));
                }
                let size = SIZE {
                    cx: allocation.x.round() as i32,
                    cy: allocation.y.round() as i32,
                };
                if surface
                    .as_ref()
                    .is_none_or(|s| s.size.cx != size.cx || s.size.cy != size.cy)
                {
                    surface = Some(Surface::new(size));
                }
                if layout.drag.is_none() {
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
                    input.events.push(Event::PointerGone);
                    next = Instant::now();
                }
                dimensions = Some(bounds);
            }
            let surface = surface
                .as_mut()
                .expect("surface created for current display");
            let now = Instant::now();
            let changed = if last_check.elapsed() >= Duration::from_secs(1) {
                last_check = now;
                let changed = app.tick();
                if testing.is_some_and(|until| now >= until) {
                    testing = None;
                }
                if tray::SHOWN.replace(false) && testing.take().is_some() {
                    app.manager.delivery = Some("Windows displayed the test notification.");
                    next = now;
                }
                if testing.is_none()
                    && now >= retry_at
                    && let Some(message) = app.alerts.take()
                {
                    let prefs = app.manager.preferences();
                    if prefs.alerts < 2 && tray::READY.get() {
                        if tray::notify(hwnd, &message, prefs.silent) {
                            app.alerts.accepted();
                        } else {
                            app.alerts.retry(message);
                            retry_at = now + Duration::from_secs(30);
                        }
                    }
                }
                changed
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
            let suspended = first
                || hidden
                || resize.is_some()
                || rail.drag.is_some()
                || layout.drag.is_some()
                || iconic
                || now < restoring_until
                || transition.is_some()
                || !auto_enabled;
            let action = if suspended {
                automatic.reset();
                None
            } else {
                // A layered window is transparent outside the animated contour.
                // Hit testing its bounding rectangle would trap the pointer.
                let mut cursor = POINT::default();
                let inside = GetCursorPos(&mut cursor) != 0 && WindowFromPoint(cursor) == hwnd;
                let interacting = input.events.iter().any(|e| {
                    matches!(
                        e,
                        Event::Key { .. }
                            | Event::PointerButton { .. }
                            | Event::Paste(_)
                            | Event::Text(_)
                    )
                }) || (inside
                    && (focused || compact)
                    && GetAsyncKeyState(VK_LBUTTON as i32) < 0);
                let hover_allowed = !compact || preferences.hover_expand;
                automatic.step(
                    start.elapsed(),
                    view,
                    inside && hover_allowed,
                    app.editing() || interacting,
                )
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
                input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO - margin, logical));
                input
                    .viewports
                    .get_mut(&ViewportId::ROOT)
                    .unwrap()
                    .maximized = Some(layout.maximized);
                input.time = Some(start.elapsed().as_secs_f64());
                input
                    .viewports
                    .get_mut(&ViewportId::ROOT)
                    .unwrap()
                    .native_pixels_per_point = Some(scale);
                if transition.is_some() || resize.is_some() {
                    input.events.clear();
                    input.events.push(Event::PointerGone);
                }
                let mut out = ctx.run_ui(input.take(), |ui| app.update(ui));
                if std::mem::take(&mut app.manager.request_test) {
                    let message = ui::alerts::Notification::test();
                    tray::SHOWN.set(false);
                    testing = None;
                    app.manager.delivery = Some(
                        if tray::READY.get()
                            && tray::notify(hwnd, &message, app.manager.preferences().silent)
                        {
                            testing = Some(now + Duration::from_secs(10));
                            "Sent to Windows. Check Notification Center."
                        } else {
                            "Delivery failed. Check the Orbit tray icon and try again."
                        },
                    );
                    ctx.request_repaint();
                }
                if margin != Vec2::ZERO {
                    for item in &mut out.shapes {
                        item.transform(egui::emath::TSTransform::from_translation(margin));
                    }
                }
                let root = &out.viewport_output[&ViewportId::ROOT];
                if root
                    .commands
                    .iter()
                    .any(|c| matches!(c, egui::ViewportCommand::Close))
                {
                    if !tray::READY.get() {
                        break;
                    }
                    PostMessageW(hwnd, tray::HIDE, 0, 0);
                }
                for cmd in &root.commands {
                    if let egui::ViewportCommand::Maximized(value) = cmd {
                        if layout.maximized != *value && desired > 0. {
                            resize = Some((Instant::now(), window, position));
                            dimensions = None;
                        }
                        layout.maximized = *value;
                    }
                }
                let minimize = root
                    .commands
                    .iter()
                    .any(|c| matches!(c, egui::ViewportCommand::Minimized(true)));
                // Dock only after painting the manager so the transition has
                // a complete source frame. Manual navigation takes priority.
                if app.managing
                    && !app.editing()
                    && (action == Some(Action::Dock)
                        || (minimize && auto_enabled)
                        || dock_requested)
                {
                    app.navigate(Action::Dock);
                }
                dock_requested = false;
                if matches!(view, View::Widget)
                    && matches!(app.auto_view(focused), View::Pill)
                    && action.is_none()
                {
                    automatic.manual_collapse();
                }
                let mut size = if resize.is_some() || layout.drag.is_some() {
                    SIZE {
                        cx: window.x as i32,
                        cy: window.y as i32,
                    }
                } else {
                    surface.size
                };
                let mut dock = if bounds.1 { 0. } else { 1. };
                if let Some(motion) = &transition {
                    let frame = motion.frame(
                        &mut out.shapes,
                        bounds.1,
                        scale,
                        manager,
                        widget,
                        app.rail_position.x,
                    );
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
                    transition = Some(transition::Transition::new(
                        out.shapes.clone(),
                        scale,
                        rail.left,
                    ));
                }
                let jobs = ctx.tessellate(out.shapes, out.pixels_per_point);
                renderer.render(
                    &mut surface.buffer(size.cy),
                    &jobs,
                    &out.textures_delta,
                    out.pixels_per_point,
                );
                if !iconic && !hidden {
                    let mut anchor = rail.center;
                    if !app.managing && app.rail_bridged {
                        anchor.x = if rail.left {
                            rail_origin.x
                        } else {
                            rail_origin.x + rail_available.x
                        };
                    }
                    surface.present(
                        hwnd,
                        size,
                        dock,
                        origin + position + window * 0.5,
                        anchor,
                        rail.left,
                    );
                }
                for command in out.platform_output.commands {
                    if let egui::OutputCommand::CopyText(text) = command {
                        let _ = clipboard_win::set_clipboard_string(&text);
                    }
                }
                if minimize && (!auto_enabled || app.editing()) {
                    ShowWindow(hwnd, SW_MINIMIZE);
                }
                if app.managing != bounds.1
                    || layout.maximized != bounds.6
                    || (!app.managing && app.widget_size(false) != widget)
                {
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
                    + if transition.is_some()
                        || resize.is_some()
                        || layout.drag.is_some()
                        || rail.moving()
                    {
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
            pacer.wait(if !hidden && !app.managing {
                delay.min(Duration::from_millis(500))
            } else {
                delay
            });
            if PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) == 0 {
                continue;
            }
            if message.message == WM_QUIT {
                break;
            }
            if message.message == WM_APP + 5 && primary {
                if !app.editing() {
                    break;
                }
                PostMessageW(hwnd, tray::RESTORE, 1, 0);
                continue;
            }
            if message.message == tray::HIDE {
                if app.manager.preferences().quit_on_close {
                    break;
                }
                if auto_enabled && app.managing && !app.editing() {
                    dock_requested = true;
                    next = Instant::now();
                    continue;
                }
                ShowWindow(hwnd, SW_HIDE);
                hidden = true;
                transition = None;
                dimensions = None;
                input.events.clear();
                automatic.reset();
                continue;
            }
            if message.message == tray::RESTORE {
                hidden = false;
                transition = None;
                dimensions = None;
                app.managing = message.wParam != 2 || app.editing();
                if !app.managing {
                    app.navigate(Action::Expand);
                }
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
                restoring_until = Instant::now() + Duration::from_millis(500);
                next = Instant::now();
                continue;
            }
            let pos = egui::pos2(
                (message.lParam as i16) as f32 / scale,
                ((message.lParam >> 16) as i16) as f32 / scale,
            );
            let point = pos.to_vec2() * scale;
            let pos = pos - margin;
            if rail.drag.is_some() && GetCapture() != hwnd {
                rail.drag = None;
                if compact {
                    automatic.manual_collapse();
                }
            }
            if !app.managing
                && transition.is_none()
                && matches!(
                    message.message,
                    WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP
                )
            {
                let mut r = RECT::default();
                GetWindowRect(hwnd, &mut r);
                let cursor = egui::vec2(r.left as f32 + point.x, r.top as f32 + point.y);
                if let Some(drag) = rail.drag {
                    let up = message.message == WM_LBUTTONUP;
                    rail.moved |= (cursor - drag.start).length() > 4. * scale;
                    if rail.moved {
                        let (v_origin, v_size) = layout::virtual_bounds();
                        rail.drag_to(cursor, v_origin, v_size, visible);
                    }
                    if up {
                        rail.end_drag(rail.moved);
                        ReleaseCapture();
                    }
                    grab.show(!up);
                    if rail.moved {
                        if up && compact {
                            automatic.manual_collapse();
                        }
                        next = Instant::now();
                        input.events.clear();
                        continue;
                    }
                    if up && compact {
                        app.navigate(Action::Expand);
                        next = Instant::now();
                    }
                    continue;
                }
                if compact
                    || (pos.x < 56. && pos.y < 85.)
                    || (pos.y > widget.y - 75. && !(200.0..=316.).contains(&pos.x))
                {
                    grab.show(message.message == WM_LBUTTONDOWN);
                    if message.message == WM_LBUTTONDOWN {
                        SetCapture(hwnd);
                        rail.begin_drag(cursor, visible.x);
                        input.events.push(Event::PointerGone);
                        next = Instant::now();
                        continue;
                    }
                }
            }
            if layout.drag.is_some() && GetCapture() != hwnd {
                layout.drag = None;
                dimensions = None;
            }
            if app.managing
                && resize.is_none()
                && transition.is_none()
                && matches!(
                    message.message,
                    WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP
                )
            {
                let edges = layout
                    .drag
                    .map_or_else(|| layout.edges(point, window, dpi), |d| d.edges);
                let mut rect = RECT::default();
                GetWindowRect(hwnd, &mut rect);
                let cursor = point + egui::vec2(rect.left as f32, rect.top as f32);
                if edges != Vec2::ZERO && (layout.drag.is_some() || message.message != WM_LBUTTONUP)
                {
                    let kind = if edges.x == 0. {
                        IDC_SIZENS
                    } else if edges.y == 0. {
                        IDC_SIZEWE
                    } else if edges.x == edges.y {
                        IDC_SIZENWSE
                    } else {
                        IDC_SIZENESW
                    };
                    SetCursor(LoadCursorW(null_mut(), kind));
                    if layout.drag.is_some() {
                        layout.resize(cursor, available, dpi);
                        if message.message == WM_LBUTTONUP {
                            layout.drag = None;
                            dimensions = None;
                            ReleaseCapture();
                        }
                    } else if message.message == WM_LBUTTONDOWN {
                        SetCapture(hwnd);
                        layout.begin(cursor, window, position, edges);
                        input.events.push(Event::PointerGone);
                    }
                    continue;
                }
            }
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
            rail.publish(Vec2::ZERO);
            DestroyWindow(hwnd);
        }
    }
}
