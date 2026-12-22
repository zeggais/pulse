use crate::{
    Pulse,
    icons::app_icon,
    metrics::{Proc, Sample},
    model::{Row, Sort, bundle},
    ui::*,
};
use eframe::egui::*;
use std::collections::HashMap;

fn arrow(p: &Painter, x: f32, y: f32, down: bool, c: Color32) {
    let h = if down { 2. } else { -2. };
    p.add(Shape::line(
        vec![pos2(x - 4., y - h), pos2(x, y + h), pos2(x + 4., y - h)],
        Stroke::new(1.6_f32, c),
    ));
}

fn avatar(
    ui: &Ui,
    cache: &mut HashMap<String, Option<TextureHandle>>,
    x: f32,
    y: f32,
    proc: &Proc,
) {
    let pal = palette(ui.ctx());
    let p = ui.painter();
    if let Some(app) = bundle(&proc.path) {
        let handle = cache.entry(app.to_owned()).or_insert_with(|| {
            app_icon(app).map(|im| ui.ctx().load_texture(app, im, TextureOptions::LINEAR))
        });
        if let Some(icon) = handle {
            p.image(
                icon.id(),
                rect(x - 2., y - 14., 28., 28.),
                rect(0., 0., 1., 1.),
                Color32::WHITE,
            );
            return;
        }
    }
    let letter = proc
        .name
        .chars()
        .find(char::is_ascii_alphanumeric)
        .unwrap_or('?')
        .to_ascii_uppercase();
    p.rect_filled(rect(x + 1., y - 11., 22., 22.), 6., tint(pal.dim, 29));
    txt(p, x + 12., y, MID, letter, 12., pal.soft);
}

impl Pulse {
    fn table_toolbar(&mut self, ui: &mut Ui, right: f32, cy: f32) -> bool {
        let pal = palette(ui.ctx());
        let p = ui.painter().clone();
        let mut reset = false;
        let search = rect(right - 254., cy - 16., 254., 32.);
        let modes = rect(search.left() - 198., cy - 16., 186., 32.);
        p.rect_filled(modes, 8., pal.bg);
        for (i, name) in ["By app", "By process"].iter().enumerate() {
            let b = rect(modes.left() + 3. + i as f32 * 90., cy - 13., 90., 26.);
            let res = hit(ui, b, ("mode", i));
            if res.clicked() && self.list.grouped != (i == 0) {
                self.list.grouped = i == 0;
                reset = true;
            }
            let active = self.list.grouped == (i == 0);
            if active {
                p.rect(
                    b,
                    6.,
                    pal.panel,
                    Stroke::new(1_f32, pal.line),
                    StrokeKind::Inside,
                );
            } else if res.hovered() {
                p.rect_filled(b, 6., pal.high);
            }
            txt(
                &p,
                b.center().x,
                cy,
                MID,
                name,
                14.,
                if active { pal.text } else { pal.soft },
            );
        }
        let sx = search.left();
        p.rect(
            search,
            8.,
            pal.header,
            Stroke::new(
                1_f32,
                if self.search_focus {
                    pal.green
                } else {
                    pal.line
                },
            ),
            StrokeKind::Inside,
        );
        let lens = Stroke::new(1.5_f32, pal.dim);
        p.circle_stroke(pos2(sx + 15., cy - 1.), 5., lens);
        p.line_segment([pos2(sx + 19., cy + 3.), pos2(sx + 23., cy + 7.)], lens);
        let res = ui.put(
            rect(sx + 30., cy - 14., 193., 28.),
            TextEdit::singleline(&mut self.list.query)
                .frame(false)
                .vertical_align(Align::Center)
                .font(FontId::proportional(13.))
                .hint_text(RichText::new("Name, PID, path, or user").color(pal.dim))
                .desired_width(193.),
        );
        if self.focus_requested {
            res.request_focus();
            self.focus_requested = false;
        }
        self.search_focus = res.has_focus();
        reset |= res.changed();
        if self.list.query.is_empty() {
            txt(&p, right - 10., cy, RIGHT, "⌘F", 11.5, pal.dim);
        } else {
            let clear = hit(ui, rect(right - 31., cy - 14., 28., 28.), "clear");
            let color = if clear.hovered() { pal.text } else { pal.dim };
            txt(&p, right - 17., cy, MID, "×", 18., color);
            if clear.clicked() {
                self.list.query.clear();
                reset = true;
            }
            clear.on_hover_text("Clear search");
        }
        reset
    }

    pub fn table(&mut self, ui: &mut Ui, r: Rect) {
        let pal = palette(ui.ctx());
        let p = ui.painter().clone();
        panel(&p, r);
        let x = r.left() + 18.;
        let y = r.top();
        let w = r.width() - 36.;
        let right = x + w;
        let mut reset = self.table_toolbar(ui, right, y + 28.);
        let mut refresh = false;
        let cols = [
            (Sort::Name, 0.),
            (Sort::Pid, 0.36),
            (Sort::Cpu, 0.475),
            (Sort::Ram, 0.62),
            (Sort::Read, 0.745),
            (Sort::Write, 0.87),
            (Sort::User, 0.9),
        ];
        let at = |i: usize| x + cols[i].1 * w;
        let header = rect(r.left() + 1., y + 56., r.width() - 2., 30.);
        p.rect_filled(header, 0., pal.header);
        p.hline(
            header.x_range(),
            header.bottom(),
            Stroke::new(1_f32, pal.line),
        );
        for (i, (sort, _)) in cols.iter().copied().enumerate() {
            let left = matches!(sort, Sort::Name | Sort::User);
            let selected = self.list.sort == sort;
            let (start, end) = match sort {
                Sort::Name => (x, at(1) - 57.),
                Sort::Pid => (at(1) - 57., at(1) + 10.),
                Sort::User => (at(5) + 10., right),
                _ => (at(i - 1) + 10., at(i) + 10.),
            };
            let region = rect(start, header.top(), end - start, header.height());
            let res = hit(ui, region, ("col", sort as u8));
            let color = if selected {
                match sort {
                    Sort::Ram => pal.purple,
                    Sort::Read | Sort::Write => pal.blue,
                    _ => pal.green,
                }
            } else if res.hovered() {
                pal.text
            } else {
                pal.soft
            };
            let name = txt(
                &p,
                at(i),
                header.center().y,
                if left { LEFT } else { RIGHT },
                sort.label(),
                14.,
                color,
            );
            if selected {
                arrow(
                    &p,
                    if left {
                        name.right() + 11.
                    } else {
                        name.left() - 11.
                    },
                    header.center().y,
                    !self.list.ascending,
                    color,
                );
            }
            if res.clicked() {
                self.list.ascending = if selected {
                    !self.list.ascending
                } else {
                    matches!(sort, Sort::Name | Sort::Pid | Sort::User)
                };
                self.list.sort = sort;
                reset = true;
            }
            res.on_hover_text(match sort {
                Sort::Cpu => {
                    "100% means one full core. The bar shows the share of total CPU capacity."
                }
                Sort::Ram => {
                    "Memory footprint. RSS shows resident memory when the footprint is unavailable."
                }
                Sort::Pid => "Process ID. Expand a group to see individual PIDs.",
                Sort::Name => "Click a group to expand it or a process to inspect it.",
                Sort::User => "Account running the process.",
                _ => "Disk throughput for processes that macOS allows Pulse to measure.",
            });
        }
        if reset {
            self.list.refresh(&self.data);
        }
        let title = if self.list.grouped {
            "Apps and services"
        } else {
            "Processes"
        };
        let label = txt(&p, x, y + 28., LEFT, title, 16., pal.text);
        numeric(
            &p,
            label.right() + 10.,
            y + 28.,
            LEFT,
            self.list.count,
            12.,
            pal.dim,
        );
        let body = rect(
            header.left(),
            header.bottom(),
            header.width(),
            r.height() - 94.,
        );
        if self.list.rows.is_empty() {
            txt(
                &p,
                body.center().x,
                body.center().y,
                MID,
                if self.data.processes.is_empty() {
                    "Loading processes…"
                } else {
                    "No matching processes"
                },
                15.,
                pal.soft,
            );
            return;
        }
        let mut child = ui.new_child(UiBuilder::new().max_rect(body));
        let mut scroll = ScrollArea::vertical()
            .id_salt(("list", self.tab as u8))
            .auto_shrink([false, false]);
        if reset || self.reset_scroll {
            scroll = scroll.vertical_scroll_offset(0.);
            self.reset_scroll = false;
        }
        const ROW_HEIGHT: f32 = 44.;
        scroll.show_rows(&mut child, ROW_HEIGHT, self.list.rows.len(), |ui, range| {
            for index in range {
                let (_, r) = ui.allocate_space(vec2(body.width(), ROW_HEIGHT));
                let row = &self.list.rows[index];
                let proc = &row.proc;
                let res = hit(ui, r, ("proc", proc.pid, row.child));
                let group = row.children > 1;
                let open = group && self.list.expanded.contains(&row.key);
                let selected = !group
                    && self.selected.as_ref().is_some_and(|s| {
                        s.pid == proc.pid && s.path == proc.path && proc.age >= s.age
                    });
                let p = ui.painter();
                let cy = r.center().y;
                if selected {
                    p.rect_filled(r, 0., tint(pal.green, 25));
                    p.rect_filled(rect(r.left() + 1., cy - 13., 3., 26.), 2., pal.green);
                } else if res.hovered() {
                    p.rect_filled(r, 0., pal.high);
                } else if open || row.child {
                    p.rect_filled(r, 0., pal.header);
                }
                if row.child {
                    p.vline(x + 24., r.y_range(), Stroke::new(1_f32, pal.line));
                }
                p.hline(
                    x..=right,
                    r.bottom(),
                    Stroke::new(1_f32, tint(pal.line, 100)),
                );
                let ix = x + if row.child {
                    37.
                } else if self.list.grouped {
                    18.
                } else {
                    0.
                };
                if group {
                    if open {
                        arrow(p, x + 5., cy, true, pal.soft);
                    } else {
                        p.add(Shape::line(
                            vec![
                                pos2(x + 3., cy - 4.),
                                pos2(x + 7., cy),
                                pos2(x + 3., cy + 4.),
                            ],
                            Stroke::new(1.6_f32, pal.soft),
                        ));
                    }
                }
                avatar(ui, &mut self.icons, ix, cy, proc);
                let text_x = ix + 32.;
                let max_width = at(1) - 62. - text_x;
                if group {
                    group_label(
                        p,
                        rect(text_x, cy - 12., max_width, 24.),
                        &proc.name,
                        row.children,
                    );
                } else if let Some(parent) = self
                    .data
                    .processes
                    .iter()
                    .find(|q| q.pid == proc.parent && q.pid > 1 && q.pid != proc.pid)
                {
                    clipped(p, text_x, cy - 7., max_width, &proc.name, 14., pal.text);
                    clipped(
                        p,
                        text_x,
                        cy + 9.,
                        max_width,
                        &format!("Parent · {} ({})", parent.name, parent.pid),
                        12.,
                        pal.dim,
                    );
                } else {
                    clipped(
                        p,
                        text_x,
                        cy,
                        max_width,
                        &proc.name,
                        14.,
                        if row.child { pal.soft } else { pal.text },
                    );
                }
                let pid = if group {
                    "—".to_string()
                } else {
                    proc.pid.to_string()
                };
                numeric(p, at(1), cy, RIGHT, pid, 13., pal.dim);
                metrics(p, cy, &at, row, &self.data);
                clipped(
                    p,
                    at(6),
                    cy,
                    right - at(6),
                    if self.user == proc.user {
                        "Me"
                    } else {
                        &proc.user
                    },
                    12.,
                    pal.soft,
                );
                if res.clicked() {
                    if group {
                        if open {
                            self.list.expanded.remove(&row.key);
                        } else {
                            self.list.expanded.insert(row.key.clone());
                        }
                        refresh = true;
                    } else {
                        self.selected = self
                            .data
                            .processes
                            .iter()
                            .find(|q| q.pid == proc.pid)
                            .cloned();
                    }
                }
                if group {
                    res.on_hover_text(format!(
                        "{} ({}) · Click to {}",
                        proc.name,
                        row.children,
                        if open { "collapse" } else { "expand" }
                    ));
                } else {
                    res.on_hover_text(format!("{}  ·  PID {}\n{}", proc.name, proc.pid, proc.path));
                }
            }
        });
        if refresh {
            self.list.refresh(&self.data);
        }
    }

    pub fn inspector(&mut self, ctx: &Context) {
        let pal = palette(ctx);
        let Some(old) = &mut self.selected else {
            return;
        };
        let now = self
            .data
            .processes
            .iter()
            .find(|p| p.pid == old.pid && p.path == old.path && p.age >= old.age);
        if let Some(proc) = now {
            *old = proc.clone();
        }
        let proc = &*old;
        let mut open = true;
        Window::new("Process details")
            .id(Id::new("inspector"))
            .resizable(false)
            .collapsible(false)
            .open(&mut open)
            .frame(
                Frame::window(&ctx.style())
                    .inner_margin(18.)
                    .corner_radius(14.),
            )
            .default_width(410.)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(410.);
                ui.add_space(12.);
                let (header, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 40.), Sense::hover());
                let cy = header.center().y;
                avatar(ui, &mut self.icons, header.left(), cy, proc);
                let label_x = header.left() + 36.;
                clipped(
                    ui.painter(),
                    label_x,
                    cy - 9.,
                    header.width() - 36.,
                    &proc.name,
                    18.,
                    pal.text,
                );
                numeric(
                    ui.painter(),
                    label_x,
                    cy + 11.,
                    LEFT,
                    format!("PID {}", proc.pid),
                    12.,
                    pal.soft,
                );
                if now.is_none() {
                    ui.add_space(10.);
                    ui.colored_label(
                        pal.orange,
                        "The process has exited or is no longer accessible.",
                    );
                }
                let parent = self
                    .data
                    .processes
                    .iter()
                    .find(|p| p.pid == proc.parent)
                    .map(|p| format!("{} ({})", p.name, p.pid))
                    .unwrap_or_else(|| proc.parent.to_string());
                let elapsed = if proc.age == 0 {
                    "—".into()
                } else {
                    duration(proc.age)
                };
                let memory = if proc.rss {
                    "Resident memory (RSS)"
                } else {
                    "Memory footprint"
                };
                ui.add_space(12.);
                for (key, value) in [
                    ("Parent", parent),
                    ("User", proc.user.clone()),
                    ("Elapsed time", elapsed),
                ] {
                    ui.horizontal(|ui| {
                        ui.set_min_height(26.);
                        ui.label(RichText::new(key).size(13.).color(pal.soft));
                        ui.add_space(16.);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add(
                                Label::new(RichText::new(value).font(face(13.)))
                                    .wrap()
                                    .selectable(true),
                            );
                        });
                    });
                }
                ui.add_space(7.);
                ui.separator();
                ui.add_space(7.);
                for (key, value) in [
                    (
                        "CPU",
                        if proc.measured {
                            pct(proc.cpu)
                        } else {
                            "—".into()
                        },
                    ),
                    (
                        memory,
                        if proc.measured {
                            ram(proc.ram)
                        } else {
                            "—".into()
                        },
                    ),
                    ("Read", io(proc, proc.read)),
                    ("Write", io(proc, proc.write)),
                ] {
                    let (r, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 26.), Sense::hover());
                    txt(
                        ui.painter(),
                        r.left(),
                        r.center().y,
                        LEFT,
                        key,
                        -14.,
                        pal.soft,
                    );
                    numeric(
                        ui.painter(),
                        r.right(),
                        r.center().y,
                        RIGHT,
                        value,
                        14.,
                        pal.text,
                    );
                }
                if proc.rss {
                    ui.add_space(7.);
                    let note = "macOS limits access to this process. Pulse reads average CPU usage \
                                and resident memory (RSS) from ps.";
                    ui.label(RichText::new(note).size(12.).color(pal.dim));
                }
                ui.add_space(8.);
                ui.separator();
                ui.add_space(9.);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Executable").font(face(13.)).color(pal.soft));
                    if !proc.path.is_empty() {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let copy = Button::new(RichText::new("Copy path").font(face(12.)))
                                .min_size(vec2(82., 26.))
                                .corner_radius(6.);
                            if ui.add(copy).clicked() {
                                ctx.copy_text(proc.path.clone());
                            }
                        });
                    }
                });
                ui.add_space(7.);
                if proc.path.is_empty() {
                    ui.colored_label(pal.dim, "Path unavailable");
                } else {
                    ScrollArea::vertical()
                        .id_salt(("path", proc.pid))
                        .max_height(88.)
                        .show(ui, |ui| {
                            ui.add(
                                Label::new(RichText::new(&proc.path).font(FontId::monospace(12.)))
                                    .selectable(true)
                                    .wrap(),
                            );
                        });
                }
            });
        if !open {
            self.selected = None;
        }
    }
}

fn io(proc: &Proc, rate_value: f64) -> String {
    if proc.measured && !proc.rss {
        rate(rate_value)
    } else {
        "—".into()
    }
}

fn group_label(p: &Painter, area: Rect, name: &str, count: usize) {
    let pal = palette(p.ctx());
    let y = area.center().y;
    let counter = numeric(
        p,
        area.right(),
        y,
        RIGHT,
        format!("({count})"),
        11.5,
        pal.dim,
    );
    clipped(
        p,
        area.left(),
        y,
        counter.left() - area.left() - 8.,
        name,
        14.,
        pal.text,
    );
}

fn cpu_share(percent: f32, cores: usize) -> f32 {
    percent / (100. * cores.max(1) as f32)
}

fn metrics(p: &Painter, y: f32, at: &impl Fn(usize) -> f32, row: &Row, data: &Sample) {
    let pal = palette(p.ctx());
    let proc = &row.proc;
    let measured = proc.measured;
    let cpu = if measured {
        pct(proc.cpu)
    } else {
        "—".into()
    };
    let mem = if measured {
        ram(proc.ram)
    } else {
        "—".into()
    };
    for (i, value, frac, color) in [
        (2, cpu, cpu_share(proc.cpu, data.cores.len()), pal.green),
        (
            3,
            mem,
            proc.ram as f32 / data.total.max(1) as f32,
            pal.purple,
        ),
    ] {
        let a = at(i);
        if i == 2 && measured {
            let w = (at(i) - at(i - 1) - 20.).min(88.);
            let track = rect(a - w, y + 10., w, 2.);
            p.rect_filled(track, 1., tint(pal.line, 155));
            if frac > 0. {
                let width = (w * frac.min(1.)).max(1.5);
                p.rect_filled(track.with_max_x(track.left() + width), 1., tint(color, 210));
            }
        }
        let t = numeric(
            p,
            a,
            if i == 2 { y - 2. } else { y },
            RIGHT,
            value,
            14.,
            if measured { pal.text } else { pal.dim },
        );
        if i == 3 && proc.rss {
            txt(p, t.left() - 5., y, RIGHT, "RSS", 10., pal.dim);
        }
    }
    for (column, value) in [(4, proc.read), (5, proc.write)] {
        let color = if value > 0. { pal.soft } else { pal.dim };
        numeric(p, at(column), y, RIGHT, io(proc, value), 13., color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_rate_distinguishes_idle_from_unavailable() {
        let mut proc = Proc::default();
        assert_eq!(io(&proc, 0.), "—");
        proc.measured = true;
        assert_eq!(io(&proc, 0.), "0 B/s");
        proc.rss = true;
        assert_eq!(io(&proc, 0.), "—");
    }

    #[test]
    fn cpu_bars_use_all_logical_cores() {
        assert_eq!(cpu_share(110., 11), 0.1);
        assert!(cpu_share(250., 11) > cpu_share(110., 11));
        assert_eq!(cpu_share(1100., 11), 1.);
        assert_eq!(cpu_share(50., 0), 0.5);
    }
    #[test]
    fn long_group_keeps_count_visible() {
        let ctx = Context::default();
        setup(&ctx);
        let area = rect(10., 10., 180., 24.);
        let out = ctx.run(RawInput::default(), |ctx| {
            group_label(&ctx.debug_painter(), area, &"Long name ".repeat(12), 123);
        });
        let labels: Vec<_> = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) => Some(t),
                _ => None,
            })
            .collect();
        assert_eq!(labels[0].galley.text(), "(123)");
        assert!(labels[1].galley.elided);
        assert!(labels[1].pos.x + labels[1].galley.size().x < labels[0].pos.x);
    }
}
