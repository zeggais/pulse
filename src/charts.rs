use crate::{metrics::Sample, ui::*};
use eframe::egui::*;
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

#[derive(Clone, Copy)]
struct Reading {
    usage: [f64; 2],
    memory: f64,
    disk: [f64; 2],
    network: [f64; 2],
}

impl Reading {
    fn new(s: &Sample) -> Self {
        Self {
            usage: [s.cpu as f64, 100. * s.used as f64 / s.total.max(1) as f64],
            memory: s.used as f64,
            disk: [s.read, s.write],
            network: [s.download, s.upload],
        }
    }
    fn value(self, tab: Tab, channel: usize) -> f64 {
        match tab {
            Tab::Cpu => self.usage[0],
            Tab::Ram => self.memory,
            Tab::Disk => self.disk[channel],
            Tab::Net => self.network[channel],
            Tab::Home => self.usage[channel],
        }
    }
}

fn value_text(tab: Tab, value: f64) -> String {
    match tab {
        Tab::Home | Tab::Cpu => pct(value as f32),
        Tab::Ram => ram(value as u64),
        Tab::Disk | Tab::Net => rate(value),
    }
}

fn line(p: &Painter, points: Vec<Pos2>, bottom: f32, c: Color32) {
    let mut mesh = Mesh::default();
    for (i, pt) in points.iter().enumerate() {
        mesh.colored_vertex(*pt, tint(c, 35));
        mesh.colored_vertex(pos2(pt.x, bottom), tint(c, 0));
        if i > 0 {
            let k = (i * 2) as u32;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k + 1, k);
        }
    }
    p.add(mesh);
    if let Some(last) = points.last() {
        p.circle_filled(*last, 5., tint(c, 33));
        p.circle_filled(*last, 2.6, c);
    }
    p.add(Shape::line(points, Stroke::new(2.3_f32, c)));
}

fn range_selector(ui: &Ui, r: Rect, span: &mut u32) {
    let pal = palette(ui.ctx());
    let p = ui.painter();
    p.rect_filled(r, 6., pal.bg);
    let inner = r.shrink(2.);
    let w = inner.width() / 3.;
    for (i, t) in [60, 300, 900].into_iter().enumerate() {
        let b = rect(inner.left() + i as f32 * w, inner.top(), w, inner.height());
        let res = hit(ui, b, ("span", t));
        if res.clicked() {
            *span = t;
        }
        let on = *span == t;
        if on || res.hovered() {
            p.rect_filled(b, 4., if on { pal.high } else { pal.panel });
        }
        txt(
            p,
            b.center().x,
            b.center().y,
            MID,
            format!("{} min", t / 60),
            12.,
            if on { pal.text } else { pal.soft },
        );
    }
}

#[derive(Default, Clone)]
pub struct History(VecDeque<(Instant, Reading)>);

impl History {
    pub fn push(&mut self, now: Instant, s: &Sample) {
        self.0.push_back((now, Reading::new(s)));
        while self
            .0
            .front()
            .is_some_and(|(t, _)| now.duration_since(*t) > Duration::from_secs(900))
        {
            self.0.pop_front();
        }
    }

    fn window(&self, end: Instant, span: u32) -> Vec<&(Instant, Reading)> {
        let limit = Duration::from_secs(span.into());
        self.0
            .iter()
            .rev()
            .take_while(|(t, _)| end.duration_since(*t) <= limit)
            .collect()
    }

    fn plot(&self, ui: &Ui, area: Rect, tab: Tab, span: u32, channel: usize, total: u64) {
        let Some((end, _)) = self.0.back() else {
            return;
        };
        let p = ui.painter();
        let pal = palette(ui.ctx());
        let data = self.window(*end, span);
        let max = match tab {
            Tab::Home | Tab::Cpu => 100.,
            Tab::Ram => total.max(1) as f64,
            Tab::Disk | Tab::Net => {
                let peak = data
                    .iter()
                    .map(|(_, v)| v.value(tab, channel))
                    .fold(0., f64::max);
                // Even tick steps prevent repeated byte labels at low transfer rates.
                let step = 10_f64.powf((peak / 4.).max(1.).log10().floor());
                (peak / step / 4.).ceil().max(1.) * step * 4.
            }
        };
        let percent = matches!(tab, Tab::Home | Tab::Cpu);
        let mut r = area;
        r.min.x += if percent { 45. } else { 78. };
        r.max.y -= 24.;
        let seconds = end
            .duration_since(data.last().unwrap().0)
            .as_secs_f32()
            .ceil()
            .clamp(4., span as f32);
        let x = |t: Instant| r.right() - r.width() * end.duration_since(t).as_secs_f32() / seconds;
        let y = |v: f64| r.bottom() - r.height() * (v / max).clamp(0., 1.) as f32;
        for i in 0..=4 {
            let value = max * i as f64 / 4.;
            let at = y(value);
            p.hline(r.x_range(), at, Stroke::new(1_f32, pal.line));
            let label = if percent {
                format!("{value:.0}%")
            } else {
                value_text(tab, value)
            };
            txt(p, r.left() - 11., at, RIGHT, label, -13., pal.soft);

            let at = r.left() + r.width() * i as f32 / 4.;
            if i > 0 && i < 4 {
                p.vline(at, r.y_range(), Stroke::new(1_f32, tint(pal.line, 120)));
            }
            let age = (seconds * (4 - i) as f32 / 4.).round() as u64;
            let tick = match age {
                0 => "Now".to_owned(),
                1..=59 => format!("−{age} s"),
                _ if age.is_multiple_of(60) => format!("−{} min", age / 60),
                _ => format!("−{}:{:02}", age / 60, age % 60),
            };
            let align = match i {
                0 => LEFT,
                4 => RIGHT,
                _ => MID,
            };
            txt(p, at, r.bottom() + 17., align, tick, -13., pal.soft);
        }
        let single = [(channel, tab)];
        let series: &[(usize, Tab)] = if tab == Tab::Home {
            &[(0, Tab::Cpu), (1, Tab::Ram)]
        } else {
            &single
        };
        for &(index, metric) in series.iter().rev() {
            let points = data
                .iter()
                .rev()
                .map(|(t, v)| pos2(x(*t), y(v.value(tab, index))))
                .collect();
            line(p, points, r.bottom(), metric.color(pal));
        }
        let Some(mouse) = ui.ctx().pointer_hover_pos().filter(|pt| r.contains(*pt)) else {
            return;
        };
        let &&(nearest, reading) = data
            .iter()
            .min_by(|a, b| {
                (x(a.0) - mouse.x)
                    .abs()
                    .total_cmp(&(x(b.0) - mouse.x).abs())
            })
            .unwrap();
        let at = x(nearest);
        if (at - mouse.x).abs() > (r.width() / seconds * 0.6).max(12.) {
            return;
        }
        p.vline(at, r.y_range(), Stroke::new(1_f32, pal.soft));
        let age = end.duration_since(nearest).as_secs();
        let mut text = if age == 0 {
            "Now".to_owned()
        } else {
            format!("−{}", duration(age))
        };
        for &(index, metric) in series {
            let value = reading.value(tab, index);
            let point = pos2(at, y(value));
            p.circle_filled(point, 5., pal.panel);
            p.circle_filled(point, 3.5, metric.color(pal));
            text.push_str("     ");
            if tab == Tab::Home {
                text.push_str(metric.label());
                text.push(' ');
            }
            text.push_str(&value_text(tab, value));
        }
        let g = p.layout_no_wrap(text, face(14.), pal.text);
        let w = g.size().x + 20.;
        let left = if at + w + 10. > r.right() {
            at - w - 10.
        } else {
            at + 10.
        };
        let tooltip = rect(left.min(r.right() - w).max(r.left()), r.top() + 5., w, 28.);
        p.rect(
            tooltip,
            5.,
            pal.panel,
            Stroke::new(1_f32, pal.line),
            StrokeKind::Inside,
        );
        p.galley(tooltip.center() - g.size() * 0.5, g, pal.text);
    }

    pub fn detail(&self, ui: &Ui, r: Rect, tab: Tab, s: &Sample, span: &mut u32) {
        let pal = palette(ui.ctx());
        let p = ui.painter();
        panel(p, r);
        let x = r.left() + 20.;
        let y = r.top();
        if tab == Tab::Home {
            let reading = Reading::new(s);
            for (index, metric) in [Tab::Cpu, Tab::Ram].into_iter().enumerate() {
                let left = x + index as f32 * 176.;
                p.circle_filled(pos2(left + 5., y + 30.), 5., metric.color(pal));
                let label = txt(p, left + 18., y + 30., LEFT, metric.label(), 15., pal.soft);
                txt(
                    p,
                    label.right() + 10.,
                    y + 29.,
                    LEFT,
                    pct(reading.usage[index] as f32),
                    23.,
                    pal.text,
                );
            }
            range_selector(ui, rect(r.right() - 180., y + 14., 160., 32.), span);
            self.plot(
                ui,
                rect(x, y + 66., r.width() - 44., r.height() - 84.),
                tab,
                *span,
                0,
                s.total,
            );
            return;
        }
        let side = (r.width() * 0.32).clamp(280., 425.);
        let divider = r.right() - side;
        let c = tab.color(pal);
        let selector = rect(divider - 176., y + 14., 160., 32.);
        range_selector(ui, selector, span);
        let mut channel = 0;
        if matches!(tab, Tab::Disk | Tab::Net) {
            let id = ui.id().with(("channel", tab as u8));
            channel = ui.data(|d| d.get_temp::<usize>(id).unwrap_or_default());
            let labels = if tab == Tab::Disk {
                ["Read", "Write"]
            } else {
                ["Download", "Upload"]
            };
            let options = rect(x, y + 14., 178., 32.);
            p.rect_filled(options, 7., pal.bg);
            for (i, label) in labels.into_iter().enumerate() {
                let b = rect(x + 2. + i as f32 * 87., y + 16., 87., 28.);
                if hit(ui, b, ("channel", i)).clicked() {
                    channel = i;
                    ui.data_mut(|d| d.insert_temp(id, i));
                    ui.ctx().request_repaint();
                }
                if channel == i {
                    p.rect_filled(b, 6., pal.high);
                }
                txt(
                    p,
                    b.center().x,
                    b.center().y,
                    MID,
                    label,
                    14.,
                    if channel == i { c } else { pal.soft },
                );
            }
            if selector.left() - options.right() > 112. {
                txt(
                    p,
                    options.right() + 12.,
                    y + 30.,
                    LEFT,
                    rate(Reading::new(s).value(tab, channel)),
                    16.,
                    pal.text,
                );
            }
        } else {
            let value = if tab == Tab::Cpu {
                pct(s.cpu)
            } else {
                ram(s.used)
            };
            txt(p, x, y + 30., LEFT, value, 25., c);
        }
        self.plot(
            ui,
            rect(x, y + 68., divider - x - 24., r.height() - 86.),
            tab,
            *span,
            channel,
            s.total,
        );
        p.vline(
            divider,
            y + 18. ..=r.bottom() - 18.,
            Stroke::new(1_f32, pal.line),
        );
        let left = divider + 22.;
        let right = r.right() - 22.;
        let width = right - left;
        let stat = |row: f32, label: &str, value: String| {
            txt(p, left, y + row, LEFT, label, -13.5, pal.soft);
            txt(p, right, y + row, RIGHT, value, 14., pal.text);
        };
        match tab {
            Tab::Cpu => {
                txt(p, left, y + 28., LEFT, "Usage by core", 15., pal.text);
                txt(
                    p,
                    right,
                    y + 28.,
                    RIGHT,
                    format!("{} cores", s.cores.len()),
                    -12.,
                    pal.soft,
                );
                let columns = s.cores.len().div_ceil(12).clamp(2, 4);
                let n = s.cores.len().div_ceil(columns).max(1);
                let step = ((r.height() - 59.) / n as f32).min(30.);
                let bw = (width + 12.) / columns as f32 - 12.;
                for (i, load) in s.cores.iter().enumerate() {
                    let x = left + (i / n) as f32 * (bw + 12.);
                    let y = y + 50. + (i % n) as f32 * step + step / 2.;
                    txt(p, x, y, LEFT, format!("{:02}", i + 1), 11., pal.dim);
                    if bw >= 75. {
                        bar(
                            p,
                            rect(x + 20., y - 2.5, bw - 57., 5.),
                            *load / 100.,
                            pal.green,
                        );
                    }
                    txt(p, x + bw, y, RIGHT, format!("{load:.0}%"), 11.5, pal.soft);
                }
            }
            Tab::Ram => {
                stat(31., "RAM used", ram(s.used));
                bar(
                    p,
                    rect(left, y + 53., width, 7.),
                    s.used as f32 / s.total.max(1) as f32,
                    c,
                );
                stat(87., "Available", ram(s.total.saturating_sub(s.used)));
                stat(119., "Total RAM", ram(s.total));
                p.hline(left..=right, y + 145., Stroke::new(1_f32, pal.line));
                stat(171., "Swap used", ram(s.swap_used));
                stat(203., "Swap allocated", ram(s.swap_total));
            }
            Tab::Disk => {
                let used = s.disk_total.saturating_sub(s.disk_free);
                stat(31., "Space used", bytes(used));
                bar(
                    p,
                    rect(left, y + 53., width, 7.),
                    used as f32 / s.disk_total.max(1) as f32,
                    c,
                );
                stat(87., "Available", bytes(s.disk_free));
                stat(119., "Capacity", bytes(s.disk_total));
                p.hline(left..=right, y + 145., Stroke::new(1_f32, pal.line));
                txt(
                    p,
                    left,
                    y + 172.,
                    LEFT,
                    "Space on the macOS Data volume",
                    -13.,
                    pal.soft,
                );
                txt(
                    p,
                    left,
                    y + 202.,
                    LEFT,
                    "Rates cover accessible processes only.",
                    -13.,
                    pal.soft,
                );
            }
            Tab::Net => {
                txt(p, left, y + 30., LEFT, "Network traffic", 15., pal.text);
                stat(70., "Download", rate(s.download));
                stat(101., "Upload", rate(s.upload));
                p.hline(left..=right, y + 129., Stroke::new(1_f32, pal.line));
                txt(
                    p,
                    left,
                    y + 159.,
                    LEFT,
                    "Totals include only en* and pdp_ip*.",
                    -13.,
                    pal.soft,
                );
                txt(
                    p,
                    left,
                    y + 190.,
                    LEFT,
                    "VPN tunnels appear separately.",
                    -13.,
                    pal.soft,
                );
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chart_switches_between_input_and_output_without_combining_rates() {
        let reading = Reading::new(&Sample {
            cpu: 35.,
            used: 3 << 30,
            total: 8 << 30,
            read: 10.,
            write: 30.,
            download: 500.,
            upload: 25.,
            ..Default::default()
        });
        assert_eq!(reading.value(Tab::Home, 0), 35.);
        assert_eq!(reading.value(Tab::Home, 1), 37.5);
        assert_eq!(reading.value(Tab::Cpu, 0), 35.);
        assert_eq!(reading.value(Tab::Ram, 0), (3_u64 << 30) as f64);
        assert_eq!(reading.value(Tab::Disk, 0), 10.);
        assert_eq!(reading.value(Tab::Disk, 1), 30.);
        assert_eq!(reading.value(Tab::Net, 0), 500.);
        assert_eq!(reading.value(Tab::Net, 1), 25.);
    }

    #[test]
    fn history_evicts_expired_samples_after_a_gap() {
        let start = Instant::now();
        let mut history = History::default();
        for seconds in [0, 1, 2, 902] {
            history.push(start + Duration::from_secs(seconds), &Sample::default());
        }
        assert_eq!(history.0.len(), 2);
        assert_eq!(history.0[0].0, start + Duration::from_secs(2));
        assert_eq!(history.0[1].0, start + Duration::from_secs(902));
    }

    #[test]
    fn chart_includes_boundary_but_excludes_older_fractions() {
        for span in [60, 300, 900] {
            let start = Instant::now();
            let boundary = start + Duration::from_millis(900);
            let end = boundary + Duration::from_secs(span.into());
            let mut history = History::default();
            for time in [start, boundary, end] {
                history.push(time, &Sample::default());
            }
            let samples = history.window(end, span);
            assert_eq!(samples.len(), 2);
            assert_eq!(samples[1].0, boundary);
        }
    }
}
