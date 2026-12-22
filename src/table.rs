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
                rect(x - 2., y - 15., 30., 30.),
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
    let color = [pal.green, pal.purple, pal.blue, pal.orange][(letter as usize) % 4];
    p.rect_filled(rect(x + 1., y - 12., 24., 24.), 7., tint(color, 31));
    txt(p, x + 13., y, MID, letter, 13., color);
}

impl Pulse {
    pub fn table(&mut self, ui: &mut Ui, r: Rect) {
        let pal = palette(ui.ctx());
        let p = ui.painter().clone();
        panel(&p, r);
        let x = r.left() + 20.;
        let y = r.top();
        let w = r.width() - 40.;
        let right = x + w;
        let mut reset = false;
        let mut refresh = false;
        let end = txt(
            &p,
            x,
            y + 34.,
            LEFT,
            if self.list.grouped {
                "Apps and services"
            } else {
                "Processes"
            },
            19.,
            pal.text,
        )
        .right();
        txt(&p, end + 10., y + 35., LEFT, self.list.count, 14., pal.dim);
        let bx = right - 493.;
        p.rect_filled(rect(bx, y + 16., 219., 36.), 9., pal.bg);
        for (i, name) in ["By app", "By process"].iter().enumerate() {
            let b = rect(bx + 3. + i as f32 * 107., y + 19., 106., 30.);
            let res = hit(ui, b, ("mode", i));
            if res.clicked() {
                self.list.grouped = i == 0;
                reset = true;
            }
            let active = self.list.grouped == (i == 0);
            if active || res.hovered() {
                p.rect_filled(b, 7., if active { pal.text } else { pal.high });
            }
            txt(
                &p,
                b.center().x,
                b.center().y,
                MID,
                name,
                12.5,
                if active { pal.panel } else { pal.soft },
            );
        }
        let search = rect(right - 260., y + 16., 260., 36.);
        let sx = search.left();
        p.rect(
            search,
            9.,
            pal.bg,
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
        p.circle_stroke(pos2(sx + 18., y + 33.), 5.6, Stroke::new(1.6_f32, pal.dim));
        p.line_segment(
            [pos2(sx + 22., y + 37.), pos2(sx + 26., y + 41.)],
            Stroke::new(1.6_f32, pal.dim),
        );
        let res = ui.put(
            rect(sx + 34., y + 20., 193., 28.),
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
        if !self.list.query.is_empty() {
            let clear = hit(ui, rect(right - 32., y + 19., 30., 30.), "clear");
            txt(&p, right - 17., y + 34., MID, "×", 18., pal.soft);
            if clear.clicked() {
                self.list.query.clear();
                reset = true;
            }
        }

        let cols = [
            (Sort::Name, 0.),
            (Sort::Pid, 0.358),
            (Sort::Cpu, 0.483),
            (Sort::Ram, 0.623),
            (Sort::Read, 0.746),
            (Sort::Write, 0.863),
            (Sort::User, 0.897),
        ];
        p.rect_filled(
            rect(r.left() + 1., y + 66., r.width() - 2., 34.),
            0.,
            pal.header,
        );
        for (sort, t) in cols {
            let at = x + w * t;
            let left = matches!(sort, Sort::Name | Sort::User);
            let selected = self.list.sort == sort;
            let region = rect(
                at - if left { 0. } else { 90. },
                y + 66.,
                if sort == Sort::Name { w * 0.26 } else { 94. },
                34.,
            );
            let res = hit(ui, region, ("col", sort as u8));
            let color = if selected {
                pal.green
            } else if res.hovered() {
                pal.text
            } else {
                pal.soft
            };
            let name = txt(
                &p,
                at,
                y + 83.,
                if left { LEFT } else { RIGHT },
                sort.label(),
                12.5,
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
                    y + 83.,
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
        let body = rect(r.left() + 1., y + 100., r.width() - 2., r.height() - 112.);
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
        scroll.show_rows(&mut child, 43., self.list.rows.len(), |ui, range| {
            for index in range {
                let (_, r) = ui.allocate_space(vec2(body.width(), 43.));
                let row = &self.list.rows[index];
                let proc = &row.proc;
                let res = hit(ui, r, ("proc", proc.pid, row.child));
                let open = self.list.expanded.contains(&row.key);
                let p = ui.painter();
                let cy = r.center().y;
                if res.hovered() || row.child || open {
                    p.rect_filled(
                        r,
                        0.,
                        if res.hovered() {
                            pal.high
                        } else {
                            tint(pal.blue, 9)
                        },
                    );
                }
                p.hline(
                    x..=right,
                    r.bottom(),
                    Stroke::new(1_f32, tint(pal.line, 140)),
                );
                let group = row.children > 1;
                let ix = x + if row.child {
                    40.
                } else if self.list.grouped {
                    20.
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
                let at = |n: usize| x + cols[n].1 * w;
                let text_x = ix + 36.;
                let max_width = at(1) - 62. - text_x;
                let title = if group {
                    format!("{}  ({})", proc.name, row.children)
                } else {
                    proc.name.clone()
                };
                let detail = if !group
                    && (row.child
                        || !self.list.grouped
                        || proc.path != row.key
                        || bundle(&proc.path).is_none())
                {
                    self.data
                        .processes
                        .iter()
                        .find(|q| q.pid == proc.parent && q.pid > 1 && q.pid != proc.pid)
                } else {
                    None
                };
                if group {
                    group_label(
                        p,
                        rect(text_x, cy - 12., max_width, 24.),
                        &proc.name,
                        row.children,
                    );
                } else if let Some(parent) = detail {
                    clipped(p, text_x, cy - 7., max_width, &title, 13., pal.text);
                    clipped(
                        p,
                        text_x,
                        cy + 9.,
                        max_width,
                        &format!("Parent  {} ({})", parent.name, parent.pid),
                        10.5,
                        pal.dim,
                    );
                } else {
                    clipped(
                        p,
                        text_x,
                        cy,
                        max_width,
                        &title,
                        13.8,
                        if row.child { pal.soft } else { pal.text },
                    );
                }
                let pid = if group {
                    "—".to_string()
                } else {
                    proc.pid.to_string()
                };
                txt(p, at(1), cy, RIGHT, pid, -12.5, pal.dim);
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
                        "{title} · Click to {}",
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
        Window::new("Process details").id(Id::new("inspector")).resizable(false).collapsible(false).open(&mut open)
            .default_width(430.).anchor(Align2::CENTER_CENTER,Vec2::ZERO).show(ctx,|ui|{
            ui.set_width(430.);
            ui.add_space(12.);
            ui.label(RichText::new(&proc.name).font(face(20.)));
            if now.is_none(){ui.colored_label(pal.orange,"The process has exited or is no longer accessible.");}
            ui.add_space(14.);
            let parent=self.data.processes.iter().find(|p|p.pid==proc.parent).map(|p|format!("{} ({})",p.name,p.pid)).unwrap_or_else(||proc.parent.to_string());
            Grid::new("details").spacing(vec2(24.,8.)).show(ui,|ui|{
                for (k,v) in [("PID",proc.pid.to_string()),("Parent",parent),("User",proc.user.clone()),("Elapsed time",if proc.age==0{"—".into()}else{duration(proc.age)}),
                    ("CPU",if proc.measured{pct(proc.cpu)}else{"—".into()}),
                    (if proc.rss {"Resident memory (RSS)"}else{"Memory footprint"},if proc.measured{ram(proc.ram)}else{"—".into()}),
                    ("Read",io(proc,proc.read)),("Write",io(proc,proc.write))]{
                    ui.label(RichText::new(k).color(pal.soft));ui.label(v);ui.end_row();
                }
            });
            ui.add_space(14.);
            ui.label(RichText::new("Executable").color(pal.soft));
            ui.add_space(4.);
            if proc.path.is_empty(){ui.label("Path unavailable");}
            else {
                ui.add(Label::new(RichText::new(&proc.path).monospace()).selectable(true).wrap());
                ui.add_space(10.);
                if ui.button("Copy path").clicked(){ctx.copy_text(proc.path.clone());}
            }
            if proc.rss {ui.add_space(12.);ui.label("macOS restricts access to this process. Pulse uses ps for average CPU usage and resident memory (RSS).");}
            ui.add_space(10.);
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
    let counter = txt(
        p,
        area.right(),
        y,
        RIGHT,
        format!("({count})"),
        12.5,
        pal.soft,
    );
    clipped(
        p,
        area.left(),
        y,
        counter.left() - area.left() - 8.,
        name,
        13.8,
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
        if frac > 0. {
            let w = (at(i) - at(i - 1) - 14.).min(118.);
            p.rect_filled(
                rect(a - w, y + 11., (w * frac.min(1.)).max(1.5), 3.),
                2.,
                tint(color, 170),
            );
        }
        let t = txt(
            p,
            a,
            y,
            RIGHT,
            value,
            13.5,
            if measured { color } else { pal.dim },
        );
        if i == 3 && proc.rss {
            txt(p, t.left() - 5., y, RIGHT, "RSS", 9., pal.dim);
        }
    }
    txt(p, at(4), y, RIGHT, io(proc, proc.read), -13., pal.soft);
    txt(p, at(5), y, RIGHT, io(proc, proc.write), -13., pal.soft);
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
