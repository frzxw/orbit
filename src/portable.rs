//! Experimental subscription dashboard. The OS owns window placement.
use crate::ui;
struct Dashboard(ui::Island);
impl eframe::App for Dashboard {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let scale = self.0.manager.preferences().scale();
        let native = ctx.native_pixels_per_point().unwrap_or(1.);
        let window = ctx.content_rect().size() * ctx.zoom_factor();
        let fit = ui::zoom(window, 1., scale);
        if (ctx.zoom_factor() - fit).abs() > 0.001 && native > 0. {
            ctx.set_zoom_factor(fit);
        }
        let rect = ui.max_rect();
        let offset = rect.center() - ui::SIZE * 0.5;
        let layer = egui::LayerId::new(egui::Order::Middle, egui::Id::new("dashboard"));
        ctx.set_transform_layer(
            layer,
            egui::emath::TSTransform::from_translation(offset.to_vec2()),
        );
        let mut layer = egui::Ui::new(
            ctx.clone(),
            layer.id,
            egui::UiBuilder::new()
                .layer_id(layer)
                .max_rect(rect.translate(-offset.to_vec2())),
        );
        self.0.tick();
        self.0.update(&mut layer);
    }
}
pub fn run() {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(ui::SIZE)
            .with_min_inner_size(ui::SIZE * 0.76),
        ..Default::default()
    };
    eframe::run_native(
        "Orbit",
        options,
        Box::new(|cc| {
            ui::install_fonts(&cc.egui_ctx);
            Ok(Box::new(Dashboard(ui::Island::new(&cc.egui_ctx))))
        }),
    )
    .expect("open Orbit dashboard");
}
