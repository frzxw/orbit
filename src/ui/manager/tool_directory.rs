use super::*;
use crate::tools::{TOOLS, executable};
use std::sync::mpsc::{self, Receiver, TryRecvError};

pub(super) enum Action {
    Stay,
    Back,
    Track(&'static str),
}

#[derive(Default)]
pub(super) struct Directory {
    pending: Option<Receiver<Vec<bool>>>,
    installed: Vec<bool>,
    query: String,
    page: usize,
    selected: Option<usize>,
    result: Option<Result<(), &'static str>>,
}

impl Directory {
    pub fn scan(ctx: &Context) -> Self {
        let (send, recv) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = send.send(
                TOOLS
                    .iter()
                    .map(|tool| executable(tool.bin).is_some())
                    .collect(),
            );
            ctx.request_repaint();
        });
        Self {
            pending: Some(recv),
            ..Default::default()
        }
    }

    fn matches(&self) -> Vec<usize> {
        let q = self.query.trim().to_ascii_lowercase();
        let mut indices = TOOLS
            .iter()
            .enumerate()
            .filter_map(|(i, tool)| {
                (tool.name.to_ascii_lowercase().contains(&q) || tool.bin.contains(&q)).then_some(i)
            })
            .collect::<Vec<_>>();
        indices.sort_by_key(|&i| (!self.installed[i], TOOLS[i].name));
        indices
    }

    pub fn show(&mut self, ui: &mut Ui, logos: &Logos, blocked: bool) -> Action {
        let p = ui.painter().clone();
        let mut g = Grid::new(ui.ctx().content_rect().size(), 80.);
        let left = 36. - g.x;
        let y = 110. + g.top;
        if button(ui, area(left, y - 22., 114., 44.), "Back", FIELD, WHITE)
            || ui.input(|i| i.key_pressed(Key::Escape))
        {
            if self.selected.take().is_none() {
                return Action::Back;
            }
            self.result = None;
            return Action::Stay;
        }
        text(&p, left + 138., y, "CLI directory", 24., WHITE);
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(found) => self.installed = found,
                Err(TryRecvError::Empty) => {
                    text(&p, left, y + 96., "Checking…", 16., GRAY);
                    return Action::Stay;
                }
                Err(TryRecvError::Disconnected) => self.installed = vec![false; TOOLS.len()],
            }
            self.pending = None;
        }
        if let Some(i) = self.selected {
            let t = &TOOLS[i];
            let rect = area(70., y + 58., 844., 390.);
            p.rect_filled(rect, 22, SURFACE);
            logos.paint(&p, t.name, pos2(130., y + 115.), 44.);
            text(&p, 176., y + 115., t.name, 24., WHITE);
            p.rect_filled(area(106., y + 160., 772., 52.), 12, FIELD);
            text(
                &p,
                126.,
                y + 186.,
                format!("{} {}", t.bin, t.args.join(" ")),
                17.,
                MINT,
            );
            for (row, line) in [
                t.steps,
                t.check,
                if self.installed[i] {
                    "Finish setup in the terminal. This can change the active account."
                } else {
                    "Install this command on PATH and reopen Orbit."
                },
            ]
            .iter()
            .enumerate()
            {
                fit(
                    &p,
                    108.,
                    y + 248. + 32. * row as f32,
                    768.,
                    line,
                    16.,
                    if row == 0 { WHITE } else { GRAY },
                );
            }
            if !blocked
                && button(
                    ui,
                    area(106., y + 364., 196., 48.),
                    "Track billing",
                    FIELD,
                    WHITE,
                )
            {
                return Action::Track(t.name);
            }
            if !blocked
                && self.installed[i]
                && button(
                    ui,
                    area(682., y + 364., 196., 48.),
                    "Open terminal",
                    MINT,
                    BG,
                )
            {
                self.result = Some(t.launch());
            }
            if !blocked
                && button(
                    ui,
                    area(
                        if self.installed[i] { 470. } else { 682. },
                        y + 364.,
                        196.,
                        48.,
                    ),
                    "Setup guide",
                    FIELD,
                    PERIWINKLE,
                )
                && !super::profile_settings::setup_guide(t.guide)
            {
                self.result = Some(Err("Could not open the setup guide."));
            }
            if let Some(result) = self.result {
                let (msg, color) = match result {
                    Ok(()) => (
                        "Check the account in the terminal. Orbit cannot verify this session.",
                        MINT,
                    ),
                    Err(e) => (e, RED),
                };
                fit(&p, 106., y + 484., 772., msg, 15., color);
            }
            return Action::Stay;
        }
        if input(
            ui,
            area(566. + g.x, y - 22., 382., 44.),
            "Find provider",
            &mut self.query,
            "Search by tool or command",
        ) {
            self.page = 0;
        }
        let hits = self.matches();
        if hits.is_empty() {
            text(&p, left, y + 96., "No matching tools", 16., GRAY);
        }
        g.rows *= 2;
        pager(ui, &mut self.page, hits.len(), g);
        let width = 448. + g.x;
        for (slot, &i) in hits
            .iter()
            .skip(self.page * g.rows)
            .take(g.rows)
            .enumerate()
        {
            let t = &TOOLS[i];
            let x = left + (slot % 2) as f32 * (width + 16.);
            let cy = y + 78. + 80. * (slot / 2) as f32;
            let r = area(x, cy - 34., width, 68.);
            let b = ui
                .interact(r, Id::new(("cli", t.bin)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            p.rect_filled(
                r,
                16,
                if b.hovered() || b.has_focus() {
                    FIELD
                } else {
                    SURFACE
                },
            );
            logos.paint(&p, t.name, pos2(x + 36., cy), 28.);
            text(&p, x + 68., cy - 10., t.name, 16., WHITE);
            text(&p, x + 68., cy + 12., t.bin, 14., GRAY);
            let (state, ink) = if self.installed[i] {
                ("Installed", MINT)
            } else {
                ("Not found", GRAY)
            };
            label(
                &p,
                r.right() - 48.,
                cy,
                Align2::RIGHT_CENTER,
                state,
                14.,
                ink,
            );
            text(&p, r.right() - 28., cy, "›", 20., GRAY);
            if b.clicked() {
                self.selected = Some(i);
            }
        }
        Action::Stay
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn command_search_and_installed_priority() {
        let mut d = Directory {
            installed: vec![false; TOOLS.len()],
            query: " AuGGie ".into(),
            ..Default::default()
        };
        let hits = d.matches();
        assert_eq!(hits.len(), 1);
        assert_eq!(TOOLS[hits[0]].name, "Augment Code");
        d.installed[hits[0]] = true;
        d.query.clear();
        assert_eq!(d.matches()[0], hits[0]);
        d.query = "grok".into();
        assert_eq!(d.matches().len(), 2);
    }
}
