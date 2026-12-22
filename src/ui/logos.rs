use egui::*;

pub(super) struct Logos([TextureHandle; 4]);

impl Logos {
    pub fn new(ctx: &Context) -> Self {
        let assets = [
            (
                "codex",
                include_bytes!("../../assets/icons/codex.png").as_slice(),
            ),
            (
                "claude",
                include_bytes!("../../assets/icons/claude-color.png").as_slice(),
            ),
            (
                "antigravity",
                include_bytes!("../../assets/icons/antigravity-color.png").as_slice(),
            ),
            (
                "orbit",
                include_bytes!("../../assets/brand/orbit-light.png").as_slice(),
            ),
        ];
        Self(assets.map(|(name, bytes)| {
            let image = image::load_from_memory(bytes)
                .expect("embedded PNG")
                .resize_exact(64, 64, image::imageops::FilterType::Lanczos3)
                .to_rgba8();
            let color = ColorImage::from_rgba_unmultiplied([64, 64], image.as_raw());
            ctx.load_texture(name, color, TextureOptions::LINEAR)
        }))
    }

    pub fn paint(&self, p: &Painter, i: usize, center: Pos2, size: f32) {
        self.draw(p, i.saturating_sub(3), center, size);
    }

    pub fn orbit(&self, p: &Painter, center: Pos2, size: f32) {
        self.draw(p, 3, center, size);
    }

    fn draw(&self, p: &Painter, index: usize, center: Pos2, size: f32) {
        let texture = &self.0[index];
        p.image(
            texture.id(),
            Rect::from_center_size(center, Vec2::splat(size)),
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
    }
}

pub(super) fn index(name: &str) -> usize {
    match name.split_whitespace().next() {
        Some("Claude") => 4,
        Some("Antigravity") => 5,
        _ => 0,
    }
}
