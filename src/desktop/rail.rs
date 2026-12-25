use super::*;
// Publish only the visible dimensions, not the transparent backing surface.
// The installed app takes priority over demos. A stable HWND tie-break keeps
// two peers from chasing each other after every scan.
const FOOTPRINT: *const u16 = w!("Orbit.Widget.Bounds.1");
struct Scan {
    demo: bool,
    hwnd: HWND,
    left_edge: bool,
    origin_x: i32,
    right: i32,
    limit: i32,
    blocks: Vec<(f32, f32, f32)>,
}
unsafe extern "system" fn collect(other: HWND, param: LPARAM) -> i32 {
    // SAFETY: EnumWindows calls synchronously while Scan is borrowed.
    unsafe {
        let scan = &mut *(param as *mut Scan);
        if other == scan.hwnd || IsWindowVisible(other) == 0 || IsIconic(other) != 0 {
            return 1;
        }
        let mut r = RECT::default();
        if GetWindowRect(other, &mut r) == 0 {
            return 1;
        }
        if scan.left_edge {
            if r.right <= scan.origin_x {
                return 1;
            }
        } else if r.left >= scan.right {
            return 1;
        }
        let ex = GetWindowLongW(other, GWL_EXSTYLE) as u32;
        let data = GetPropW(other, FOOTPRINT) as usize;
        if data != 0 {
            if ((data & 1) != 0, other as usize) > (scan.demo, scan.hwnd as usize) {
                return 1;
            }
            let height = ((data >> 1) & 0x7fff) as i32;
            let width = ((data >> 16) & 0x7fff) as i32;
            if height == 0 || width == 0 {
                return 1;
            }
            if scan.left_edge {
                if r.left > scan.origin_x + scan.limit {
                    return 1;
                }
                r.right = r.left + width;
            } else {
                if r.right < scan.right - scan.limit {
                    return 1;
                }
                r.left = r.right - width;
            }
            r.top = (r.top + r.bottom - height) / 2;
            r.bottom = r.top + height;
        } else if scan.demo
            && ex & WS_EX_TOPMOST != 0
            && (if scan.left_edge {
                r.left <= scan.origin_x + scan.limit
            } else {
                r.right >= scan.right - scan.limit
            })
            && {
                let mut class = [0u16; 32];
                let n = GetClassNameW(other, class.as_mut_ptr(), 32);
                class[..n as usize]
                    .iter()
                    .copied()
                    .eq("OrbitWindow".encode_utf16())
            }
        {
            // Older Orbit versions react to our entire transparent window.
            // Reserve their lane so only the demo has to move.
            r.top = i32::MIN;
            r.bottom = i32::MAX;
        } else if (if scan.left_edge {
            r.left > scan.origin_x + 12
        } else {
            r.right < scan.right - 12
        }) || r.right - r.left > scan.limit
            || r.bottom - r.top < 48
            || ex & (WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED) == 0
        {
            return 1;
        }
        let inset = if scan.left_edge {
            (r.right - scan.origin_x) as f32 + 8.
        } else {
            (scan.right - r.left) as f32 + 8.
        };
        if inset > 8. {
            scan.blocks
                .push((r.top as f32 - 10., r.bottom as f32 + 10., inset));
        }
        1
    }
}
#[derive(Clone, Copy)]
pub struct GrabDrag {
    pub start: Vec2,
    pub pill_left: f32,
    pub center_y: f32,
}
pub struct Rail {
    pub center: Vec2,
    pub left: bool,
    pub monitor_anchor: Option<Vec2>,
    pub drag: Option<GrabDrag>,
    pub moved: bool,
    preference: f32,
    path: Option<std::path::PathBuf>,
    scan: Scan,
    checked: Option<Instant>,
    footprint: usize,
    target: Vec2,
    slide: Option<(Instant, Vec2)>,
}
impl Rail {
    pub fn new(hwnd: HWND) -> Self {
        let demo = std::env::args().any(|v| v == "--demo");
        let path = std::env::var_os("LOCALAPPDATA")
            .filter(|_| !demo)
            .map(|d| std::path::PathBuf::from(d).join("Orbit/rail.txt"));
        let (left, preference, monitor_anchor) = path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|raw| {
                let parts: Vec<&str> = raw.split_whitespace().collect();
                let (is_left, idx) = match parts.first().copied() {
                    Some("left") => (true, 1),
                    Some("right") => (false, 1),
                    _ => (false, 0),
                };
                let pref = parts
                    .get(idx)?
                    .parse::<f32>()
                    .ok()
                    .filter(|v| (0.0..=1.).contains(v))?;
                let anchor = match (parts.get(idx + 1), parts.get(idx + 2)) {
                    (Some(mx), Some(my)) => mx
                        .parse::<f32>()
                        .ok()
                        .zip(my.parse::<f32>().ok())
                        .map(|(x, y)| egui::vec2(x, y)),
                    _ => None,
                };
                Some((is_left, pref, anchor))
            })
            .unwrap_or((false, 0.5, None));
        Self {
            center: Vec2::ZERO,
            left,
            monitor_anchor,
            drag: None,
            moved: false,
            preference,
            path,
            scan: Scan {
                demo,
                hwnd,
                left_edge: left,
                origin_x: 0,
                right: 0,
                limit: 0,
                blocks: Vec::new(),
            },
            checked: None,
            footprint: 0,
            target: Vec2::ZERO,
            slide: None,
        }
    }
    /// Work area `(origin, size)` of the monitor this rail is currently docked on.
    pub fn active_work(&self, primary_origin: Vec2, primary_available: Vec2) -> (Vec2, Vec2) {
        self.monitor_anchor
            .map(layout::monitor_work)
            .unwrap_or((primary_origin, primary_available))
    }
    pub fn begin_drag(&mut self, cursor: Vec2, visible_width: f32) {
        let pill_left = if self.left {
            self.center.x
        } else {
            self.center.x - visible_width
        };
        self.drag = Some(GrabDrag {
            start: cursor,
            pill_left,
            center_y: self.center.y,
        });
        self.moved = false;
        self.slide = None;
    }
    pub fn drag_to(&mut self, cursor: Vec2, v_origin: Vec2, v_size: Vec2, visible: Vec2) {
        let Some(drag) = self.drag else { return };
        let delta = cursor - drag.start;
        let max_left = (v_origin.x + v_size.x - visible.x).max(v_origin.x);
        let pill_left = (drag.pill_left + delta.x).clamp(v_origin.x, max_left);
        let half_y = visible.y * 0.5;
        let y = (drag.center_y + delta.y).clamp(
            v_origin.y + half_y,
            (v_origin.y + v_size.y - half_y).max(v_origin.y + half_y),
        );
        // Resolve the monitor under the widget center so dragging ping-pongs across screens.
        let probe_point = egui::vec2(pill_left + visible.x * 0.5, y);
        let (mon_origin, mon_size) = layout::monitor_work(probe_point);
        self.monitor_anchor = Some(mon_origin + mon_size * 0.5);
        let mid = mon_origin.x + mon_size.x * 0.5;
        let next_left = probe_point.x < mid;
        self.left = next_left;
        self.preference = ((y - mon_origin.y) / mon_size.y.max(1.)).clamp(0., 1.);
        self.center = egui::vec2(
            if next_left {
                pill_left
            } else {
                pill_left + visible.x
            },
            y,
        );
        self.target = self.center;
        self.slide = None;
    }
    pub fn end_drag(&mut self, save: bool) {
        self.drag = None;
        let anchor = self.monitor_anchor.unwrap_or(self.center);
        let (mon_origin, mon_size) = layout::monitor_work(anchor);
        self.monitor_anchor = Some(mon_origin + mon_size * 0.5);
        self.preference = ((self.center.y - mon_origin.y) / mon_size.y.max(1.)).clamp(0., 1.);
        self.checked = None;
        if save
            && let Some(path) = &self.path
            && let Some(dir) = path.parent()
            && std::fs::create_dir_all(dir).is_ok()
        {
            let side = if self.left { "left" } else { "right" };
            let cx = (mon_origin.x + mon_size.x * 0.5).round() as i32;
            let cy = (mon_origin.y + mon_size.y * 0.5).round() as i32;
            let _ = std::fs::write(path, format!("{side} {} {cx} {cy}", self.preference));
        }
    }
    pub fn publish(&mut self, size: Vec2) {
        let value = if size == Vec2::ZERO {
            0
        } else {
            ((size.x.round() as usize) << 16)
                | ((size.y.round() as usize) << 1)
                | usize::from(self.scan.demo)
        };
        if value != self.footprint {
            self.footprint = value;
            // SAFETY: opaque integer metadata, never dereferenced. HWND is live.
            unsafe {
                if value == 0 {
                    RemovePropW(self.scan.hwnd, FOOTPRINT);
                } else {
                    SetPropW(
                        self.scan.hwnd,
                        FOOTPRINT,
                        std::ptr::without_provenance_mut(value),
                    );
                }
            }
        }
    }
    pub fn moving(&self) -> bool {
        self.slide.is_some()
    }
    pub fn update(&mut self, origin: Vec2, available: Vec2, visible: Vec2, animate: bool) -> bool {
        if self.drag.is_some() {
            return false;
        }
        let origin_x = origin.x as i32;
        let right = (origin.x + available.x) as i32;
        if self.scan.right != right
            || self.scan.origin_x != origin_x
            || self.scan.left_edge != self.left
            || self
                .checked
                .is_none_or(|t| t.elapsed() >= Duration::from_millis(450))
        {
            self.scan.left_edge = self.left;
            self.scan.origin_x = origin_x;
            self.scan.right = right;
            self.scan.limit = (available.x * 0.36) as i32;
            self.scan.blocks.clear();
            // SAFETY: callback does not retain the scan pointer.
            unsafe {
                EnumWindows(Some(collect), (&raw mut self.scan) as LPARAM);
            }
            self.checked = Some(Instant::now());
        }

        let (inset, y) = ui::rail::place(
            origin.y + available.y * self.preference,
            visible.y,
            origin.y,
            origin.y + available.y,
            &mut self.scan.blocks,
        );
        let clamped_inset = inset.min((available.x - visible.x).max(0.));
        let old = self.center;
        let target = egui::vec2(
            if self.left {
                origin.x + clamped_inset
            } else {
                right as f32 - clamped_inset
            },
            y,
        );
        if target != self.target {
            self.target = target;
            self.slide = Some((Instant::now(), old));
        }
        if !animate || old == Vec2::ZERO {
            self.slide = None;
        }
        self.center = if let Some((since, from)) = self.slide {
            let t = (since.elapsed().as_secs_f32() / 0.28).min(1.);
            if t >= 1. {
                self.slide = None;
                target
            } else {
                let ease = 1. - (1. - t).powi(3);
                from + (target - from) * ease
            }
        } else {
            target
        };
        old != self.center
    }
}
