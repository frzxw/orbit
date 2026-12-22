use super::*;
// Publish only the visible dimensions, not the transparent backing surface.
// The installed app takes priority over demos. A stable HWND tie-break keeps
// two peers from chasing each other after every scan.
const FOOTPRINT: *const u16 = w!("Orbit.Widget.Bounds.1");
struct Scan {
    demo: bool,
    hwnd: HWND,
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
        if GetWindowRect(other, &mut r) == 0 || r.left >= scan.right {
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
            if r.right < scan.right - scan.limit || height == 0 || width == 0 {
                return 1;
            }
            r.left = r.right - width;
            r.top = (r.top + r.bottom - height) / 2;
            r.bottom = r.top + height;
        } else if scan.demo && ex & WS_EX_TOPMOST != 0 && r.right >= scan.right - scan.limit && {
            let mut class = [0u16; 32];
            let n = GetClassNameW(other, class.as_mut_ptr(), 32);
            class[..n as usize]
                .iter()
                .copied()
                .eq("OrbitWindow".encode_utf16())
        } {
            // Older Orbit versions react to our entire transparent window.
            // Reserve their lane so only the demo has to move.
            r.top = i32::MIN;
            r.bottom = i32::MAX;
        } else if r.right < scan.right - 12
            || r.right - r.left > scan.limit
            || r.bottom - r.top < 48
            || ex & (WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED) == 0
        {
            return 1;
        }
        if r.left > 0 {
            scan.blocks.push((
                r.top as f32 - 10.,
                r.bottom as f32 + 10.,
                (scan.right - r.left) as f32 + 8.,
            ));
        }
        1
    }
}
pub struct Rail {
    pub center: Vec2,
    pub drag: Option<(f32, f32)>,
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
        let preference = path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok()?.parse::<f32>().ok())
            .filter(|v| (0.0..=1.).contains(v))
            .unwrap_or(0.5);
        Self {
            center: Vec2::ZERO,
            drag: None,
            moved: false,
            preference,
            path,
            scan: Scan {
                demo,
                hwnd,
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
    pub fn move_to(&mut self, y: f32, top: f32, height: f32, save: bool) {
        self.preference = ((y - top) / height).clamp(0., 1.);
        if save
            && let Some(path) = &self.path
            && let Some(dir) = path.parent()
            && std::fs::create_dir_all(dir).is_ok()
        {
            let _ = std::fs::write(path, self.preference.to_string());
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
        let right = (origin.x + available.x) as i32;
        if self.scan.right != right
            || self
                .checked
                .is_none_or(|t| t.elapsed() >= Duration::from_millis(450))
        {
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
        let old = self.center;
        let target = egui::vec2(
            right as f32 - inset.min((available.x - visible.x).max(0.)),
            y,
        );
        if target != self.target {
            self.target = target;
            self.slide = Some((Instant::now(), old));
        }
        if !animate || self.drag.is_some() || old == Vec2::ZERO {
            self.slide = None;
        }
        self.center = if let Some((since, from)) = self.slide {
            let t = (since.elapsed().as_secs_f32() / 0.22).min(1.);
            if t >= 1. {
                self.slide = None;
                target
            } else {
                from + (target - from) * (t * t * (3. - 2. * t))
            }
        } else {
            target
        };
        old != self.center
    }
}
