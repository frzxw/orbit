use super::*;
fn hit(ui: &mut Ui, r: Rect, id: usize) -> Response {
    ui.interact(r, Id::new(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
}

impl Island {
    pub(super) fn view(&mut self, ui: &mut Ui, t: f32) {
        let p = ui.painter().clone();
        let page = self.manager.preferences().page_size();
        let slots: Vec<_> = self.manager.sidebar().collect();
        let pages = slots.len().div_ceil(page).max(1);
        self.widget_page = self.widget_page.min(pages - 1);
        let visible =
            &slots[self.widget_page * page..slots.len().min((self.widget_page + 1) * page)];
        let count = visible.len();
        self.widget_count = count;
        let height = notch::size(count, false).y;
        let footer = height - 53.;
        if self.detail.is_some_and(|i| !visible.contains(&i)) {
            self.detail = None;
        }
        let stretch = self.motion.stretch(ui.ctx(), self.rail_position.y);
        let grab = if ui.style().animation_time == 0. {
            f32::from(self.rail_grab)
        } else {
            ui.ctx()
                .animate_bool_with_time(Id::new("rail-grab"), self.rail_grab, 0.14)
        };
        let splash = self.motion.splash(ui.ctx(), self.rail_position.x);
        self.rail_bridged = notch::bridged(t, self.rail_position.x);
        let rect = notch::paint(
            &p,
            t,
            count.max(1),
            self.rail_position.x,
            vec2(splash, stretch),
            self.rail_left,
            grab,
        );
        let mut text = p.with_clip_rect(rect.shrink(1.));
        let reveal = smoothstep(0.81, 1., t);
        text.set_opacity(reveal);
        if reveal > 0. {
            self.header(ui, &text, visible);
            self.footer(&text, visible, footer);
            if pages > 1 {
                let r = Rect::from_center_size(pos2(258., footer), vec2(106., 38.));
                text.rect_filled(r, 18, FIELD);
                label(
                    &text,
                    258.,
                    footer,
                    Align2::CENTER_CENTER,
                    format!("{} / {pages}   ›", self.widget_page + 1),
                    13.,
                    MINT,
                );
                if hit(ui, r, 42_000).clicked() {
                    self.widget_page = (self.widget_page + 1) % pages;
                    self.detail = None;
                    ui.ctx().request_repaint();
                }
            }
        }
        if !self.open && hit(ui, rect, 20).clicked() {
            self.open = true;
            ui.ctx().request_repaint();
        }
        if count == 0 {
            if reveal > 0. {
                label(
                    &text,
                    260.,
                    height * 0.5 + 15.,
                    Align2::CENTER_CENTER,
                    if self.names.is_empty() {
                        "Open Manage, then Accounts to link a provider."
                    } else {
                        "Check visibility in Settings → Widget."
                    },
                    15.,
                    GRAY,
                );
            }
            if t < 0.5 {
                self.logos.orbit(&p, rect.center(), 23.);
            }
        }
        for (pos, &i) in visible.iter().enumerate() {
            let y = rect.center().y
                + (pos as f32 - (count as f32 - 1.) * 0.5) * (40. + 22. * t)
                + 15. * t;
            let y = if t == 1. && ui.style().animation_time > 0. {
                ui.ctx()
                    .animate_value_with_time(Id::new(("quota-row", i, count)), y, 0.18)
            } else {
                y
            };
            // The collapsed pill is mirrored: the meter faces the screen edge.
            let shift = if self.rail_left { 6. * (1. - t) } else { 0. };
            let center = pos2(rect.left() + 21. + shift + 16. * t, y);
            if reveal > 0. {
                self.row(ui, &text, i, y, pos > 0);
            }
            self.logos.paint(&p, &self.names[i], center, 20. + 7. * t);
            let mut mini = p.clone();
            mini.set_opacity(1. - smoothstep(0.12, 0.34, t));
            let pair = self.rows[i].unwrap_or_default();
            if self.rows[i].is_ok() && t > 0.28 {
                let mut values = p.clone();
                values.set_opacity(smoothstep(0.28, 0.56, t));
                let spread = smoothstep(0.28, 0.75, t);
                for (k, quota) in pair.iter().enumerate() {
                    let start = if self.rail_left {
                        [rect.right() - 75., rect.right() - 28.][k]
                    } else {
                        [445., 492.][k]
                    };
                    let x = lerp(start..=COLUMNS[k], spread);
                    let txt = quota.map_or("—".into(), |limit| {
                        format!("{}%", self.quota.mode.percent(limit.left))
                    });
                    label(
                        &values,
                        x,
                        y - 9. * reveal,
                        Align2::CENTER_CENTER,
                        txt,
                        16.,
                        [MINT, PERIWINKLE][k],
                    );
                }
            }
            let remaining = pair.iter().flatten().map(|q| q.left).min();
            let side = if self.rail_left { -17. } else { 17. };
            let track = Rect::from_center_size(center + vec2(side, 0.), vec2(2.5, 17.));
            mini.rect_filled(track, 2, Color32::from_gray(57));
            if let Some(left) = remaining
                && let v = self.quota.mode.percent(left)
                && v > 0
            {
                let mut fill = track;
                fill.min.y = fill.max.y - fill.height() * (v as f32 / 100.);
                mini.rect_filled(fill, 2, if left < 20 { GOLD } else { MINT });
            }
        }
    }

    fn header(&mut self, ui: &mut Ui, p: &Painter, visible: &[usize]) {
        let dx = p.clip_rect().left() - 1.;
        self.logos.orbit(p, pos2(37. + dx, 56. + dx * 0.25), 27.);
        if dx < 10. {
            let area = Rect::from_min_size(pos2(60. + dx, 34.), vec2(188., 44.));
            if let Some(i) = manager::segments(
                ui,
                area,
                &["Remaining", "Used"],
                usize::from(self.quota.mode == quota::Mode::Used),
            ) {
                self.quota
                    .select([quota::Mode::Remaining, quota::Mode::Used][i]);
                ui.ctx().request_repaint();
            }
        }
        if manager_button(ui, p, dx) {
            self.managing = true;
            ui.ctx().request_repaint();
        }
        for (id, s) in [
            "Refresh",
            "Collapse",
            self.manager.preferences().close_title(),
        ]
        .iter()
        .enumerate()
        {
            let center = pos2(400. + 44. * id as f32, 56. + dx * 0.25);
            let b = hit(
                ui,
                Rect::from_center_size(center, Vec2::splat(44.)),
                10 + id,
            );
            icon(p, center, id, b.hovered() || b.has_focus(), self.rail_left);
            if b.clicked() {
                match id {
                    0 => self.refresh(),
                    1 => {
                        self.open = false;
                        ui.ctx().request_repaint();
                    }
                    _ => ui.ctx().send_viewport_cmd(ViewportCommand::Close),
                }
            }
            b.on_hover_text(crate::ui::locale::tr(s).into_owned());
        }
        label(
            p,
            24. + dx,
            93. + dx * 0.20,
            Align2::LEFT_CENTER,
            "Account",
            12.,
            GRAY,
        );
        for (k, x) in COLUMNS.into_iter().enumerate() {
            let mut durations = visible
                .iter()
                .map(|&i| &self.rows[i])
                .filter_map(|row| row.as_ref().ok()?[k].map(|v| v.minutes));
            let first = durations.next().flatten();
            let duration = first.filter(|_| durations.all(|d| d == first));
            let title = match duration {
                Some(300) => "5 hours".into(),
                _ => period(duration, k),
            };
            label(
                p,
                x,
                93. + dx * 0.20,
                Align2::CENTER_CENTER,
                title,
                12.,
                GRAY,
            );
        }
    }

    fn row(&mut self, ui: &mut Ui, p: &Painter, i: usize, y: f32, divider: bool) {
        let dx = p.clip_rect().left() - 1.;
        let area = Rect::from_center_size(pos2(260. + dx / 2., y), vec2(498. - dx, 58.));
        let response = hit(ui, area, i + 100_000);
        if response.clicked() {
            self.detail = if self.detail == Some(i) {
                None
            } else {
                Some(i)
            }
        }
        let detail = self.detail == Some(i);
        let hover = ui.ctx().animate_bool_with_time(
            response.id.with("highlight"),
            response.hovered() || response.has_focus() || detail,
            if ui.style().animation_time == 0. {
                0.
            } else {
                0.15
            },
        );
        p.rect_filled(area, 14, Color32::from_gray((hover * 24.) as u8));
        if divider {
            p.hline((64. + dx)..=495., y - 31., Stroke::new(1.0_f32, FIELD));
        }
        let private;
        let name = if self.manager.preferences().private_widget {
            private = format!(
                "{} {} {}",
                crate::catalog::provider_of(&self.names[i]),
                crate::ui::locale::tr("Account"),
                i + 1
            );
            &private
        } else {
            &self.names[i]
        };
        let font = FontId::new(14., FontFamily::Name("medium".into()));
        let width = p.layout_no_wrap(name.clone(), font.clone(), WHITE).size().x;
        let size = 14. * ((274. - dx) / width).min(1.);
        p.text(
            pos2(64. + dx, y - 9.),
            Align2::LEFT_CENTER,
            name,
            FontId::new(size, font.family),
            WHITE,
        );
        let retry = self.polls[i].retry_in().map(|seconds| {
            let minutes = seconds.div_ceil(60).max(1);
            match (crate::ui::locale::id(), self.rows[i].is_ok()) {
                (true, true) => format!("Dibatasi · ulang {minutes} mnt"),
                (true, false) => format!("Periksa lagi dalam {minutes} mnt"),
                (false, true) => format!("Rate limited · retry in {minutes} min"),
                (false, false) => format!("Usage check paused · retry in {minutes} min"),
            }
        });
        let pair = match self.rows[i] {
            Err(e) => {
                label(
                    p,
                    64. + dx,
                    y + 12.,
                    Align2::LEFT_CENTER,
                    retry.as_deref().unwrap_or(e),
                    12.,
                    GRAY,
                );
                return;
            }
            Ok(pair) => pair,
        };
        let detail_painter = p.with_clip_rect(
            p.clip_rect()
                .intersect(Rect::from_min_max(pos2(64. + dx, y), pos2(337., y + 26.))),
        );
        let effective = crate::telemetry::effective_left(pair).unwrap_or(0);
        let weekly_blocked = pair[1].is_some_and(|w| w.left == 0);
        let eta = (effective > 0)
            .then(|| self.telemetry.eta_minutes(i, effective))
            .flatten()
            .map(|mins| {
                if crate::ui::locale::id() {
                    format!("~{mins} mnt lagi")
                } else {
                    format!("~{mins}m left")
                }
            });
        let best = crate::telemetry::best_account(&self.rows) == Some(i) && self.rows.len() > 1;
        label(
            &detail_painter,
            64. + dx,
            y + 12.,
            Align2::LEFT_CENTER,
            if detail {
                self.manager
                    .override_plan(&self.names[i])
                    .or(self.plans[i].as_deref())
                    .unwrap_or("Plan unavailable")
            } else if let Some(message) = retry.as_deref() {
                message
            } else if weekly_blocked {
                if crate::ui::locale::id() {
                    "Batas mingguan habis"
                } else {
                    "Weekly limit reached"
                }
            } else if effective == 0 {
                if crate::ui::locale::id() {
                    "Batas sesi habis"
                } else {
                    "Session limit reached"
                }
            } else if let Some(pace) = eta.as_deref() {
                pace
            } else if best {
                if crate::ui::locale::id() {
                    "Paling longgar · Reset"
                } else {
                    "Best headroom · Resets in"
                }
            } else if !self.demo && !self.live[i] {
                if self.passive { "Cached" } else { "Last known" }
            } else {
                "Resets in"
            },
            12.,
            if weekly_blocked || effective == 0 {
                GOLD
            } else if best && !detail && retry.is_none() {
                MINT
            } else {
                GRAY
            },
        );
        for (k, v) in pair.iter().enumerate() {
            let x = COLUMNS[k];
            let desc = if detail {
                v.map(|l| period(l.minutes, k))
            } else {
                v.and_then(|l| l.reset)
                    .map(|s| countdown(s.saturating_sub(Utc::now().timestamp())))
            };
            label(
                p,
                x,
                y + 12.,
                Align2::CENTER_CENTER,
                desc.unwrap_or("—".into()),
                12.,
                GRAY,
            );
        }
    }

    fn footer(&self, p: &Painter, visible: &[usize], footer: f32) {
        let count = visible.len();
        let online = visible
            .iter()
            .filter(|&&i| {
                if self.passive || self.demo {
                    self.rows[i].is_ok()
                } else {
                    self.live[i]
                }
            })
            .count();
        let cached = visible
            .iter()
            .filter(|&&i| !self.live[i] && self.rows[i].is_ok())
            .count();
        let status = if self.names.is_empty() {
            "No accounts linked".into()
        } else if self.demo {
            "Demo mode".into()
        } else if self.rx.is_some() {
            "Refreshing…".into()
        } else if self.passive {
            format!("{online} of {count} cached")
        } else if cached > 0 && online == 0 {
            format!("{cached} of {count} cached")
        } else if cached > 0 {
            if crate::ui::locale::id() {
                format!("{online} terhubung · {cached} tersimpan")
            } else {
                format!("{online} connected · {cached} cached")
            }
        } else {
            format!("{online} of {count} connected")
        };
        p.circle_filled(
            pos2(27. + p.clip_rect().left() - 1., footer),
            3.5,
            if self.demo {
                PERIWINKLE
            } else if online > 0 {
                MINT
            } else {
                GRAY
            },
        );
        label(
            p,
            39. + p.clip_rect().left() - 1.,
            footer,
            Align2::LEFT_CENTER,
            status,
            12.,
            GRAY,
        );
        let info = if self.quota.failed {
            "View not saved".into()
        } else if self.demo {
            "Sample data".into()
        } else {
            if let Some(cache) = &self.cache {
                let latest = if let Some(index) = self.detail {
                    cache
                        .updated
                        .get(index)
                        .and_then(|pair| pair.iter().max().copied())
                        .filter(|ts| *ts > 0)
                } else {
                    cache
                        .updated
                        .iter()
                        .flatten()
                        .max()
                        .copied()
                        .filter(|ts| *ts > 0)
                };
                latest.map(updated_ago).unwrap_or_default()
            } else {
                let account = self.detail.or(match visible {
                    [i] => Some(*i),
                    _ => None,
                });
                if let Some(poll) = account.and_then(|i| self.polls.get(i))
                    && let Some(ts) = poll.samples.into_iter().max().filter(|ts| *ts > 0)
                {
                    updated_ago(ts)
                } else {
                    let checked = self
                        .detail
                        .and_then(|i| self.polls.get(i)?.checked)
                        .unwrap_or(self.last);
                    format!("Checked {}s ago", checked.elapsed().as_secs())
                }
            }
        };
        label(p, 495., footer, Align2::RIGHT_CENTER, info, 12., GRAY);
    }
}

fn updated_ago(timestamp: i64) -> String {
    let age = Utc::now().timestamp().saturating_sub(timestamp).max(0);
    if age < 60 {
        format!("Updated {age}s ago")
    } else {
        format!("Updated {} ago", countdown(age / 60 * 60))
    }
}

const COLUMNS: [f32; 2] = [374., 462.];

fn smoothstep(a: f32, b: f32, value: f32) -> f32 {
    let x = ((value - a) / (b - a)).clamp(0., 1.);
    x * x * (3. - 2. * x)
}

fn manager_button(ui: &mut Ui, p: &Painter, dx: f32) -> bool {
    let r = Rect::from_center_size(pos2(313. + dx * 0.5, 56. + dx * 0.25), vec2(104., 44.));
    let b = hit(ui, r, 42);
    p.rect_filled(
        r,
        22,
        if b.hovered() || b.has_focus() {
            Color32::from_gray(44)
        } else {
            FIELD
        },
    );
    label(
        p,
        r.center().x,
        r.center().y,
        Align2::CENTER_CENTER,
        "Manage",
        13.,
        MINT,
    );
    b.clicked()
}
