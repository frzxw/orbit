use super::marks::MARKS;
use egui::*;
use std::{cell::RefCell, collections::HashMap};

pub(super) struct Logos {
    orbit: TextureHandle,
    providers: RefCell<HashMap<&'static str, TextureHandle>>,
}

fn texture(ctx: &Context, name: &str, bytes: &[u8]) -> TextureHandle {
    let image = image::load_from_memory(bytes)
        .expect("embedded PNG")
        .resize(64, 64, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    let mut color = ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    );
    // Augment supplies a monochrome mask with a white dark-mode variant.
    if name == "Augment Code" {
        for pixel in &mut color.pixels {
            *pixel = Color32::from_white_alpha(pixel.a());
        }
    }
    ctx.load_texture(name, color, TextureOptions::LINEAR)
}
fn draw(p: &Painter, texture: &TextureHandle, center: Pos2, size: f32) {
    let native = texture.size_vec2();
    p.image(
        texture.id(),
        Rect::from_center_size(center, native * (size / native.max_elem())),
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        Color32::WHITE,
    );
}
impl Logos {
    pub fn new(ctx: &Context) -> Self {
        Self {
            orbit: texture(
                ctx,
                "orbit",
                include_bytes!("../../assets/brand/orbit-light.png"),
            ),
            providers: RefCell::default(),
        }
    }
    pub fn orbit(&self, p: &Painter, center: Pos2, size: f32) {
        draw(p, &self.orbit, center, size);
    }
    pub fn paint(&self, p: &Painter, name: &str, center: Pos2, size: f32) {
        let provider = name
            .rsplit_once(' ')
            .filter(|(_, s)| s.contains('@'))
            .map_or(name, |(s, _)| s)
            .trim();
        let provider = crate::catalog::canonical(provider);
        if let Some(&(key, bytes)) = MARKS.iter().find(|(k, _)| k.eq_ignore_ascii_case(provider)) {
            let mut cache = self.providers.borrow_mut();
            let handle = cache
                .entry(key)
                .or_insert_with(|| texture(p.ctx(), key, bytes));
            draw(p, handle, center, size);
        } else {
            let initials: String = provider
                .split_whitespace()
                .filter_map(|v| v.chars().next())
                .take(2)
                .collect();
            p.text(
                center,
                Align2::CENTER_CENTER,
                initials.to_uppercase(),
                FontId::new(size * 0.59, FontFamily::Name("strong".into())),
                super::style::PERIWINKLE,
            );
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_catalog_provider_has_one_decodable_mark() {
        for (name, _) in crate::catalog::CATALOG {
            let mut matches = MARKS.iter().filter(|(key, _)| key == name);
            let (_, bytes) = matches
                .next()
                .unwrap_or_else(|| panic!("Missing icon for {name}"));
            assert!(matches.next().is_none());
            assert!(
                image::load_from_memory(bytes)
                    .unwrap()
                    .to_rgba8()
                    .pixels()
                    .any(|p| p[3] > 0),
                "{name}"
            );
        }
    }
}
