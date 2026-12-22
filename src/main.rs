mod charts;
mod icons;
mod metrics;
mod model;
mod table;
mod ui;
use crate::{
    charts::History,
    metrics::{Collector, Proc, Sample},
    model::{List, Sort},
    ui::*,
};
use eframe::egui::*;
use std::{
    collections::HashMap,
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};

fn main() -> eframe::Result {
    let viewport = ViewportBuilder::default()
        .with_title("Pulse")
        // Let macOS keep the bundle icon instead of replacing it with the egui logo.
        .with_icon(IconData::default())
        .with_titlebar_shown(false)
        .with_title_shown(false)
        .with_fullsize_content_view(true)
        .with_inner_size([1190., 793.])
        .with_min_inner_size([970., 625.]);
    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "Pulse",
        options,
        Box::new(|cc| Ok(Box::new(Pulse::new(cc.egui_ctx.clone())))),
    )
}

fn read_theme(path: &std::path::Path) -> Theme {
    match std::fs::read_to_string(path).as_deref().map(str::trim) {
        Ok("light") => Theme::Light,
        _ => Theme::Dark,
    }
}
fn save_theme(path: &std::path::Path, theme: Theme) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(
        path,
        match theme {
            Theme::Light => "light",
            Theme::Dark => "dark",
        },
    )
}
struct Pulse {
    theme_file: Option<std::path::PathBuf>,
    tab: Tab,
    data: Sample,
    history: History,
    frozen: Option<History>,
    span: u32,
    rx: Receiver<(Instant, Sample)>,
    paused: bool,
    list: List,
    icons: HashMap<String, Option<TextureHandle>>,
    selected: Option<Proc>,
    focus_requested: bool,
    search_focus: bool,
    reset_scroll: bool,
    user: String,
    error: bool,
}
impl Pulse {
    fn new(ctx: Context) -> Self {
        setup(&ctx);
        let theme_file = std::env::var_os("HOME").map(|home| {
            std::path::PathBuf::from(home)
                .join("Library/Application Support/local.monitor.pulse/theme")
        });
        if let Some(file) = &theme_file {
            ctx.set_theme(read_theme(file));
        }
        let (tx, rx) = mpsc::sync_channel(1);
        thread::spawn(move || {
            let mut collector = Collector::new();
            collector.sample();
            thread::sleep(Duration::from_millis(330));
            loop {
                let t = Instant::now();
                let data = collector.sample();
                if tx.send((t, data)).is_err() {
                    break;
                }
                ctx.request_repaint();
                thread::sleep(Duration::from_secs(1).saturating_sub(t.elapsed()));
            }
        });
        let mut app = Self::with_receiver(rx);
        app.theme_file = theme_file;
        app
    }
    fn with_receiver(rx: Receiver<(Instant, Sample)>) -> Self {
        Self {
            theme_file: None,
            tab: Tab::Home,
            data: Sample::default(),
            history: History::default(),
            frozen: None,
            span: 60,
            rx,
            paused: false,
            list: List::default(),
            icons: HashMap::new(),
            selected: None,
            focus_requested: false,
            search_focus: false,
            reset_scroll: false,
            user: std::env::var("USER").unwrap_or_default(),
            error: false,
        }
    }
    fn switch(&mut self, tab: Tab) {
        if self.tab == tab {
            return;
        }
        self.tab = tab;
        self.list.sort = match tab {
            Tab::Ram => Sort::Ram,
            Tab::Disk => Sort::Read,
            _ => Sort::Cpu,
        };
        self.list.ascending = false;
        self.reset_scroll = true;
        self.search_focus = false;
        self.list.refresh(&self.data);
    }
    fn toggle(&mut self) {
        if self.data.total == 0 {
            return;
        }
        self.paused = !self.paused;
        self.frozen = self.paused.then(|| self.history.clone());
    }

    fn sidebar(&mut self, ui: &Ui, r: Rect) {
        let p = ui.painter();
        let pal = palette(ui.ctx());
        let x = r.left();
        let y = r.top();
        let right = r.right();
        p.rect_filled(r, 0., pal.panel);
        p.vline(right, r.y_range(), Stroke::new(1_f32, pal.line));
        let logo = pos2(x + 33., y + 59.);
        p.add(Shape::line(
            [
                (-14., 0.),
                (-8., 0.),
                (-4., -10.),
                (1., 10.),
                (6., -5.),
                (9., 0.),
                (14., 0.),
            ]
            .map(|(a, b)| logo + vec2(a, b))
            .to_vec(),
            Stroke::new(2.6_f32, pal.green),
        ));
        txt(p, x + 57., logo.y, LEFT, "Pulse", 24., pal.text);
        let s = &self.data;
        let mut next = None;
        let height = ((r.height() - 229.) / 4.).clamp(94., 118.);
        let mut top = y + 94.;
        for (i, tab) in Tab::ALL.into_iter().enumerate() {
            let home = tab == Tab::Home;
            let h = if home { 44. } else { height - 4. };
            let b = rect(x + 10., top, r.width() - 20., h);
            top += h + 4.;
            let response = hit(ui, b, ("tab", i));
            if response.clicked() {
                next = Some(tab);
            }
            let active = tab == self.tab;
            let color = tab.color(pal);
            if active || response.hovered() {
                p.rect_filled(b, 9., if active { tint(color, 28) } else { pal.high });
            }
            response.on_hover_text(format!("{}    ⌘{}", tab.label(), i + 1));
            let cy = b.top() + 22.;
            tab.icon(
                p,
                pos2(x + 33., cy),
                if home && !active { pal.soft } else { color },
            );
            txt(
                p,
                x + 51.,
                cy,
                LEFT,
                tab.label(),
                16.,
                if active { color } else { pal.text },
            );
            if home || s.total == 0 {
                continue;
            }
            let left = x + 24.;
            let end = right - 24.;
            let row_y = cy + (h - 26.) * 0.44;
            match tab {
                Tab::Cpu | Tab::Ram => {
                    let cpu = tab == Tab::Cpu;
                    let fraction = if cpu {
                        s.cpu / 100.
                    } else {
                        s.used as f32 / s.total as f32
                    };
                    let value = if cpu { pct(s.cpu) } else { ram(s.used) };
                    txt(p, left, row_y, LEFT, value, 24., pal.text);
                    if !cpu && r.width() >= 220. {
                        txt(
                            p,
                            end,
                            row_y + 3.,
                            RIGHT,
                            pct(fraction * 100.),
                            -14.,
                            pal.soft,
                        );
                    }
                    bar(
                        p,
                        rect(left, b.bottom() - 14., end - left, 5.),
                        fraction,
                        color,
                    );
                }
                Tab::Disk | Tab::Net => {
                    let rates = if tab == Tab::Disk {
                        [("Read", s.read), ("Write", s.write)]
                    } else {
                        [("Download", s.download), ("Upload", s.upload)]
                    };
                    for (j, (name, value)) in rates.into_iter().enumerate() {
                        let yy = row_y + (j as f32 - 0.5) * 24.;
                        txt(p, left, yy, LEFT, name, -14., pal.soft);
                        txt(p, end, yy, RIGHT, rate(value), 14., pal.text);
                    }
                }
                Tab::Home => unreachable!(),
            }
        }
        if let Some(tab) = next {
            self.switch(tab);
        }
        if self.data.total > 0 {
            let cy = r.bottom() - 56.;
            p.rect_stroke(
                rect(x + 24., cy - 8., 20., 14.),
                2.,
                Stroke::new(1.5_f32, pal.soft),
                StrokeKind::Middle,
            );
            p.hline(x + 21. ..=x + 47., cy + 9., Stroke::new(1.6_f32, pal.soft));
            clipped(
                p,
                x + 58.,
                cy - 4.,
                r.width() - 70.,
                &self.data.chip,
                14.,
                pal.text,
            );
            txt(p, x + 58., cy + 15., LEFT, &self.data.os, -12., pal.dim);
        }
    }

    fn header(&mut self, ui: &Ui, r: Rect) {
        let p = ui.painter();
        let pal = palette(ui.ctx());
        let cy = r.center().y;
        let right = r.right();
        let drag = ui.interact(r, Id::new("titlebar"), Sense::click_and_drag());
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(
                !ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false)),
            ));
        }
        let title = txt(p, r.left(), cy, LEFT, self.tab.label(), 25., pal.text);
        if self.data.total > 0 {
            txt(
                p,
                title.right() + 18.,
                cy + 2.,
                LEFT,
                format!(
                    "{} processes   ·   Uptime {}",
                    self.data.processes.len(),
                    duration(self.data.uptime)
                ),
                -14.,
                pal.soft,
            );
        }
        let (status, color) = if self.error {
            ("Unavailable", pal.orange)
        } else if self.paused {
            ("Paused", pal.orange)
        } else if self.data.total == 0 {
            ("Sampling…", pal.dim)
        } else {
            ("Live", pal.green)
        };
        let status_label = txt(p, right - 169., cy, RIGHT, status, 13., pal.soft);
        p.circle_filled(pos2(status_label.left() - 10., cy), 3.7, color);
        let b = rect(right - 146., cy - 16., 32., 32.);
        let dark = ui.ctx().theme() == Theme::Dark;
        let toggle = hit(ui, b, "theme").on_hover_text(if dark {
            "Switch to light mode"
        } else {
            "Switch to dark mode"
        });
        let fill = if toggle.hovered() {
            pal.high
        } else {
            pal.panel
        };
        p.rect(
            b,
            8.,
            fill,
            Stroke::new(1_f32, pal.line),
            StrokeKind::Inside,
        );
        let center = b.center();
        if dark {
            let stroke = Stroke::new(1.5_f32, pal.soft);
            p.circle_stroke(center, 4., stroke);
            for k in 0..8 {
                let v = Vec2::angled(k as f32 * std::f32::consts::FRAC_PI_4);
                p.line_segment([center + v * 6.6, center + v * 8.6], stroke);
            }
        } else {
            p.circle_filled(center, 8., pal.soft);
            p.circle_filled(center + vec2(3.5, -3.5), 7.4, fill);
        }
        if toggle.clicked() {
            let theme = if dark { Theme::Light } else { Theme::Dark };
            ui.ctx().set_theme(theme);
            if let Some(path) = &self.theme_file
                && let Err(error) = save_theme(path, theme)
            {
                eprintln!("Could not save the Pulse theme: {error}");
            }
            ui.ctx().request_repaint();
        }
        let b = rect(right - 104., cy - 16., 104., 32.);
        let response = hit(ui, b, "pause").on_hover_text(if self.paused {
            "Resume (Space)"
        } else {
            "Pause display (Space)"
        });
        p.rect(
            b,
            8.,
            if response.hovered() {
                pal.high
            } else {
                pal.panel
            },
            Stroke::new(1_f32, pal.line),
            StrokeKind::Inside,
        );
        let mid = pos2(b.left() + 21., cy);
        if self.paused {
            p.add(Shape::convex_polygon(
                vec![
                    mid + vec2(-4., -6.),
                    mid + vec2(6., 0.),
                    mid + vec2(-4., 6.),
                ],
                pal.green,
                Stroke::NONE,
            ));
        } else {
            for d in [-3., 3.] {
                p.rect_filled(
                    Rect::from_center_size(mid + vec2(d, 0.), vec2(3., 12.)),
                    1.,
                    pal.text,
                );
            }
        }
        txt(
            p,
            b.left() + 36.,
            cy,
            LEFT,
            if self.paused { "Resume" } else { "Pause" },
            14.,
            pal.text,
        );
        if response.clicked() {
            self.toggle();
        }
    }

    fn network(&self, ui: &mut Ui, r: Rect) {
        let pal = palette(ui.ctx());
        let p = ui.painter();
        panel(p, r);
        let x = r.left() + 21.;
        let y = r.top();
        let w = r.width() - 42.;
        txt(p, x, y + 29., LEFT, "Network interfaces", 18., pal.text);
        txt(
            p,
            x + w,
            y + 29.,
            RIGHT,
            "Rates and totals by interface",
            -12.5,
            pal.soft,
        );
        p.hline(x..=x + w, y + 52., Stroke::new(1_f32, pal.line));
        let cols = [0., 0.38, 0.57, 0.78, 1.];
        for (i, label) in [
            "Interface",
            "Download",
            "Upload",
            "Total received",
            "Total sent",
        ]
        .iter()
        .enumerate()
        {
            txt(
                p,
                x + w * cols[i],
                y + 75.,
                if i == 0 { LEFT } else { RIGHT },
                label,
                13.,
                pal.soft,
            );
        }
        if self.data.interfaces.is_empty() {
            txt(
                p,
                r.center().x,
                r.center().y,
                MID,
                "No active interfaces",
                15.,
                pal.soft,
            );
            return;
        }
        let mut child =
            ui.new_child(UiBuilder::new().max_rect(rect(x, y + 94., w + 14., r.height() - 106.)));
        ScrollArea::vertical().id_salt("network").show_rows(
            &mut child,
            38.,
            self.data.interfaces.len(),
            |ui, range| {
                for i in range {
                    let (_, r) = ui.allocate_space(vec2(w, 38.));
                    let p = ui.painter();
                    p.hline(x..=x + w, r.top(), Stroke::new(1_f32, pal.line));
                    let net = &self.data.interfaces[i];
                    let cy = r.center().y;
                    let label = if net.name.starts_with("utun") {
                        format!("{}   ·   Tunnel", net.name)
                    } else {
                        net.name.clone()
                    };
                    txt(p, x, cy, LEFT, label, 14., pal.text);
                    for (j, val) in [
                        rate(net.download),
                        rate(net.upload),
                        bytes(net.received),
                        bytes(net.sent),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        numeric(
                            p,
                            x + w * cols[j + 1],
                            cy,
                            RIGHT,
                            val,
                            12.5,
                            [pal.orange, pal.purple, pal.text, pal.text][j],
                        );
                    }
                }
            },
        );
    }

    fn keys(&mut self, ctx: &Context) {
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.selected.take().is_none() {
                self.list.query.clear();
                self.list.refresh(&self.data);
                self.reset_scroll = true;
            }
        } else if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
            if self.tab == Tab::Net {
                self.switch(Tab::Home);
            }
            self.focus_requested = true;
        } else if !ctx.wants_keyboard_input() && ctx.input(|i| i.key_pressed(Key::Space)) {
            self.toggle();
        }
        for (i, key) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5]
            .into_iter()
            .enumerate()
        {
            if ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, key)) {
                self.switch(Tab::ALL[i]);
            }
        }
    }
}

impl eframe::App for Pulse {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.render(ctx);
    }
}
impl Pulse {
    fn render(&mut self, ctx: &Context) {
        self.keys(ctx);
        match self.rx.try_recv() {
            Ok((time, s)) => {
                self.history.push(time, &s);
                if !self.paused {
                    self.data = s;
                    self.list.refresh(&self.data);
                }
            }
            Err(mpsc::TryRecvError::Disconnected) => self.error = true,
            _ => {}
        }
        let pal = palette(ctx);
        CentralPanel::default()
            .frame(Frame::NONE.fill(pal.bg))
            .show(ctx, |ui| {
                let r = ui.max_rect();
                let rail = (r.width() * 0.19).clamp(202., 232.);
                let x = r.left() + rail + 22.;
                let w = r.width() - rail - 44.;
                self.sidebar(ui, r.with_max_x(r.left() + rail));
                self.header(ui, rect(x, r.top(), w, 68.));
                if self.data.total == 0 {
                    txt(
                        ui.painter(),
                        x + w / 2.,
                        r.center().y,
                        MID,
                        if self.error {
                            "System metrics unavailable"
                        } else {
                            "Reading system metrics…"
                        },
                        16.,
                        pal.soft,
                    );
                    return;
                }
                let height = if self.tab == Tab::Home { 204. } else { 234. };
                let area = rect(x, r.top() + 68., w, height);
                let history = self.frozen.as_ref().unwrap_or(&self.history);
                history.detail(ui, area, self.tab, &self.data, &mut self.span);
                let top = area.bottom() + 16.;
                let body = rect(x, top, w, r.bottom() - top - 20.);
                if self.tab == Tab::Net {
                    self.network(ui, body);
                } else {
                    self.table(ui, body);
                }
            });
        self.inspector(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_shortcut_leaves_network_and_escape_closes_details_before_clearing_search() {
        let ctx = Context::default();
        let (_tx, rx) = mpsc::channel();
        let mut app = Pulse::with_receiver(rx);
        app.list.query = "helper".into();
        let press = |app: &mut Pulse, key, modifiers| {
            let input = RawInput {
                events: vec![Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                }],
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.keys(ctx));
        };
        press(&mut app, Key::Num5, Modifiers::COMMAND);
        assert!(app.tab == Tab::Net);
        press(&mut app, Key::F, Modifiers::COMMAND);
        assert!(app.tab == Tab::Home && app.focus_requested);
        app.selected = Some(Proc::default());
        press(&mut app, Key::Escape, Modifiers::NONE);
        assert!(app.selected.is_none());
        assert_eq!(app.list.query, "helper");
        press(&mut app, Key::Escape, Modifiers::NONE);
        assert!(app.list.query.is_empty());
    }

    #[test]
    fn pause_ignores_startup_and_resumes_with_the_next_sample() {
        let ctx = Context::default();
        setup(&ctx);
        let (tx, rx) = mpsc::channel();
        let mut app = Pulse::with_receiver(rx);
        let sample = |app: &mut Pulse, cpu| {
            tx.send((
                Instant::now(),
                Sample {
                    total: 1024,
                    cpu,
                    ..Default::default()
                },
            ))
            .unwrap();
            let _ = ctx.run(RawInput::default(), |ctx| app.render(ctx));
        };
        app.toggle();
        assert!(!app.paused);
        sample(&mut app, 15.);
        app.toggle();
        sample(&mut app, 60.);
        assert_eq!(app.data.cpu, 15.);
        assert!(app.frozen.is_some());
        app.toggle();
        sample(&mut app, 25.);
        assert_eq!(app.data.cpu, 25.);
        assert!(app.frozen.is_none());
    }

    #[test]
    fn overview_has_two_history_lines_and_each_detail_has_one() {
        let ctx = Context::default();
        setup(&ctx);
        let (_tx, rx) = mpsc::channel();
        let mut app = Pulse::with_receiver(rx);
        app.data.total = 8 << 30;
        let start = Instant::now();
        for second in 0..17 {
            app.history
                .push(start + Duration::from_secs(second), &app.data);
        }
        for theme in [Theme::Light, Theme::Dark] {
            ctx.set_theme(theme);
            for tab in Tab::ALL {
                app.switch(tab);
                let input = RawInput {
                    screen_rect: Some(rect(0., 0., 970., 625.)),
                    ..Default::default()
                };
                let out = ctx.run(input, |ctx| app.render(ctx));
                let lines = out
                    .shapes
                    .iter()
                    .filter(|s| matches!(&s.shape, Shape::Path(path) if path.points.len() == 17))
                    .count();
                assert_eq!(
                    lines,
                    if tab == Tab::Home { 2 } else { 1 },
                    "{}",
                    tab.label()
                );
            }
        }
    }

    #[test]
    fn remembers_theme() {
        let path = std::env::temp_dir().join(format!("pulse-theme-{}", std::process::id()));
        assert_eq!(read_theme(&path), Theme::Dark);
        for theme in [Theme::Light, Theme::Dark] {
            save_theme(&path, theme).unwrap();
            assert_eq!(read_theme(&path), theme);
        }
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn interact_with_live_table() {
        let ctx = Context::default();
        setup(&ctx);
        let (tx, rx) = mpsc::channel();
        let mut app = Pulse::with_receiver(rx);
        let sample = Sample {
            total: 1_000_000_000,
            processes: vec![
                Proc {
                    pid: 20,
                    name: "alpha".into(),
                    path: "/bin/alpha".into(),
                    cpu: 40.,
                    ram: 100,
                    measured: true,
                    ..Default::default()
                },
                Proc {
                    pid: 32,
                    name: "beta".into(),
                    path: "/bin/beta".into(),
                    cpu: 5.,
                    ram: 900,
                    measured: true,
                    ..Default::default()
                },
                Proc {
                    pid: 40,
                    name: "alpha".into(),
                    path: "/bin/alpha".into(),
                    cpu: 2.,
                    ram: 150,
                    measured: true,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        tx.send((Instant::now(), sample.clone())).unwrap();
        let frame = |app: &mut Pulse, events| {
            let input = RawInput {
                screen_rect: Some(rect(0., 0., 1190., 793.)),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.render(ctx));
        };
        let click = |app: &mut Pulse, x, y| {
            let pos = pos2(x, y);
            for pressed in [true, false] {
                frame(
                    app,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
            }
            frame(app, vec![]);
        };
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        assert_eq!(ctx.theme(), Theme::Dark);
        click(&mut app, 1038., 34.);
        assert_eq!(ctx.theme(), Theme::Light);
        click(&mut app, 1038., 34.);
        assert_eq!(ctx.theme(), Theme::Dark);
        assert_eq!(app.list.rows.len(), 2);
        click(&mut app, 348., 396.);
        assert_eq!(app.list.rows.len(), 4);
        click(&mut app, 348., 440.);
        assert_eq!(app.selected.as_ref().unwrap().pid, 20);
        app.selected = None;
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        click(&mut app, 796., 359.);
        assert_eq!(app.list.rows[0].proc.pid, 32);
        click(&mut app, 1116., 34.);
        assert!(app.paused);
        tx.send((Instant::now(), Sample { cpu: 77., ..sample }))
            .unwrap();
        frame(&mut app, vec![]);
        assert_eq!(app.data.cpu, 0.);
        click(&mut app, 110., 295.);
        assert!(app.tab == Tab::Ram);
        click(&mut app, 110., 175.);
        assert!(app.tab == Tab::Cpu);
        click(&mut app, 1023., 346.);
        frame(&mut app, vec![Event::Text("beta".into())]);
        assert_eq!(app.list.rows.len(), 1);
        assert_eq!(app.list.rows[0].proc.name, "beta");
    }
}
