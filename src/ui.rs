use eframe::egui::*;
use std::sync::Arc;
pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub high: Color32,
    pub line: Color32,
    pub text: Color32,
    pub soft: Color32,
    pub dim: Color32,
    pub green: Color32,
    pub purple: Color32,
    pub blue: Color32,
    pub orange: Color32,
    pub header: Color32,
}
const LIGHT: Palette = Palette {
    bg: Color32::from_rgb(237, 242, 246),
    panel: Color32::from_rgb(255, 255, 255),
    high: Color32::from_rgb(227, 239, 247),
    line: Color32::from_rgb(211, 223, 231),
    text: Color32::from_rgb(18, 46, 69),
    soft: Color32::from_rgb(61, 85, 105),
    dim: Color32::from_rgb(86, 110, 128),
    green: Color32::from_rgb(0, 109, 104),
    purple: Color32::from_rgb(162, 51, 96),
    blue: Color32::from_rgb(21, 95, 177),
    orange: Color32::from_rgb(158, 82, 10),
    header: Color32::from_rgb(243, 247, 250),
};
const DARK: Palette = Palette {
    bg: Color32::from_rgb(11, 19, 30),
    panel: Color32::from_rgb(21, 34, 49),
    high: Color32::from_rgb(34, 57, 76),
    line: Color32::from_rgb(53, 74, 93),
    text: Color32::from_rgb(236, 244, 251),
    soft: Color32::from_rgb(190, 208, 223),
    dim: Color32::from_rgb(155, 179, 199),
    green: Color32::from_rgb(82, 228, 199),
    purple: Color32::from_rgb(255, 148, 185),
    blue: Color32::from_rgb(116, 189, 255),
    orange: Color32::from_rgb(255, 184, 106),
    header: Color32::from_rgb(27, 44, 62),
};
pub fn palette(ctx: &Context) -> &'static Palette {
    match ctx.theme() {
        Theme::Dark => &DARK,
        Theme::Light => &LIGHT,
    }
}
pub const LEFT: Align2 = Align2::LEFT_CENTER;
pub const MID: Align2 = Align2::CENTER_CENTER;
pub const RIGHT: Align2 = Align2::RIGHT_CENTER;

pub fn setup(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let file = std::fs::read("/System/Library/Fonts/Avenir Next.ttc").ok();
    for (name, index, family) in [
        ("medium", 5, FontFamily::Proportional),
        ("demi", 2, FontFamily::Name("demi".into())),
        ("bold", 0, FontFamily::Name("bold".into())),
    ] {
        let mut fallback = fonts.families[&FontFamily::Proportional].clone();
        if let Some(bytes) = &file {
            let mut font = FontData::from_owned(bytes.clone());
            font.index = index;
            fonts.font_data.insert(name.into(), Arc::new(font));
            fallback.insert(0, name.into());
        }
        fonts.families.insert(family, fallback);
    }
    ctx.set_fonts(fonts);
    ctx.set_theme(Theme::Dark);
    for (theme, pal) in [(Theme::Light, &LIGHT), (Theme::Dark, &DARK)] {
        ctx.style_mut_of(theme, |s| {
            s.visuals.override_text_color = Some(pal.text);
            s.visuals.window_fill = pal.panel;
            s.visuals.window_stroke = Stroke::new(1_f32, pal.line);
            s.visuals.panel_fill = pal.bg;
            s.visuals.selection.bg_fill = if theme == Theme::Dark {
                Color32::from_rgb(19, 95, 96)
            } else {
                Color32::from_rgb(153, 222, 216)
            };
            s.visuals.widgets.hovered.bg_fill = pal.high;
            s.visuals.widgets.inactive.bg_fill = pal.high;
            s.visuals.widgets.noninteractive.bg_stroke.color = pal.line;
            s.visuals.extreme_bg_color = pal.bg;
            s.spacing.scroll.floating = true;
            s.spacing.item_spacing = vec2(0., 0.);
            s.interaction.selectable_labels = false;
        });
    }
}
pub fn face(size: f32) -> FontId {
    let family = if size >= 21. { "bold" } else { "demi" };
    FontId::new(size, FontFamily::Name(family.into()))
}
pub fn txt(
    p: &Painter,
    x: f32,
    y: f32,
    a: Align2,
    s: impl ToString,
    size: f32,
    c: Color32,
) -> Rect {
    let f = if size < 0. {
        FontId::proportional(-size)
    } else {
        face(size)
    };
    p.text(pos2(x, y), a, s.to_string(), f, c)
}
pub fn clipped(p: &Painter, x: f32, y: f32, width: f32, s: &str, size: f32, c: Color32) {
    let mut job = text::LayoutJob::simple_singleline(s.into(), face(size), c);
    job.wrap = text::TextWrapping::truncate_at_width(width.max(0.));
    let g = p.layout_job(job);
    p.galley(pos2(x, y - g.size().y * 0.5), g, c);
}
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
pub fn panel(p: &Painter, r: Rect) {
    p.rect_filled(r, 11., palette(p.ctx()).panel);
}
pub fn hit(ui: &Ui, r: Rect, id: impl std::hash::Hash) -> Response {
    let response = ui
        .interact(r, ui.id().with(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    if response.has_focus() && !response.hovered() {
        ui.painter().rect_stroke(
            r.expand(1.),
            6.,
            Stroke::new(2_f32, palette(ui.ctx()).blue),
            StrokeKind::Outside,
        );
    }
    response
}
pub fn tint(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}
pub fn bar(p: &Painter, r: Rect, ratio: f32, c: Color32) {
    p.rect_filled(r, 4., palette(p.ctx()).line);
    if ratio > 0. {
        p.rect_filled(
            r.with_max_x(r.left() + (r.width() * ratio.min(1.)).max(2.)),
            4.,
            c,
        );
    }
}

pub fn number(x: f64) -> String {
    if x >= 100. {
        format!("{x:.0}")
    } else {
        format!("{x:.1}")
    }
}
pub fn pct(x: f32) -> String {
    format!("{}%", number(x as f64))
}
pub fn amount(mut x: f64) -> (String, &'static str) {
    let units = ["B", "kB", "MB", "GB", "TB", "PB"];
    let mut i = 0;
    while x >= 1000. && i < units.len() - 1 {
        x /= 1000.;
        i += 1;
    }
    (if i == 0 { format!("{x:.0}") } else { number(x) }, units[i])
}
pub fn bytes(x: u64) -> String {
    let (n, u) = amount(x as f64);
    format!("{n} {u}")
}
pub fn rate(x: f64) -> String {
    let (n, u) = amount(x);
    format!("{n} {u}/s")
}
pub fn duration(s: u64) -> String {
    if s >= 86400 {
        format!("{} d {} h", s / 86400, s % 86400 / 3600)
    } else if s >= 3600 {
        format!("{} h {:02} min", s / 3600, s % 3600 / 60)
    } else if s >= 60 {
        format!("{} min {:02} s", s / 60, s % 60)
    } else {
        format!("{s} s")
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Home,
    Cpu,
    Ram,
    Disk,
    Net,
}
impl Tab {
    pub const ALL: [Tab; 5] = [Self::Home, Self::Cpu, Self::Ram, Self::Disk, Self::Net];
    pub fn label(self) -> &'static str {
        match self {
            Self::Home => "Overview",
            Self::Cpu => "CPU",
            Self::Ram => "Memory",
            Self::Disk => "Disk",
            Self::Net => "Network",
        }
    }
    pub fn color(self, pal: &Palette) -> Color32 {
        match self {
            Self::Home | Self::Cpu => pal.green,
            Self::Ram => pal.purple,
            Self::Disk => pal.blue,
            Self::Net => pal.orange,
        }
    }
    pub fn icon(self, p: &Painter, center: Pos2, c: Color32) {
        let s = Stroke::new(1.55_f32, c);
        let at = |x, y| center + vec2(x, y);
        let line = |x, y, a, b| p.line_segment([at(x, y), at(a, b)], s);
        let outline = |x, y, w, h, r| {
            p.rect_stroke(
                Rect::from_center_size(at(x, y), vec2(w, h)),
                r,
                s,
                StrokeKind::Middle,
            )
        };
        match self {
            Self::Home => {
                for x in [-4.3, 4.3] {
                    for y in [-4.3, 4.3] {
                        outline(x, y, 5.8, 5.8, 1.3);
                    }
                }
            }
            Self::Cpu => {
                outline(0., 0., 12., 12., 2.);
                outline(0., 0., 5., 5., 1.);
                for a in [-3., 0., 3.] {
                    for z in [-1., 1.] {
                        line(a, 6. * z, a, 8.5 * z);
                        line(6. * z, a, 8.5 * z, a);
                    }
                }
            }
            Self::Ram => {
                outline(0., -1., 17., 10., 2.);
                for a in [-4., 0., 4.] {
                    line(a, -2.5, a, 0.5);
                }
                for a in [-6., -3., 0., 3., 6.] {
                    line(a, 4., a, 6.);
                }
            }
            Self::Disk => {
                outline(0., 4., 17., 6., 2.);
                p.add(Shape::line(
                    vec![at(-8., 2.), at(-5., -6.), at(5., -6.), at(8., 2.)],
                    s,
                ));
                p.circle_filled(at(5., 4.), 1., c);
                line(-5., 4., -2., 4.);
            }
            Self::Net => {
                for z in [-1., 1.] {
                    line(3.5 * z, -7. * z, 3.5 * z, 7. * z);
                    p.add(Shape::line(
                        vec![
                            at(0.3 * z, -3.8 * z),
                            at(3.5 * z, -7. * z),
                            at(6.7 * z, -3.8 * z),
                        ],
                        s,
                    ));
                }
            }
        }
    }
}

pub fn ram(x: u64) -> String {
    if x == 0 {
        "0 B".into()
    } else if x >= 1 << 30 {
        format!("{} GiB", number(x as f64 / 1073741824.))
    } else if x >= 1 << 20 {
        format!("{} MiB", number(x as f64 / 1048576.))
    } else {
        format!("{} KiB", x.div_ceil(1024))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_and_network_use_decimal_units() {
        assert_eq!(rate(0.), "0 B/s");
        assert_eq!(rate(999.), "999 B/s");
        assert_eq!(rate(1_000.), "1.0 kB/s");
        assert_eq!(rate(2_350.), "2.4 kB/s");
        assert_eq!(bytes(3_000_000_000), "3.0 GB");
        assert_eq!(bytes(1_000_000_000_000), "1.0 TB");
    }

    #[test]
    fn memory_uses_binary_units_and_rounds_small_allocations_up() {
        assert_eq!(ram(0), "0 B");
        assert_eq!(ram(1), "1 KiB");
        assert_eq!(ram(1024), "1 KiB");
        assert_eq!(ram(1025), "2 KiB");
        assert_eq!(ram(1 << 20), "1.0 MiB");
        assert_eq!(ram(3 << 29), "1.5 GiB");
    }

    #[test]
    fn cpu_percentages_allow_multiple_cores() {
        assert_eq!(pct(12.5), "12.5%");
        assert_eq!(pct(100.), "100%");
        assert_eq!(pct(245.8), "246%");
    }

    #[test]
    fn duration_rolls_over_at_minutes_hours_and_days() {
        assert_eq!(duration(59), "59 s");
        assert_eq!(duration(60), "1 min 00 s");
        assert_eq!(duration(3599), "59 min 59 s");
        assert_eq!(duration(3600), "1 h 00 min");
        assert_eq!(duration(7490), "2 h 04 min");
        assert_eq!(duration(86400), "1 d 0 h");
    }
}
