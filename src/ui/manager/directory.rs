//! The catalog and the launcher share names, but have different capabilities.
use super::*;
use crate::{
    catalog::{CATALOG, CODING},
    tools::{self, Tool},
};

#[derive(Default)]
pub(super) struct Directory {
    query: String,
    all: bool,
    page: usize,
    selected: Option<&'static Tool>,
    note: Option<Result<(), &'static str>>,
}
impl Directory {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        detected: &[&str],
        manual: &mut Option<String>,
        logos: &Logos,
    ) -> bool {
        let p = ui.painter().clone();
        if let Some(tool) = self.selected {
            logos.paint(&p, tool.name, pos2(166., 118.), 33.);
            text(&p, 198., 118., tool.name, 28., WHITE);
            text(
                &p,
                148.,
                167.,
                "Sign in through the provider CLI",
                16.,
                GRAY,
            );
            p.rect_filled(area(148., 206., 688., 202.), 20, SURFACE);
            let cmd = format!("{} {}", tool.bin, tool.args.join(" "));
            text(&p, 173., 245., cmd, 17., MINT);
            text(&p, 173., 299., tool.steps, 14., WHITE);
            text(&p, 173., 341., tool.check, 14., WHITE);
            text(
                &p,
                173.,
                381.,
                "This may change the CLI’s current account.",
                13.,
                GOLD,
            );
            text(
                &p,
                148.,
                450.,
                "Track billing separately. Orbit cannot read live quota for this provider.",
                15.,
                GRAY,
            );
            if let Some(note) = self.note {
                text(
                    &p,
                    148.,
                    492.,
                    note.err()
                        .unwrap_or("Terminal started. Confirm the account in the CLI."),
                    14.,
                    if note.is_err() { RED } else { MINT },
                );
            }
            if button(ui, area(148., 553., 110., 44.), "Back", FIELD, WHITE)
                || ui.input(|i| i.key_pressed(Key::Escape))
            {
                self.selected = None;
                self.note = None;
            }
            if button(
                ui,
                area(452., 553., 178., 44.),
                "Track billing",
                FIELD,
                WHITE,
            ) {
                *manual = Some(tool.name.into());
                return true;
            }
            if button(ui, area(643., 553., 193., 44.), "Open sign-in", MINT, BG) {
                self.note = Some(tool.launch());
            }
            return false;
        }
        text(&p, 148., 111., "More providers", 28., WHITE);
        if let Some(i) = segments(
            ui,
            area(525., 89., 311., 44.),
            &["Coding", "All providers"],
            usize::from(self.all),
        ) {
            self.all = i == 1;
            self.page = 0;
            self.query.clear();
        }
        if input(
            ui,
            area(148., 150., 688., 44.),
            "Find provider",
            &mut self.query,
            "Search all providers and CLIs",
        ) {
            self.page = 0;
        }
        let q = self.query.trim().to_ascii_lowercase();
        let mut items: Vec<_> = CATALOG
            .iter()
            .filter_map(|&(name, _)| {
                if matches!(name, "Codex" | "Claude" | "Antigravity") {
                    return None;
                }
                let tool = tools::TOOLS.iter().find(|t| t.name == name);
                let relevant = CODING.contains(&name) || tool.is_some() && detected.contains(&name);
                if !self.all && q.is_empty() && !relevant {
                    return None;
                }
                ((name == "Grok Build" && "cursor".contains(&q))
                    || name.to_ascii_lowercase().contains(&q)
                    || tool.is_some_and(|t| t.bin.contains(&q)))
                .then_some((name, tool))
            })
            .collect();
        items.sort_by_key(|(name, _)| {
            (
                !detected.contains(name),
                if self.all {
                    0
                } else {
                    CODING.iter().position(|n| n == name).unwrap_or(usize::MAX)
                },
                *name,
            )
        });
        let pages = items.len().div_ceil(6).max(1);
        self.page = self.page.min(pages - 1);
        if items.is_empty() {
            text(
                &p,
                148.,
                280.,
                "No matches. Choose Other provider to enter a name.",
                15.,
                GRAY,
            );
        }
        for (row, &(name, tool)) in items.iter().skip(self.page * 6).take(6).enumerate() {
            let y = 234. + row as f32 * 57.;
            if row > 0 {
                p.hline(148.0..=836., y - 28., Stroke::new(1.0_f32, LINE));
            }
            logos.paint(&p, name, pos2(162., y), 25.);
            fit(&p, 187., y, 230., name, 16., WHITE);
            text(
                &p,
                429.,
                y,
                if detected.contains(&name) {
                    "Detected"
                } else if tool.is_some() {
                    "CLI sign-in"
                } else {
                    "Billing only"
                },
                14.,
                GRAY,
            );
            if button(
                ui,
                area(671., y - 22., 165., 44.),
                if tool.is_some() {
                    "Set up"
                } else {
                    "Track billing"
                },
                FIELD,
                MINT,
            ) {
                if let Some(t) = tool {
                    self.selected = Some(t);
                } else {
                    *manual = Some(name.into());
                    return true;
                }
            }
        }
        if button(ui, area(148., 583., 102., 44.), "Back", FIELD, WHITE)
            || ui.input(|i| i.key_pressed(Key::Escape))
        {
            return true;
        }
        if button(
            ui,
            area(262., 583., 170., 44.),
            "Other provider",
            FIELD,
            WHITE,
        ) {
            *manual = Some(String::new());
            return true;
        }
        if self.page > 0 && button(ui, area(650., 583., 44., 44.), "‹", FIELD, WHITE) {
            self.page -= 1;
        }
        label(
            &p,
            742.,
            605.,
            Align2::CENTER_CENTER,
            format!("{} / {pages}", self.page + 1),
            14.,
            GRAY,
        );
        if self.page + 1 < pages && button(ui, area(792., 583., 44., 44.), "›", FIELD, WHITE) {
            self.page += 1;
        }
        false
    }
}
