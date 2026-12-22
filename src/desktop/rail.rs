use super::*;
struct Scan {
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
        if GetWindowRect(other, &mut r) == 0
            || r.right < scan.right - 12
            || r.left >= scan.right
            || r.right - r.left > scan.limit
            || r.bottom - r.top < 48
        {
            return 1;
        }
        let ex = GetWindowLongW(other, GWL_EXSTYLE) as u32;
        if ex & (WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED) != 0 && r.left > 0 {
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
}
impl Rail {
    pub fn new(hwnd: HWND) -> Self {
        let path = std::env::var_os("LOCALAPPDATA")
            .filter(|_| !std::env::args().any(|v| v == "--demo"))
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
                hwnd,
                right: 0,
                limit: 0,
                blocks: Vec::new(),
            },
            checked: None,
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
    pub fn update(&mut self, origin: Vec2, available: Vec2, scale: f32, compact: bool) -> bool {
        let right = (origin.x + available.x) as i32;
        if self.scan.right != right
            || self
                .checked
                .is_none_or(|t| t.elapsed() >= Duration::from_millis(900))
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
        let height = if compact { 276. } else { ui::OPEN.y };
        let (inset, y) = ui::rail::place(
            origin.y + available.y * self.preference,
            height * scale,
            origin.y,
            origin.y + available.y,
            &mut self.scan.blocks,
        );
        let old = self.center;
        self.center = egui::vec2(
            right as f32 - inset.min((available.x - ui::OPEN.x * scale).max(0.)),
            y,
        );
        old != self.center
    }
}
