use crate::{metrics::Sample, ui::*};
use eframe::egui::*;
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

#[derive(Default, Clone)]
pub struct History(VecDeque<(Instant, [f64; 6])>);
impl History {
    pub fn push(&mut self, now: Instant, s: &Sample) {
        self.0.push_back((
            now,
            [
                s.cpu as f64,
                s.used as f64,
                s.read,
                s.write,
                s.download,
                s.upload,
            ],
        ));
        while self
            .0
            .front()
            .is_some_and(|(t, _)| now.duration_since(*t) > Duration::from_secs(900))
        {
            self.0.pop_front();
        }
    }
}

fn line(p: &Painter, points: Vec<Pos2>, bottom: f32, c: Color32) {
    let mut mesh = Mesh::default();
    for (i, pt) in points.iter().enumerate() {
        mesh.colored_vertex(*pt, tint(c, 55));
        mesh.colored_vertex(pos2(pt.x, bottom), tint(c, 0));
        if i > 0 {
            let k = (i * 2) as u32;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k + 1, k);
        }
    }
    p.add(mesh);
    if let Some(last) = points.last() {
        p.circle_filled(*last, 5., tint(c, 42));
        p.circle_filled(*last, 2.6, c);
    }
    p.add(Shape::line(points, Stroke::new(1.9_f32, c)));
}

impl History {
    fn window(&self, end: Instant, span: u32) -> Vec<&(Instant, [f64; 6])> {
        let limit = Duration::from_secs(span.into());
        self.0
            .iter()
            .rev()
            .take_while(|(t, _)| end.duration_since(*t) <= limit)
            .collect()
    }
    fn plot(&self, ui: &Ui, area: Rect, tab: Tab, span: u32, s: &Sample, large: bool) {
        let Some((end, _)) = self.0.back() else {
            return;
        };
        let pal = palette(ui.ctx());
        let p = ui.painter();
        let data = self.window(*end, span);
        let (i, dual) = match tab {
            Tab::Cpu => (0, false),
            Tab::Ram => (1, false),
            Tab::Disk => (2, true),
            Tab::Net => (4, true),
            _ => unreachable!(),
        };
        let max = match tab {
            Tab::Cpu => 100.,
            Tab::Ram => s.total.max(1) as f64,
            _ => {
                data.iter()
                    .map(|(_, v)| v[i].max(v[i + 1]))
                    .fold(1., f64::max)
                    * 1.12
            }
        };
        let format = |v: f64| match tab {
            Tab::Cpu => pct(v as f32),
            Tab::Ram => ram(v as u64),
            _ => rate(v),
        };
        let mut r = area;
        let seconds = end
            .duration_since(data.last().unwrap().0)
            .as_secs_f32()
            .ceil()
            .clamp(4., span as f32);
        if large {
            r.min.x += 90.;
            r.max.y -= 22.;
            for k in 0..=2 {
                let y = r.bottom() - r.height() * k as f32 / 2.;
                p.hline(r.x_range(), y, Stroke::new(1_f32, pal.line));
                txt(
                    p,
                    r.left() - 12.,
                    y,
                    RIGHT,
                    format(max * k as f64 / 2.),
                    -11.5,
                    pal.dim,
                );
                let x = r.left() + r.width() * k as f32 / 2.;
                let label = if k == 2 {
                    "Now".into()
                } else {
                    format!("−{}", duration(seconds as u64 * (2 - k) / 2))
                };
                txt(
                    p,
                    x,
                    r.bottom() + 16.,
                    [LEFT, MID, RIGHT][k as usize],
                    label,
                    -11.5,
                    pal.dim,
                );
            }
        }
        let x = |t: Instant| r.right() - r.width() * end.duration_since(t).as_secs_f32() / seconds;
        for offset in (0..=usize::from(dual)).rev() {
            let pts = data
                .iter()
                .rev()
                .map(|(t, v)| {
                    pos2(
                        x(*t),
                        r.bottom() - r.height() * (v[i + offset] / max).clamp(0., 1.) as f32,
                    )
                })
                .collect();
            line(
                p,
                pts,
                r.bottom(),
                if offset == 0 {
                    tab.color(pal)
                } else {
                    pal.purple
                },
            );
        }
        if large && let Some(mouse) = ui.ctx().pointer_hover_pos().filter(|pt| r.contains(*pt)) {
            let &&(nearest, v) = data
                .iter()
                .min_by(|a, b| {
                    (x(a.0) - mouse.x)
                        .abs()
                        .total_cmp(&(x(b.0) - mouse.x).abs())
                })
                .unwrap();
            let at = x(nearest);
            if (at - mouse.x).abs() > 12. {
                return;
            }
            p.vline(at, r.y_range(), Stroke::new(1_f32, pal.soft));
            let age = end.duration_since(nearest).as_secs();
            let mut label = format!("−{}    {}", duration(age), format(v[i]));
            if dual {
                label += &format!("  /  {}", format(v[i + 1]));
            }
            let g = p.layout_no_wrap(label, face(12.), pal.text);
            let start = (at + 8.).min(r.right() - g.size().x - 14.);
            p.rect_filled(rect(start, r.top(), g.size().x + 14., 24.), 5., pal.bg);
            p.galley(pos2(start + 7., r.top() + 2.), g, pal.text);
        }
    }
    pub fn overview(&self, ui: &Ui, r: Rect, s: &Sample) -> Option<Tab> {
        let pal = palette(ui.ctx());
        let p = ui.painter();
        let mut clicked = None;
        let side = (r.width() * 0.32).clamp(320., 460.);
        let scope = r.with_max_x(r.right() - side - 12.);
        let ink = Color32::from_rgb(16, 44, 68);
        let mint = Color32::from_rgb(79, 237, 201);
        let rose = Color32::from_rgb(255, 154, 184);
        let pale = Color32::from_rgb(190, 213, 228);
        p.rect_filled(scope, 12., ink);
        let x = scope.left() + 20.;
        let y = scope.top();
        let mem = 100. * s.used as f32 / s.total.max(1) as f32;
        for (i, (tab, value, sub, c)) in [
            (
                Tab::Cpu,
                pct(s.cpu),
                format!("{} logical cores", s.cores.len()),
                mint,
            ),
            (
                Tab::Ram,
                pct(mem),
                format!("{} of {}", ram(s.used), ram(s.total)),
                rose,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let top = y + 9. + i as f32 * 88.;
            let b = rect(x - 11., top, 192., 87.);
            let res = hit(ui, b, ("resource", i));
            if res.hovered() {
                p.rect_filled(b, 8., tint(c, 18));
            }
            if res.clicked() {
                clicked = Some(tab);
            }
            tab.icon(p, pos2(x + 9., top + 15.), c);
            txt(p, x + 26., top + 15., LEFT, tab.label(), 14., c);
            txt(p, x - 1., top + 43., LEFT, value, 29., Color32::WHITE);
            txt(p, x, top + 69., LEFT, sub, -12., pale);
        }
        let graph = Rect::from_min_max(
            pos2(x + 188., y + 24.),
            scope.right_bottom() - vec2(65., 35.),
        );
        for i in 0..=4 {
            let at = graph.bottom() - graph.height() * i as f32 / 4.;
            p.hline(graph.x_range(), at, Stroke::new(1_f32, tint(pale, 44)));
            txt(
                p,
                graph.right() + 11.,
                at,
                LEFT,
                format!("{}%", 25 * i),
                11.,
                pale,
            );
        }
        for i in 0..=8 {
            let at = graph.left() + graph.width() * i as f32 / 8.;
            p.vline(at, graph.y_range(), Stroke::new(1_f32, tint(pale, 22)));
        }
        if let Some((end, _)) = self.0.back() {
            let samples = self.window(*end, 60);
            let span = end
                .duration_since(samples.last().unwrap().0)
                .as_secs_f32()
                .max(1.);
            let xpos = |t: Instant| {
                graph.right() - graph.width() * end.duration_since(t).as_secs_f32() / span
            };
            let load = |v: &[f64; 6], i: usize| {
                if i == 0 {
                    v[0] as f32
                } else {
                    100. * v[1] as f32 / s.total.max(1) as f32
                }
            };
            for (i, c) in [(1, rose), (0, mint)] {
                let points = samples
                    .iter()
                    .rev()
                    .map(|(t, v)| {
                        pos2(
                            xpos(*t),
                            graph.bottom() - graph.height() * load(v, i) / 100.,
                        )
                    })
                    .collect();
                line(p, points, graph.bottom(), c);
            }
            txt(
                p,
                graph.left(),
                graph.bottom() + 18.,
                LEFT,
                format!("−{} s", span.round()),
                11.5,
                pale,
            );
            txt(
                p,
                graph.right(),
                graph.bottom() + 18.,
                RIGHT,
                "Now",
                11.5,
                pale,
            );
            if let Some(cursor) = ui
                .ctx()
                .pointer_hover_pos()
                .filter(|pos| graph.contains(*pos))
            {
                let &&(t, v) = samples
                    .iter()
                    .min_by(|a, b| {
                        (xpos(a.0) - cursor.x)
                            .abs()
                            .total_cmp(&(xpos(b.0) - cursor.x).abs())
                    })
                    .unwrap();
                p.vline(xpos(t), graph.y_range(), Stroke::new(1_f32, Color32::WHITE));
                let bx = (xpos(t) - 91.).clamp(graph.left(), graph.right() - 182.);
                let by = graph.top() + 4.;
                p.rect_filled(rect(bx, by, 182., 27.), 6., pal.panel);
                txt(
                    p,
                    bx + 9.,
                    by + 13.,
                    LEFT,
                    format!("CPU  {}", pct(load(&v, 0))),
                    12.,
                    pal.green,
                );
                txt(
                    p,
                    bx + 173.,
                    by + 13.,
                    RIGHT,
                    format!("RAM  {}", pct(load(&v, 1))),
                    12.,
                    pal.purple,
                );
            }
        }
        let io = r.with_min_x(r.right() - side);
        panel(p, io);
        p.hline(
            io.left() + 18. ..=io.right() - 18.,
            io.center().y,
            Stroke::new(1_f32, pal.line),
        );
        for (i, (tab, a, b, first, second)) in [
            (Tab::Disk, "Read", "Write", s.read, s.write),
            (Tab::Net, "Download", "Upload", s.download, s.upload),
        ]
        .into_iter()
        .enumerate()
        {
            let x = io.left() + 18.;
            let y = io.top() + i as f32 * io.height() / 2.;
            let response = hit(ui, rect(io.left(), y, side, io.height() / 2.), ("io", i));
            if response.clicked() {
                clicked = Some(tab);
            }
            if response.hovered() {
                p.rect_filled(response.rect, 10., tint(tab.color(pal), 12));
            }
            tab.icon(p, pos2(x + 9., y + 22.), tab.color(pal));
            txt(p, x + 27., y + 22., LEFT, tab.label(), 15., pal.text);
            for (j, (title, value, color)) in [(a, first, tab.color(pal)), (b, second, pal.purple)]
                .into_iter()
                .enumerate()
            {
                let cy = y + 49. + j as f32 * 23.;
                p.circle_filled(pos2(x + 3., cy), 3., color);
                txt(p, x + 13., cy, LEFT, title, -12.5, pal.soft);
                txt(p, x + 177., cy, RIGHT, rate(value), 13.5, pal.text);
            }
            self.plot(
                ui,
                rect(x + 196., y + 23., side - 234., 50.),
                tab,
                60,
                s,
                false,
            );
        }
        clicked
    }
    pub fn detail(&self, ui: &Ui, r: Rect, tab: Tab, s: &Sample, span: &mut u32) {
        let pal = palette(ui.ctx());
        let p = ui.painter();
        panel(p, r);
        let x = r.left() + 20.;
        let y = r.top();
        let side = (r.width() * 0.32).clamp(300., 445.);
        let divider = r.right() - side;
        p.vline(
            divider,
            y + 18. ..=r.bottom() - 18.,
            Stroke::new(1_f32, pal.line),
        );
        let c = tab.color(pal);
        let (first, second) = match tab {
            Tab::Cpu => (format!("CPU   {}", pct(s.cpu)), None),
            Tab::Ram => (format!("RAM   {}", ram(s.used)), None),
            Tab::Disk => (
                format!("Read   {}", rate(s.read)),
                Some(format!("Write   {}", rate(s.write))),
            ),
            Tab::Net => (
                format!("Download   {}", rate(s.download)),
                Some(format!("Upload   {}", rate(s.upload))),
            ),
            _ => unreachable!(),
        };
        p.circle_filled(pos2(x + 4., y + 30.), 4., c);
        let end = txt(p, x + 16., y + 30., LEFT, first, 15., pal.text).right();
        if let Some(label) = second {
            p.circle_filled(pos2(end + 22., y + 30.), 4., pal.purple);
            txt(p, end + 34., y + 30., LEFT, label, 15., pal.text);
        }
        for (i, t) in [60, 300, 900].into_iter().enumerate() {
            let b = rect(divider - 191. + i as f32 * 57., y + 16., 55., 28.);
            let res = hit(ui, b, ("span", t));
            if res.clicked() {
                *span = t;
            }
            if t == *span || res.hovered() {
                p.rect_filled(b, 7., pal.high);
            }
            txt(
                p,
                b.center().x,
                b.center().y,
                MID,
                format!("{} min", t / 60),
                12.,
                if t == *span { pal.text } else { pal.dim },
            );
        }
        self.plot(
            ui,
            rect(x - 9., y + 64., divider - x - 18., r.height() - 80.),
            tab,
            *span,
            s,
            true,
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
                let n = s.cores.len().div_ceil(2).max(1);
                let step = ((r.height() - 59.) / n as f32).min(30.);
                for (i, load) in s.cores.iter().enumerate() {
                    let x = left + (i / n) as f32 * (width + 18.) / 2.;
                    let y = y + 50. + (i % n) as f32 * step + step / 2.;
                    let bw = (width - 18.) / 2.;
                    txt(p, x, y, LEFT, format!("{:02}", i + 1), 11., pal.dim);
                    bar(
                        p,
                        rect(x + 20., y - 2.5, bw - 61., 5.),
                        *load / 100.,
                        pal.green,
                    );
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
