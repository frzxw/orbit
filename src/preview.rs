//! Off-screen preview and smoke check for development outside Windows.
use crate::ui;
use egui::{Event, Key, Pos2, RawInput, Rect};
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};

pub fn run() {
    let ctx = egui::Context::default();
    ui::install_fonts(&ctx);
    let accounts = std::env::args().any(|a| a == "--accounts");
    let editor = std::env::args().any(|a| a == "--editor");
    let mut app = ui::Island::new(&ctx);
    let mut renderer = EguiSoftwareRender::new(ColorFieldOrder::Bgra).with_caching(false);
    let size = if app.managing { ui::SIZE } else { ui::OPEN };
    let (w, h) = (size.x as usize, size.y as usize);
    let mut pixels = vec![[0u8; 4]; w * h];
    for i in 0..=if accounts {
        18
    } else if app.managing {
        3
    } else {
        30
    } {
        let mut input = RawInput {
            time: Some(i as f64 / 60.),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            ..Default::default()
        };
        if (editor || accounts) && app.managing && (1..=2).contains(&i) {
            let pos = if accounts {
                egui::pos2(580., 39.)
            } else {
                egui::pos2(840., 260.)
            };
            input.events.push(Event::PointerMoved(pos));
            input.events.push(Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: i == 1,
                modifiers: Default::default(),
            });
        }
        if i == 4 {
            input.events.push(Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            });
        }
        app.tick();
        let output = ctx.run_ui(input, |ui| app.update(ui));
        let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
        pixels.fill([0; 4]);
        renderer.render(
            &mut BufferMutRef::new(&mut pixels, w, h),
            &primitives,
            &output.textures_delta,
            output.pixels_per_point,
        );
        if (i == 3 && !accounts) || (accounts && i == 18) || i == 30 {
            let mut image = image::RgbaImage::from_pixel(
                (w + 104) as u32,
                (h + 80) as u32,
                image::Rgba([194, 203, 214, 255]),
            );
            for (j, &[b, g, r, a]) in pixels.iter().enumerate() {
                let pixel = image.get_pixel_mut(
                    (if app.managing { 52 } else { 104 } + j % w) as u32,
                    (40 + j / w) as u32,
                );
                for (dst, src) in pixel.0.iter_mut().zip([r, g, b]) {
                    *dst = src.saturating_add((*dst as u16 * (255 - a as u16) / 255) as u8);
                }
            }
            let path = if app.managing {
                if accounts {
                    "accounts.png"
                } else if editor {
                    "editor.png"
                } else {
                    "orbit.png"
                }
            } else if i == 3 {
                "open.png"
            } else {
                "compact.png"
            };
            image.save(path).expect("write preview");
        }
    }
}
