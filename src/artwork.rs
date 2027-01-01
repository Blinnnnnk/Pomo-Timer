use std::f32::consts::PI;
use std::sync::OnceLock;

use tiny_skia::{
    FillRule, LineCap, LineJoin, Mask, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, Transform,
};

use crate::models::{
    BreakIconStyle, DayCountdownMenuBarFormat, DayEnergyGlassPalette, FloatingPillStyle,
    MenuBarIconStyle, MenuBarTextColorPreset, Rgb, TimerPhase, TimerRunState,
    WorkdayCountdownSnapshot, FIXED_FOCUS_ACCENT, FIXED_WORKDAY_AMBER,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TomatoVisualState {
    Planned,
    InProgress(f64),
    Completed,
    Skipped,
}

impl TomatoVisualState {
    pub fn fill_fraction(self) -> f64 {
        match self {
            TomatoVisualState::Planned | TomatoVisualState::Skipped => 0.0,
            TomatoVisualState::InProgress(f) => f.clamp(0.0, 1.0),
            TomatoVisualState::Completed => 1.0,
        }
    }
}

/// Ensures any accent color stays refined, comfortable, and never neon/harsh.
pub fn editorial_accent(base: Rgb) -> Rgb {
    let (h, s, v) = base.to_hsv();
    Rgb::from_hsv(h, s.min(0.72), v.clamp(0.42, 0.88), base.a)
}

// MARK: - Font Loading for Floating Glass HUD Pill

fn load_pill_font() -> Option<&'static fontdue::Font> {
    static FONT: OnceLock<Option<fontdue::Font>> = OnceLock::new();
    FONT.get_or_init(|| {
        let candidates = [
            "C:\\Windows\\Fonts\\seguisb.ttf",
            "C:\\Windows\\Fonts\\SegUIVar.ttf",
            "C:\\Windows\\Fonts\\segoeui.ttf",
            "C:\\Windows\\Fonts\\msyh.ttc",
        ];
        for path in candidates {
            if let Ok(bytes) = std::fs::read(path) {
                let settings = fontdue::FontSettings {
                    collection_index: 0,
                    scale: 40.0,
                    ..Default::default()
                };
                if let Ok(font) = fontdue::Font::from_bytes(bytes, settings) {
                    return Some(font);
                }
            }
        }
        None
    })
    .as_ref()
}

fn load_pill_cjk_font() -> Option<&'static fontdue::Font> {
    static CJK_FONT: OnceLock<Option<fontdue::Font>> = OnceLock::new();
    CJK_FONT
        .get_or_init(|| {
            let candidates = [
                "C:\\Windows\\Fonts\\msyhbd.ttc",
                "C:\\Windows\\Fonts\\msyh.ttc",
                "C:\\Windows\\Fonts\\simhei.ttf",
            ];
            for path in candidates {
                if let Ok(bytes) = std::fs::read(path) {
                    let settings = fontdue::FontSettings {
                        collection_index: 0,
                        scale: 40.0,
                        ..Default::default()
                    };
                    if let Ok(font) = fontdue::Font::from_bytes(bytes, settings) {
                        return Some(font);
                    }
                }
            }
            None
        })
        .as_ref()
}

fn pick_glyph_font<'a>(primary: &'a fontdue::Font, ch: char) -> &'a fontdue::Font {
    if primary.lookup_glyph_index(ch) != 0 {
        return primary;
    }
    if let Some(cjk) = load_pill_cjk_font() {
        if cjk.lookup_glyph_index(ch) != 0 {
            return cjk;
        }
    }
    primary
}

fn measure_text(font: &fontdue::Font, text: &str, px_size: f32) -> f32 {
    text.chars()
        .map(|ch| pick_glyph_font(font, ch).metrics(ch, px_size).advance_width)
        .sum()
}

fn draw_text_on_pixmap(
    pixmap: &mut Pixmap,
    font: &fontdue::Font,
    text: &str,
    x: f32,
    center_y: f32,
    px_size: f32,
    color: Rgb,
) {
    let lm = font.horizontal_line_metrics(px_size);
    let baseline = match lm {
        Some(m) => center_y + (m.ascent + m.descent) * 0.5,
        None => center_y + px_size * 0.35,
    };
    let w = pixmap.width() as i32;
    let h = pixmap.height() as i32;
    let data = pixmap.data_mut();

    let (sr, sg, sb, sa) = (
        color.r.clamp(0.0, 1.0),
        color.g.clamp(0.0, 1.0),
        color.b.clamp(0.0, 1.0),
        color.a.clamp(0.0, 1.0),
    );

    let mut cx = x;
    for ch in text.chars() {
        let gfont = pick_glyph_font(font, ch);
        let (metrics, bitmap) = gfont.rasterize(ch, px_size);
        let gx = (cx + metrics.xmin as f32).round() as i32;
        let gy = (baseline - metrics.height as f32 - metrics.ymin as f32).round() as i32;

        for row in 0..metrics.height {
            let py = gy + row as i32;
            if py < 0 || py >= h {
                continue;
            }
            for col in 0..metrics.width {
                let px = gx + col as i32;
                if px < 0 || px >= w {
                    continue;
                }
                let cov = (bitmap[row * metrics.width + col] as f32 / 255.0) * sa;
                if cov <= 0.002 {
                    continue;
                }
                let idx = ((py * w + px) * 4) as usize;
                let dr = data[idx] as f32 / 255.0;
                let dg = data[idx + 1] as f32 / 255.0;
                let db = data[idx + 2] as f32 / 255.0;
                let da = data[idx + 3] as f32 / 255.0;

                data[idx] = ((sr * cov + dr * (1.0 - cov)).clamp(0.0, 1.0) * 255.0).round() as u8;
                data[idx + 1] = ((sg * cov + dg * (1.0 - cov)).clamp(0.0, 1.0) * 255.0).round() as u8;
                data[idx + 2] = ((sb * cov + db * (1.0 - cov)).clamp(0.0, 1.0) * 255.0).round() as u8;
                data[idx + 3] = ((cov + da * (1.0 - cov)).clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
        cx += metrics.advance_width;
    }
}

// MARK: - Core Geometry Primitives

fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
    let k = 0.5522848 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

fn ellipse_path(cx: f32, cy: f32, rx: f32, ry: f32) -> Option<Path> {
    let kx = 0.5522848 * rx;
    let ky = 0.5522848 * ry;
    let mut pb = PathBuilder::new();
    pb.move_to(cx, cy - ry);
    pb.cubic_to(cx + kx, cy - ry, cx + rx, cy - ky, cx + rx, cy);
    pb.cubic_to(cx + rx, cy + ky, cx + kx, cy + ry, cx, cy + ry);
    pb.cubic_to(cx - kx, cy + ry, cx - rx, cy + ky, cx - rx, cy);
    pb.cubic_to(cx - rx, cy - ky, cx - kx, cy - ry, cx, cy - ry);
    pb.close();
    pb.finish()
}

fn make_mask(w: u32, h: u32, path: &Path) -> Option<Mask> {
    let mut mask = Mask::new(w, h)?;
    mask.fill_path(path, FillRule::Winding, true, Transform::identity());
    Some(mask)
}

/// Timeless Swiss-Botanical Tomato Silhouette with plump organic poise & subtle top cleft.
fn make_iconic_tomato_body(x: f32, y: f32, w: f32, h: f32) -> Option<Path> {
    let cx = x + w * 0.5;
    let cleft_y = y + h * 0.13;
    let base_y = y + h * 0.98;

    let mut pb = PathBuilder::new();
    pb.move_to(cx, cleft_y);
    pb.cubic_to(
        x + w * 0.63, y - h * 0.03,
        x + w * 0.98, y + h * 0.10,
        x + w * 0.99, y + h * 0.45,
    );
    pb.cubic_to(
        x + w * 1.00, y + h * 0.78,
        x + w * 0.76, y + h * 1.01,
        cx, base_y,
    );
    pb.cubic_to(
        x + w * 0.24, y + h * 1.01,
        x + w * 0.00, y + h * 0.78,
        x + w * 0.01, y + h * 0.45,
    );
    pb.cubic_to(
        x + w * 0.02, y + h * 0.10,
        x + w * 0.37, y - h * 0.03,
        cx, cleft_y,
    );
    pb.close();
    pb.finish()
}

fn make_minimal_leaf(cx: f32, cy: f32, tip_x: f32, tip_y: f32, bulge: f32) -> Option<Path> {
    let dx = tip_x - cx;
    let dy = tip_y - cy;
    let len = (dx * dx + dy * dy).sqrt().max(1.0);
    let nx = -dy / len;
    let ny = dx / len;
    let mx = cx + dx * 0.48;
    let my = cy + dy * 0.48;

    let mut pb = PathBuilder::new();
    pb.move_to(cx, cy);
    pb.quad_to(mx + nx * bulge, my + ny * bulge, tip_x, tip_y);
    pb.quad_to(mx - nx * bulge * 0.78, my - ny * bulge * 0.78, cx, cy);
    pb.close();
    pb.finish()
}

/// Clean modern flat color fill (zero 3D radial shading, zero bounce lighting)
fn fill_flat_solid(
    pixmap: &mut Pixmap,
    path: &Path,
    base: Rgb,
    mask: Option<&Mask>,
) {
    let tone = editorial_accent(base);
    let mut p = Paint::default();
    p.set_color(tone.to_tiny_skia());
    p.anti_alias = true;
    pixmap.fill_path(path, &p, FillRule::Winding, Transform::identity(), mask);
}

// MARK: - SIGNATURE TACTILE GEOMETRIC-BOTANICAL TOMATO EMBLEM

pub fn draw_clay_tomato(
    pixmap: &mut Pixmap,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    state: TomatoVisualState,
    active_base: Rgb,
    is_dark: bool,
) {
    let pad_x = w * 0.07;
    let body_w = w - pad_x * 2.0;
    let body_h = h * 0.75;
    let bx = x + pad_x;
    let by = y + h * 0.21;
    let cx = x + w * 0.5;

    let Some(body) = make_iconic_tomato_body(bx, by, body_w, body_h) else {
        return;
    };

    let stroke_w = (w * 0.048).max(1.2);
    let muted_outline = if is_dark {
        Rgb::rgba(1.0, 1.0, 1.0, 0.24)
    } else {
        Rgb::rgba(0.10, 0.10, 0.12, 0.22)
    };
    let leaf_hi = Rgb::rgb(0.45, 0.77, 0.52);
    let leaf_mid = Rgb::rgb(0.298, 0.510, 0.325);
    let leaf_dark = Rgb::rgb(0.21, 0.39, 0.24);

    match state {
        TomatoVisualState::Planned => {
            // ⑥ 淡绯叶冠款: distinct soft blush body + crisp rose-red outline + bright sheen + signature calyx-green leaves
            let body_mask = make_mask(pixmap.width(), pixmap.height(), &body);
            let tone = editorial_accent(active_base);
            let blush_fill = if is_dark {
                tone.with_alpha(0.24)
            } else {
                tone.with_alpha(0.18)
            };
            let outline_col = if is_dark {
                tone.with_alpha(0.82)
            } else {
                tone.with_alpha(0.72)
            };
            let outline_w = (w * 0.058).max(1.4);
            let sheen_col = if is_dark {
                Rgb::rgba(1.0, 1.0, 1.0, 0.32)
            } else {
                Rgb::rgba(1.0, 1.0, 1.0, 0.88)
            };

            let mut fp = Paint::default();
            fp.set_color(blush_fill.to_tiny_skia());
            fp.anti_alias = true;
            pixmap.fill_path(&body, &fp, FillRule::Winding, Transform::identity(), None);

            let mut sp = Paint::default();
            sp.set_color(outline_col.to_tiny_skia());
            sp.anti_alias = true;
            pixmap.stroke_path(
                &body,
                &sp,
                &Stroke {
                    width: outline_w,
                    line_cap: LineCap::Round,
                    line_join: LineJoin::Round,
                    ..Default::default()
                },
                Transform::identity(),
                None,
            );

            let mut sheen_pb = PathBuilder::new();
            sheen_pb.move_to(bx + body_w * 0.21, by + body_h * 0.30);
            sheen_pb.quad_to(
                bx + body_w * 0.14, by + body_h * 0.45,
                bx + body_w * 0.21, by + body_h * 0.56,
            );
            if let Some(sheen) = sheen_pb.finish() {
                let mut hp = Paint::default();
                hp.set_color(sheen_col.to_tiny_skia());
                hp.anti_alias = true;
                pixmap.stroke_path(
                    &sheen,
                    &hp,
                    &Stroke {
                        width: (body_w * 0.064).max(1.3),
                        line_cap: LineCap::Round,
                        ..Default::default()
                    },
                    Transform::identity(),
                    body_mask.as_ref(),
                );
            }

            draw_tomato_crown(pixmap, cx, by + body_h * 0.11, body_w, body_h, leaf_mid, leaf_dark, outline_w);
        }
        TomatoVisualState::Skipped => {
            let mut sp = Paint::default();
            sp.set_color(muted_outline.with_alpha(0.32).to_tiny_skia());
            sp.anti_alias = true;
            pixmap.stroke_path(&body, &sp, &Stroke { width: stroke_w, ..Default::default() }, Transform::identity(), None);
            let mut sl = PathBuilder::new();
            sl.move_to(bx + body_w * 0.28, by + body_h * 0.72);
            sl.line_to(bx + body_w * 0.72, by + body_h * 0.28);
            if let Some(line) = sl.finish() {
                pixmap.stroke_path(&line, &sp, &Stroke { width: stroke_w, line_cap: LineCap::Round, ..Default::default() }, Transform::identity(), None);
            }
            draw_tomato_crown(pixmap, cx, by + body_h * 0.11, body_w, body_h, muted_outline.with_alpha(0.32), muted_outline.with_alpha(0.32), stroke_w);
        }
        TomatoVisualState::InProgress(frac) => {
            // Same ⑥ 淡绯叶冠款 base, outline, sheen, and green crown as Planned,
            // with the completed portion filled bottom-to-top in solid tomato red.
            let f = frac.clamp(0.0, 1.0) as f32;
            let body_mask = make_mask(pixmap.width(), pixmap.height(), &body);
            let tone = editorial_accent(active_base);
            let blush_fill = if is_dark {
                tone.with_alpha(0.24)
            } else {
                tone.with_alpha(0.18)
            };
            let outline_col = if is_dark {
                tone.with_alpha(0.82)
            } else {
                tone.with_alpha(0.72)
            };
            let outline_w = (w * 0.058).max(1.4);
            let sheen_col = if is_dark {
                Rgb::rgba(1.0, 1.0, 1.0, 0.32)
            } else {
                Rgb::rgba(1.0, 1.0, 1.0, 0.88)
            };

            // 1. Soft blush hollow base
            let mut fp = Paint::default();
            fp.set_color(blush_fill.to_tiny_skia());
            fp.anti_alias = true;
            pixmap.fill_path(&body, &fp, FillRule::Winding, Transform::identity(), None);

            // 2. Bottom-to-top solid tomato red fill clipped inside body
            if f > 0.005 {
                let fill_h = body_h * f;
                let top_y = by + body_h - fill_h;
                if let Some(clip) = Rect::from_xywh(bx - 2.0, top_y, body_w + 4.0, fill_h + 4.0) {
                    if let Some(mut mask) = make_mask(pixmap.width(), pixmap.height(), &body) {
                        let mut rmask = Mask::new(pixmap.width(), pixmap.height()).unwrap();
                        rmask.fill_path(&PathBuilder::from_rect(clip), FillRule::Winding, true, Transform::identity());
                        for (a, b) in mask.data_mut().iter_mut().zip(rmask.data().iter()) {
                            *a = ((*a as u16 * *b as u16) / 255) as u8;
                        }
                        fill_flat_solid(pixmap, &body, active_base, Some(&mask));
                    }
                }
            }

            // 3. Crisp rose-red outline around the whole silhouette
            let mut sp = Paint::default();
            sp.set_color(outline_col.to_tiny_skia());
            sp.anti_alias = true;
            pixmap.stroke_path(
                &body,
                &sp,
                &Stroke {
                    width: outline_w,
                    line_cap: LineCap::Round,
                    line_join: LineJoin::Round,
                    ..Default::default()
                },
                Transform::identity(),
                None,
            );

            // 4. Upper-left sheen arc
            let mut sheen_pb = PathBuilder::new();
            sheen_pb.move_to(bx + body_w * 0.21, by + body_h * 0.30);
            sheen_pb.quad_to(
                bx + body_w * 0.14, by + body_h * 0.45,
                bx + body_w * 0.21, by + body_h * 0.56,
            );
            if let Some(sheen) = sheen_pb.finish() {
                let mut hp = Paint::default();
                hp.set_color(sheen_col.to_tiny_skia());
                hp.anti_alias = true;
                pixmap.stroke_path(
                    &sheen,
                    &hp,
                    &Stroke {
                        width: (body_w * 0.064).max(1.3),
                        line_cap: LineCap::Round,
                        ..Default::default()
                    },
                    Transform::identity(),
                    body_mask.as_ref(),
                );
            }

            // 5. Signature calyx-green leaves & stem (matching Planned and Completed)
            draw_tomato_crown(pixmap, cx, by + body_h * 0.11, body_w, body_h, leaf_mid, leaf_dark, outline_w);
        }
        TomatoVisualState::Completed => {
            let crown_cy = by + body_h * 0.11;
            let body_mask = make_mask(pixmap.width(), pixmap.height(), &body);

            // 1. Pure crisp modern flat tomato fill (zero 3D shading or drop shadows)
            fill_flat_solid(pixmap, &body, active_base, body_mask.as_ref());

            // 2. Minimalist flat geometric accent crescent on upper-left
            let mut sheen_pb = PathBuilder::new();
            sheen_pb.move_to(bx + body_w * 0.20, by + body_h * 0.30);
            sheen_pb.quad_to(
                bx + body_w * 0.14, by + body_h * 0.45,
                bx + body_w * 0.20, by + body_h * 0.56,
            );
            if let Some(sheen) = sheen_pb.finish() {
                let mut hp = Paint::default();
                hp.set_color(Rgb::rgba(1.0, 1.0, 1.0, 0.26).to_tiny_skia());
                hp.anti_alias = true;
                pixmap.stroke_path(
                    &sheen,
                    &hp,
                    &Stroke {
                        width: (body_w * 0.052).max(1.2),
                        line_cap: LineCap::Round,
                        ..Default::default()
                    },
                    Transform::identity(),
                    body_mask.as_ref(),
                );
            }

            // 3. Crisp flat 3-leaf botanical crown + slender stem (zero cast shadows)
            draw_tomato_crown(pixmap, cx, crown_cy, body_w, body_h, leaf_mid, leaf_dark, stroke_w);
        }
    }
    let _ = leaf_hi;
}

fn draw_tomato_crown(
    pixmap: &mut Pixmap,
    cx: f32,
    cy: f32,
    body_w: f32,
    body_h: f32,
    leaf_fill: Rgb,
    stem_col: Rgb,
    _stroke_w: f32,
) {
    let leaves = [
        (cx - body_w * 0.31, cy + body_h * 0.06, body_w * 0.128),
        (cx + body_w * 0.31, cy + body_h * 0.06, -body_w * 0.128),
        (cx, cy + body_h * 0.20, body_w * 0.102),
    ];

    for (tx, ty, bulge) in leaves {
        if let Some(leaf) = make_minimal_leaf(cx, cy - body_h * 0.04, tx, ty, bulge) {
            let mut p = Paint::default();
            p.set_color(leaf_fill.to_tiny_skia());
            p.anti_alias = true;
            pixmap.fill_path(&leaf, &p, FillRule::Winding, Transform::identity(), None);
        }
    }

    let mut spb = PathBuilder::new();
    spb.move_to(cx, cy - body_h * 0.02);
    spb.quad_to(
        cx - body_w * 0.015, cy - body_h * 0.16,
        cx + body_w * 0.085, cy - body_h * 0.24,
    );
    if let Some(stem) = spb.finish() {
        let mut stp = Paint::default();
        stp.set_color(stem_col.to_tiny_skia());
        stp.anti_alias = true;
        // Scale stem thickness cleanly with tomato size (no low cap!) so it looks sturdy at 16px..512px
        let sw = (body_w * 0.050).max(1.8);
        pixmap.stroke_path(
            &stem,
            &stp,
            &Stroke {
                width: sw,
                line_cap: LineCap::Round,
                ..Default::default()
            },
            Transform::identity(),
            None,
        );
    }
}

// MARK: - Fixed Flat Break Icon: Plump Rounded Twin-Leaf Sprout (② 极简圆润双芽)

pub fn draw_clay_break_icon(
    pixmap: &mut Pixmap,
    _style: BreakIconStyle,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    state: TomatoVisualState,
    active_base: Rgb,
    is_dark: bool,
) {
    let frac = state.fill_fraction() as f32;
    let tone = editorial_accent(active_base);
    let stem_col = Rgb::rgb(0.220, 0.400, 0.247); // #38663F
    let leaf_right_col = tone.blend(Rgb::rgb(0.68, 0.85, 0.70), 0.16); // #5E9465
    let muted = if is_dark {
        Rgb::rgba(1.0, 1.0, 1.0, 0.30)
    } else {
        Rgb::rgba(0.10, 0.10, 0.12, 0.28)
    };

    // Map 64x64 design coordinates cleanly to (x, y, w, h)
    let px = |u: f32| x + (u / 64.0) * w;
    let py = |v: f32| y + (v / 64.0) * h;

    let stem_w = (w * (5.2 / 64.0)).max(1.8);
    let outline_w = (w * 0.048).max(1.2);

    // Curved sturdy stem
    let mut spb = PathBuilder::new();
    spb.move_to(px(32.0), py(53.0));
    spb.quad_to(px(30.0), py(40.0), px(32.0), py(28.0));
    let stem_path = spb.finish();

    // Left plump rounded leaf
    let mut lpb = PathBuilder::new();
    lpb.move_to(px(31.0), py(35.0));
    lpb.cubic_to(px(19.0), py(36.0), px(11.0), py(28.0), px(11.0), py(18.0));
    lpb.cubic_to(px(22.0), py(17.0), px(30.0), py(24.0), px(31.0), py(35.0));
    lpb.close();
    let left_leaf = lpb.finish();

    // Right plump rounded leaf
    let mut rpb = PathBuilder::new();
    rpb.move_to(px(32.0), py(31.0));
    rpb.cubic_to(px(34.0), py(19.0), px(43.0), py(12.0), px(53.0), py(14.0));
    rpb.cubic_to(px(52.0), py(25.0), px(44.0), py(32.0), px(32.0), py(31.0));
    rpb.close();
    let right_leaf = rpb.finish();

    let draw_solid = |pm: &mut Pixmap, mask: Option<&Mask>| {
        if let Some(ref sp) = stem_path {
            let mut p = Paint::default();
            p.set_color(stem_col.to_tiny_skia());
            p.anti_alias = true;
            pm.stroke_path(
                sp,
                &p,
                &Stroke {
                    width: stem_w,
                    line_cap: LineCap::Round,
                    ..Default::default()
                },
                Transform::identity(),
                mask,
            );
        }
        if let Some(ref ll) = left_leaf {
            fill_flat_solid(pm, ll, tone, mask);
        }
        if let Some(ref rl) = right_leaf {
            fill_flat_solid(pm, rl, leaf_right_col, mask);
        }
    };

    if frac >= 0.99 {
        draw_solid(pixmap, None);
        return;
    }

    // Muted silhouette for Planned / InProgress unfilled portion
    let mut mp = Paint::default();
    mp.set_color(muted.to_tiny_skia());
    mp.anti_alias = true;
    if let Some(ref sp) = stem_path {
        pixmap.stroke_path(
            sp,
            &mp,
            &Stroke {
                width: stem_w,
                line_cap: LineCap::Round,
                ..Default::default()
            },
            Transform::identity(),
            None,
        );
    }
    for leaf in [&left_leaf, &right_leaf].into_iter().flatten() {
        pixmap.stroke_path(
            leaf,
            &mp,
            &Stroke {
                width: outline_w,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Default::default()
            },
            Transform::identity(),
            None,
        );
    }

    // Smooth bottom-to-top fill during active break countdown
    if frac > 0.02 {
        let min_y = py(12.0);
        let max_y = py(56.0);
        let span_h = (max_y - min_y).max(1.0);
        let top_y = max_y - span_h * frac.clamp(0.0, 1.0);
        if let Some(clip) = Rect::from_xywh(x - 2.0, top_y, w + 4.0, (max_y - top_y) + 4.0) {
            if let Some(mut rmask) = Mask::new(pixmap.width(), pixmap.height()) {
                rmask.fill_path(&PathBuilder::from_rect(clip), FillRule::Winding, true, Transform::identity());
                draw_solid(pixmap, Some(&rmask));
            }
        }
    }
}

// MARK: - Minimalist Modern Flat Progress Ring (Zero shadows, zero bevels, razor-crisp geometry)

pub fn render_dial_ring_pixmap(
    size: u32,
    progress: f64,
    active_base: Rgb,
    line_width: f32,
    _segment_count: usize,
    _gap_fraction: f32,
    is_dark: bool,
) -> Pixmap {
    let mut pm = Pixmap::new(size, size).unwrap();
    let s = size as f32;
    let cx = s * 0.5;
    let cy = s * 0.5;
    let lw = line_width.max(4.0);
    let radius = (s - lw) * 0.5 - s * 0.04;
    let prog = progress.clamp(0.0, 1.0) as f32;
    let tone = editorial_accent(active_base);

    // 1. Clean flat inner circular face fill (subtle flat surface separation)
    let face_r = radius - lw * 0.5;
    if let Some(face) = ellipse_path(cx, cy, face_r, face_r) {
        let mut fp = Paint::default();
        fp.set_color(
            if is_dark {
                Rgb::rgb(0.133, 0.141, 0.165)
            } else {
                Rgb::rgb(1.0, 1.0, 1.0)
            }
            .to_tiny_skia(),
        );
        fp.anti_alias = true;
        pm.fill_path(&face, &fp, FillRule::Winding, Transform::identity(), None);
    }

    // 2. Clean flat neutral circular track
    if let Some(track) = ellipse_path(cx, cy, radius, radius) {
        let mut tp = Paint::default();
        tp.set_color(
            if is_dark {
                Rgb::rgb(0.185, 0.196, 0.228)
            } else {
                Rgb::rgb(0.902, 0.914, 0.938)
            }
            .to_tiny_skia(),
        );
        tp.anti_alias = true;
        pm.stroke_path(
            &track,
            &tp,
            &Stroke {
                width: lw,
                ..Default::default()
            },
            Transform::identity(),
            None,
        );
    }

    // 3. 12 subtle minimalist flat radial hour indices inside the ring
    for i in 0..12 {
        let angle = -PI * 0.5 + (i as f32) * (PI / 6.0);
        let is_cardinal = i % 3 == 0;
        let r_out = face_r - s * 0.022;
        let tick_len = if is_cardinal { s * 0.024 } else { s * 0.014 };
        let r_in = r_out - tick_len;
        let mut pb = PathBuilder::new();
        pb.move_to(cx + r_in * angle.cos(), cy + r_in * angle.sin());
        pb.line_to(cx + r_out * angle.cos(), cy + r_out * angle.sin());
        if let Some(tick) = pb.finish() {
            let mut tp = Paint::default();
            let alpha = if is_cardinal { 0.20 } else { 0.10 };
            tp.set_color(
                if is_dark {
                    Rgb::rgba(1.0, 1.0, 1.0, alpha)
                } else {
                    Rgb::rgba(0.10, 0.12, 0.18, alpha)
                }
                .to_tiny_skia(),
            );
            tp.anti_alias = true;
            pm.stroke_path(
                &tick,
                &tp,
                &Stroke {
                    width: if is_cardinal { 2.2 } else { 1.5 },
                    line_cap: LineCap::Round,
                    ..Default::default()
                },
                Transform::identity(),
                None,
            );
        }
    }

    // 4. Clean flat solid-color progress arc (or minimalist flat 12-o'clock dot at 0%)
    if prog > 0.003 {
        let a0 = -PI * 0.5;
        let span = (prog * 2.0 * PI).min(2.0 * PI - 0.001);
        let steps = (prog * 180.0).ceil().max(18.0) as usize;
        let mut pb = PathBuilder::new();
        for i in 0..=steps {
            let a = a0 + span * (i as f32 / steps as f32);
            let px = cx + radius * a.cos();
            let py = cy + radius * a.sin();
            if i == 0 {
                pb.move_to(px, py);
            } else {
                pb.line_to(px, py);
            }
        }
        if let Some(arc) = pb.finish() {
            let mut ap = Paint::default();
            ap.set_color(tone.to_tiny_skia());
            ap.anti_alias = true;
            pm.stroke_path(
                &arc,
                &ap,
                &Stroke {
                    width: lw,
                    line_cap: LineCap::Round,
                    ..Default::default()
                },
                Transform::identity(),
                None,
            );
        }
    } else if let Some(dot) = ellipse_path(cx, cy - radius, lw * 0.42, lw * 0.42) {
        let mut dp = Paint::default();
        dp.set_color(tone.to_tiny_skia());
        dp.anti_alias = true;
        pm.fill_path(&dot, &dp, FillRule::Winding, Transform::identity(), None);
    }

    pm
}

// MARK: - System Tray Icon Renderer

pub fn render_status_icon(
    size: u32,
    style: MenuBarIconStyle,
    break_icon_style: BreakIconStyle,
    visual_progress: f64,
    completion_fraction: f64,
    phase: TimerPhase,
    run_state: TimerRunState,
    accent: Rgb,
    use_color: bool,
    is_dark: bool,
) -> Pixmap {
    let mut pixmap = Pixmap::new(size, size).unwrap();
    let s = size as f32;
    let cx = s * 0.5;
    let cy = s * 0.5;
    let tone = if use_color {
        editorial_accent(accent)
    } else if is_dark {
        Rgb::rgb(0.95, 0.95, 0.97)
    } else {
        Rgb::rgb(0.12, 0.12, 0.14)
    };

    match style {
        MenuBarIconStyle::Tomato => {
            let st = match run_state {
                TimerRunState::Idle | TimerRunState::AwaitingNext => TomatoVisualState::Completed,
                TimerRunState::Running | TimerRunState::Paused => {
                    TomatoVisualState::InProgress(completion_fraction.max(0.25))
                }
            };
            let pad = s * 0.03;
            if phase.is_break() {
                draw_clay_break_icon(&mut pixmap, break_icon_style, pad, pad, s - pad * 2.0, s - pad * 2.0, st, tone, is_dark);
            } else {
                draw_clay_tomato(&mut pixmap, pad, pad, s - pad * 2.0, s - pad * 2.0, st, tone, is_dark);
            }
        }
        MenuBarIconStyle::Ring => {
            return render_dial_ring_pixmap(
                size,
                if run_state == TimerRunState::Idle { 1.0 } else { visual_progress.max(0.05) },
                tone,
                (s * 0.16).max(3.0),
                0,
                0.0,
                is_dark,
            );
        }
        MenuBarIconStyle::Pie => {
            let r = s * 0.42;
            if let Some(outer) = ellipse_path(cx, cy, r, r) {
                let mut op = Paint::default();
                op.set_color(tone.with_alpha(0.32).to_tiny_skia());
                op.anti_alias = true;
                pixmap.stroke_path(&outer, &op, &Stroke { width: (s * 0.08).max(1.5), ..Default::default() }, Transform::identity(), None);
            }
            let frac = if run_state == TimerRunState::Idle { 1.0 } else { visual_progress.clamp(0.04, 1.0) as f32 };
            let mut pb = PathBuilder::new();
            pb.move_to(cx, cy);
            for i in 0..=32 {
                let a = -PI * 0.5 + frac * 2.0 * PI * (i as f32 / 32.0);
                pb.line_to(cx + (r - s * 0.06) * a.cos(), cy + (r - s * 0.06) * a.sin());
            }
            pb.close();
            if let Some(w) = pb.finish() {
                let mut wp = Paint::default();
                wp.set_color(tone.to_tiny_skia());
                wp.anti_alias = true;
                pixmap.fill_path(&w, &wp, FillRule::Winding, Transform::identity(), None);
            }
        }
    }

    pixmap
}

// MARK: - Modern Flat Desktop Floating Pill Bar (4 Selectable Refined Styles)

#[allow(clippy::too_many_arguments)]
pub fn render_composite_pill_bar(
    scale: f32,
    pill_style: FloatingPillStyle,
    day_snapshot: Option<&WorkdayCountdownSnapshot>,
    day_format: DayCountdownMenuBarFormat,
    _day_palette: DayEnergyGlassPalette,
    left_color_preset: MenuBarTextColorPreset,
    left_custom_hue: f64,
    right_pomo_text: Option<&str>,
    right_color_preset: MenuBarTextColorPreset,
    right_custom_hue: f64,
    style: MenuBarIconStyle,
    break_icon_style: BreakIconStyle,
    visual_progress: f64,
    completion_fraction: f64,
    phase: TimerPhase,
    run_state: TimerRunState,
    accent: Rgb,
    use_color: bool,
    is_dark: bool,
) -> Pixmap {
    let sc = scale.max(1.0);
    let font_opt = load_pill_font();
    let tone = editorial_accent(accent);
    let amber = editorial_accent(FIXED_WORKDAY_AMBER);
    let clean_right = right_pomo_text.filter(|s| !s.is_empty());

    let flat_bg = if is_dark {
        Rgb::rgba(0.122, 0.129, 0.157, 0.98)
    } else {
        Rgb::rgba(1.0, 1.0, 1.0, 0.99)
    };
    let border_col = if is_dark {
        Rgb::rgba(0.208, 0.220, 0.267, 1.0)
    } else {
        Rgb::rgba(0.863, 0.878, 0.910, 1.0)
    };
    let track_col = if is_dark {
        Rgb::rgba(1.0, 1.0, 1.0, 0.10)
    } else {
        Rgb::rgba(0.094, 0.102, 0.125, 0.09)
    };
    let div_col = if is_dark {
        Rgb::rgba(1.0, 1.0, 1.0, 0.12)
    } else {
        Rgb::rgba(0.094, 0.102, 0.125, 0.10)
    };
    let default_ink = if is_dark {
        Rgb::rgb(0.949, 0.953, 0.969)
    } else {
        Rgb::rgb(0.094, 0.102, 0.125)
    };
    let muted_ink = if is_dark {
        Rgb::rgb(0.651, 0.667, 0.714)
    } else {
        Rgb::rgb(0.369, 0.388, 0.439)
    };

    let day_parts = day_snapshot.map(|s| s.menu_bar_parts(day_format));
    let left_full = day_parts.as_ref().map(|(p, s)| match s {
        Some(sec) => format!("{}  ·  {}", p, sec),
        None => p.clone(),
    });
    let left_col = if left_color_preset == MenuBarTextColorPreset::SystemAdaptive {
        default_ink
    } else {
        left_color_preset.resolve_rgb(is_dark, left_custom_hue, tone)
    };
    let left_muted = if left_color_preset == MenuBarTextColorPreset::SystemAdaptive {
        muted_ink
    } else {
        left_color_preset.resolve_rgb(is_dark, left_custom_hue, tone)
    };
    let right_col = if right_color_preset == MenuBarTextColorPreset::SystemAdaptive {
        default_ink
    } else {
        right_color_preset.resolve_rgb(is_dark, right_custom_hue, tone)
    };

    let draw_stroke_rect = |pm: &mut Pixmap, path: &Path, col: Rgb, width: f32| {
        let mut rp = Paint::default();
        rp.set_color(col.to_tiny_skia());
        rp.anti_alias = true;
        pm.stroke_path(
            path,
            &rp,
            &Stroke { width, ..Default::default() },
            Transform::identity(),
            None,
        );
    };
    let draw_fill_rect = |pm: &mut Pixmap, path: &Path, col: Rgb, mask: Option<&Mask>| {
        let mut p = Paint::default();
        p.set_color(col.to_tiny_skia());
        p.anti_alias = true;
        pm.fill_path(path, &p, FillRule::Winding, Transform::identity(), mask);
    };
    let measure = |txt: &str, px: f32| -> f32 {
        font_opt
            .map(|f| measure_text(f, txt, px))
            .unwrap_or(txt.len() as f32 * px * 0.56)
    };
    let draw_pomo_icon = |pm: &mut Pixmap, ix: f32, iy: f32, sz: f32| {
        let icon_pm = render_status_icon(
            sz.round().max(12.0) as u32,
            style,
            break_icon_style,
            visual_progress,
            completion_fraction,
            phase,
            run_state,
            tone,
            use_color,
            is_dark,
        );
        pm.draw_pixmap(
            ix.round() as i32,
            iy.round() as i32,
            icon_pm.as_ref(),
            &tiny_skia::PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    };
    let pomo_frac = if run_state == TimerRunState::Running || run_state == TimerRunState::Paused {
        completion_fraction.clamp(0.03, 1.0) as f32
    } else if run_state == TimerRunState::AwaitingNext {
        1.0
    } else {
        0.0
    };

    let pad = 2.0 * sc;
    let stroke_w = 1.0 * sc;

    match pill_style {
        // ① 宽敞双舱胶囊 (38px tall, amber dot + crisp bottom tracks inside each cabin)
        FloatingPillStyle::ClassicCapsule => {
            let pill_h = 38.0 * sc;
            let canvas_h = pill_h + pad * 2.0;
            let mid_y = canvas_h * 0.5;
            let l_px = 12.8 * sc;
            let r_px = 14.0 * sc;
            let icon_sz = 20.0 * sc;
            let dot_r = 3.5 * sc;

            let left_w = if let Some(ref lt) = left_full {
                (16.0 * sc + dot_r * 2.0 + 7.0 * sc + measure(lt, l_px) + 14.0 * sc).ceil()
            } else {
                0.0
            };
            let right_w = if let Some(rt) = clean_right {
                (13.0 * sc + icon_sz + 8.0 * sc + measure(rt, r_px) + 16.0 * sc).ceil()
            } else {
                (14.0 * sc + icon_sz + 14.0 * sc).ceil()
            };
            let div_w = if day_snapshot.is_some() { 1.0 * sc } else { 0.0 };
            let pill_w = left_w + div_w + right_w;
            let total_w = (pill_w + pad * 2.0).ceil();

            let mut pm = Pixmap::new(total_w as u32, canvas_h.ceil() as u32).unwrap();
            let px = pad;
            let py = pad;
            let Some(pill_path) = rounded_rect_path(px, py, pill_w, pill_h, pill_h * 0.5) else {
                return pm;
            };
            draw_fill_rect(&mut pm, &pill_path, flat_bg, None);
            let mask = make_mask(pm.width(), pm.height(), &pill_path);

            if let (Some(snap), Some(ref lt)) = (day_snapshot, &left_full) {
                if let Some(dot) = ellipse_path(px + 16.0 * sc + dot_r, mid_y - 1.0 * sc, dot_r, dot_r) {
                    draw_fill_rect(&mut pm, &dot, amber, mask.as_ref());
                }
                if let Some(font) = font_opt {
                    draw_text_on_pixmap(&mut pm, font, lt, px + 16.0 * sc + dot_r * 2.0 + 7.0 * sc, mid_y - 1.0 * sc, l_px, left_col);
                }
                let tr_x = px + 16.0 * sc;
                let tr_w = (left_w - 28.0 * sc).max(12.0);
                let tr_y = py + pill_h - 3.2 * sc;
                if let Some(tr) = rounded_rect_path(tr_x, tr_y, tr_w, 3.0 * sc, 1.5 * sc) {
                    draw_fill_rect(&mut pm, &tr, track_col, mask.as_ref());
                }
                let fw = tr_w * snap.remaining_fraction().clamp(0.0, 1.0) as f32;
                if fw > 1.0 {
                    if let Some(fl) = rounded_rect_path(tr_x, tr_y, fw, 3.0 * sc, 1.5 * sc) {
                        draw_fill_rect(&mut pm, &fl, amber, mask.as_ref());
                    }
                }
                let dx = px + left_w;
                if let Some(div) = rounded_rect_path(dx, py + 10.0 * sc, 1.0 * sc, pill_h - 20.0 * sc, 0.0) {
                    draw_fill_rect(&mut pm, &div, div_col, mask.as_ref());
                }
            }

            let rx = px + left_w + div_w;
            let ix = if clean_right.is_some() { rx + 13.0 * sc } else { rx + (right_w - icon_sz) * 0.5 };
            draw_pomo_icon(&mut pm, ix, mid_y - 1.0 * sc - icon_sz * 0.5, icon_sz);
            if let Some(rt) = clean_right {
                if let Some(font) = font_opt {
                    draw_text_on_pixmap(&mut pm, font, rt, ix + icon_sz + 8.0 * sc, mid_y - 1.0 * sc, r_px, right_col);
                }
            }
            let rtr_x = rx + 12.0 * sc;
            let rtr_w = (right_w - 28.0 * sc).max(12.0);
            let rtr_y = py + pill_h - 3.2 * sc;
            if let Some(tr) = rounded_rect_path(rtr_x, rtr_y, rtr_w, 3.0 * sc, 1.5 * sc) {
                draw_fill_rect(&mut pm, &tr, track_col, mask.as_ref());
            }
            if pomo_frac > 0.01 {
                let fw = rtr_w * pomo_frac;
                if let Some(fl) = rounded_rect_path(rtr_x, rtr_y, fw, 3.0 * sc, 1.5 * sc) {
                    draw_fill_rect(&mut pm, &fl, tone, mask.as_ref());
                }
            }

            draw_stroke_rect(&mut pm, &pill_path, border_col, stroke_w);
            pm
        }

        // ② 双行信息卡片条 (44px tall, top micro-label + crisp bottom number)
        FloatingPillStyle::TwoLineCard => {
            let pill_h = 44.0 * sc;
            let canvas_h = pill_h + pad * 2.0;
            let mid_y = canvas_h * 0.5;
            let top_px = 9.8 * sc;
            let l_bot_px = 13.5 * sc;
            let r_bot_px = 14.0 * sc;
            let icon_sz = 23.0 * sc;

            let (l_top, l_bot) = if let Some((ref p, ref s)) = day_parts {
                let top_s = match s {
                    Some(sec) => format!("下班 · {}", sec),
                    None => "下班倒计时".to_string(),
                };
                (top_s, p.clone())
            } else {
                (String::new(), String::new())
            };
            let r_top = match (phase, run_state) {
                (_, TimerRunState::Paused) => "已暂停",
                (_, TimerRunState::AwaitingNext) => "已完成",
                (TimerPhase::Focus, TimerRunState::Running) => "专注中",
                (TimerPhase::Focus, TimerRunState::Idle) => "专注",
                (_, TimerRunState::Running) => "休息中",
                (_, TimerRunState::Idle) => "休息",
            };

            let left_w = if day_snapshot.is_some() {
                let tw = measure(&l_top, top_px).max(measure(&l_bot, l_bot_px));
                (14.0 * sc + tw + 14.0 * sc).ceil()
            } else {
                0.0
            };
            let right_w = if let Some(rt) = clean_right {
                let tw = measure(r_top, top_px).max(measure(rt, r_bot_px));
                (13.0 * sc + icon_sz + 8.0 * sc + tw + 15.0 * sc).ceil()
            } else {
                (13.0 * sc + icon_sz + 13.0 * sc).ceil()
            };
            let div_w = if day_snapshot.is_some() { 1.0 * sc } else { 0.0 };
            let pill_w = left_w + div_w + right_w;
            let total_w = (pill_w + pad * 2.0).ceil();

            let mut pm = Pixmap::new(total_w as u32, canvas_h.ceil() as u32).unwrap();
            let px = pad;
            let py = pad;
            let Some(pill_path) = rounded_rect_path(px, py, pill_w, pill_h, 11.0 * sc) else {
                return pm;
            };
            draw_fill_rect(&mut pm, &pill_path, flat_bg, None);

            if day_snapshot.is_some() {
                if let Some(font) = font_opt {
                    draw_text_on_pixmap(&mut pm, font, &l_top, px + 14.0 * sc, mid_y - 8.2 * sc, top_px, amber);
                    draw_text_on_pixmap(&mut pm, font, &l_bot, px + 14.0 * sc, mid_y + 7.2 * sc, l_bot_px, left_col);
                }
                let dx = px + left_w;
                if let Some(div) = rounded_rect_path(dx, py + 10.0 * sc, 1.0 * sc, pill_h - 20.0 * sc, 0.0) {
                    draw_fill_rect(&mut pm, &div, div_col, None);
                }
            }

            let rx = px + left_w + div_w;
            let ix = if clean_right.is_some() { rx + 13.0 * sc } else { rx + (right_w - icon_sz) * 0.5 };
            draw_pomo_icon(&mut pm, ix, mid_y - icon_sz * 0.5, icon_sz);
            if let Some(rt) = clean_right {
                if let Some(font) = font_opt {
                    draw_text_on_pixmap(&mut pm, font, r_top, ix + icon_sz + 8.0 * sc, mid_y - 8.2 * sc, top_px, tone);
                    draw_text_on_pixmap(&mut pm, font, rt, ix + icon_sz + 8.0 * sc, mid_y + 7.2 * sc, r_bot_px, right_col);
                }
            }

            draw_stroke_rect(&mut pm, &pill_path, border_col, stroke_w);
            pm
        }

        // ③ 分体双圆胶囊 (36px tall, two independent pills with 6px gap)
        FloatingPillStyle::SplitCapsules => {
            let pill_h = 36.0 * sc;
            let canvas_h = pill_h + pad * 2.0;
            let mid_y = canvas_h * 0.5;
            let l_px = 12.5 * sc;
            let r_px = 13.5 * sc;
            let icon_sz = 19.0 * sc;
            let dot_r = 3.2 * sc;
            let gap = if day_snapshot.is_some() { 6.0 * sc } else { 0.0 };

            let left_w = if let Some(ref lt) = left_full {
                (14.0 * sc + dot_r * 2.0 + 6.5 * sc + measure(lt, l_px) + 14.0 * sc).ceil()
            } else {
                0.0
            };
            let right_w = if let Some(rt) = clean_right {
                (13.0 * sc + icon_sz + 7.0 * sc + measure(rt, r_px) + 14.0 * sc).ceil()
            } else {
                (12.0 * sc + icon_sz + 12.0 * sc).ceil()
            };
            let total_w = (pad + left_w + gap + right_w + pad).ceil();

            let mut pm = Pixmap::new(total_w as u32, canvas_h.ceil() as u32).unwrap();
            let py = pad;

            if let (Some(snap), Some(ref lt)) = (day_snapshot, &left_full) {
                let lx = pad;
                if let Some(lp) = rounded_rect_path(lx, py, left_w, pill_h, pill_h * 0.5) {
                    draw_fill_rect(&mut pm, &lp, flat_bg, None);
                    let lmask = make_mask(pm.width(), pm.height(), &lp);
                    if let Some(dot) = ellipse_path(lx + 14.0 * sc + dot_r, mid_y - 1.0 * sc, dot_r, dot_r) {
                        draw_fill_rect(&mut pm, &dot, amber, lmask.as_ref());
                    }
                    if let Some(font) = font_opt {
                        draw_text_on_pixmap(&mut pm, font, lt, lx + 14.0 * sc + dot_r * 2.0 + 6.5 * sc, mid_y - 1.0 * sc, l_px, left_col);
                    }
                    let tx = lx + 14.0 * sc;
                    let tw = (left_w - 28.0 * sc).max(12.0);
                    let ty = py + pill_h - 2.8 * sc;
                    if let Some(tr) = rounded_rect_path(tx, ty, tw, 2.6 * sc, 1.3 * sc) {
                        draw_fill_rect(&mut pm, &tr, track_col, lmask.as_ref());
                    }
                    let fw = tw * snap.remaining_fraction().clamp(0.0, 1.0) as f32;
                    if fw > 1.0 {
                        if let Some(fl) = rounded_rect_path(tx, ty, fw, 2.6 * sc, 1.3 * sc) {
                            draw_fill_rect(&mut pm, &fl, amber, lmask.as_ref());
                        }
                    }
                    draw_stroke_rect(&mut pm, &lp, border_col, stroke_w);
                }
            }

            let rx = pad + left_w + gap;
            if let Some(rp) = rounded_rect_path(rx, py, right_w, pill_h, pill_h * 0.5) {
                draw_fill_rect(&mut pm, &rp, flat_bg, None);
                let rmask = make_mask(pm.width(), pm.height(), &rp);
                let ix = if clean_right.is_some() { rx + 13.0 * sc } else { rx + (right_w - icon_sz) * 0.5 };
                draw_pomo_icon(&mut pm, ix, mid_y - 1.0 * sc - icon_sz * 0.5, icon_sz);
                if let Some(rt) = clean_right {
                    if let Some(font) = font_opt {
                        draw_text_on_pixmap(&mut pm, font, rt, ix + icon_sz + 7.0 * sc, mid_y - 1.0 * sc, r_px, right_col);
                    }
                }
                let tx = rx + 14.0 * sc;
                let tw = (right_w - 28.0 * sc).max(12.0);
                let ty = py + pill_h - 2.8 * sc;
                if let Some(tr) = rounded_rect_path(tx, ty, tw, 2.6 * sc, 1.3 * sc) {
                    draw_fill_rect(&mut pm, &tr, track_col, rmask.as_ref());
                }
                if pomo_frac > 0.01 {
                    let fw = tw * pomo_frac;
                    if let Some(fl) = rounded_rect_path(tx, ty, fw, 2.6 * sc, 1.3 * sc) {
                        draw_fill_rect(&mut pm, &fl, tone, rmask.as_ref());
                    }
                }
                draw_stroke_rect(&mut pm, &rp, tone.with_alpha(0.88), stroke_w);
            }

            pm
        }

        // ④ 底轨分栏卡片条 (40px tall, full-height divider strictly splitting the two aligned 4px bottom tracks)
        FloatingPillStyle::BottomTrackCard => {
            let pill_h = 40.0 * sc;
            let bar_h = 4.0 * sc;
            let canvas_h = pill_h + pad * 2.0;
            let text_cy = pad + (pill_h - bar_h) * 0.5;
            let l_px = 12.8 * sc;
            let r_px = 14.0 * sc;
            let icon_sz = 21.0 * sc;

            let left_w = if let Some(ref lt) = left_full {
                (14.0 * sc + measure(lt, l_px) + 14.0 * sc).ceil()
            } else {
                0.0
            };
            let right_w = if let Some(rt) = clean_right {
                (13.0 * sc + icon_sz + 8.0 * sc + measure(rt, r_px) + 15.0 * sc).ceil()
            } else {
                (13.0 * sc + icon_sz + 13.0 * sc).ceil()
            };
            let div_w = if day_snapshot.is_some() { 1.0 * sc } else { 0.0 };
            let pill_w = left_w + div_w + right_w;
            let total_w = (pill_w + pad * 2.0).ceil();

            let mut pm = Pixmap::new(total_w as u32, canvas_h.ceil() as u32).unwrap();
            let px = pad;
            let py = pad;
            let Some(pill_path) = rounded_rect_path(px, py, pill_w, pill_h, 10.0 * sc) else {
                return pm;
            };
            draw_fill_rect(&mut pm, &pill_path, flat_bg, None);
            let mask = make_mask(pm.width(), pm.height(), &pill_path);
            let bar_y = py + pill_h - bar_h;

            if let (Some(snap), Some(ref lt)) = (day_snapshot, &left_full) {
                if let Some(font) = font_opt {
                    draw_text_on_pixmap(&mut pm, font, lt, px + 14.0 * sc, text_cy, l_px, left_muted);
                }
                // Strictly column-aligned left track & amber fill
                if let Some(ltr) = rounded_rect_path(px, bar_y, left_w, bar_h, 0.0) {
                    draw_fill_rect(&mut pm, &ltr, track_col, mask.as_ref());
                }
                let lfw = left_w * snap.remaining_fraction().clamp(0.0, 1.0) as f32;
                if lfw > 1.0 {
                    if let Some(lfl) = rounded_rect_path(px, bar_y, lfw, bar_h, 0.0) {
                        draw_fill_rect(&mut pm, &lfl, amber, mask.as_ref());
                    }
                }
                // Full-height 1px vertical divider strictly separating the two columns and tracks
                let dx = px + left_w;
                if let Some(div) = rounded_rect_path(dx, py, div_w, pill_h, 0.0) {
                    draw_fill_rect(&mut pm, &div, div_col, mask.as_ref());
                }
            }

            let rx = px + left_w + div_w;
            let ix = if clean_right.is_some() { rx + 13.0 * sc } else { rx + (right_w - icon_sz) * 0.5 };
            draw_pomo_icon(&mut pm, ix, text_cy - icon_sz * 0.5, icon_sz);
            if let Some(rt) = clean_right {
                if let Some(font) = font_opt {
                    draw_text_on_pixmap(&mut pm, font, rt, ix + icon_sz + 8.0 * sc, text_cy, r_px, right_col);
                }
            }
            // Strictly column-aligned right track & focus/break fill
            if let Some(rtr) = rounded_rect_path(rx, bar_y, right_w, bar_h, 0.0) {
                draw_fill_rect(&mut pm, &rtr, track_col, mask.as_ref());
            }
            if pomo_frac > 0.01 {
                let rfw = right_w * pomo_frac;
                if let Some(rfl) = rounded_rect_path(rx, bar_y, rfw, bar_h, 0.0) {
                    draw_fill_rect(&mut pm, &rfl, tone, mask.as_ref());
                }
            }

            draw_stroke_rect(&mut pm, &pill_path, border_col, stroke_w);
            pm
        }
    }
}

/// Renders our flagship **100% backgroundless, transparent pure flat Tomato App Icon**!
pub fn render_app_icon_pixmap(size: u32) -> Pixmap {
    let mut pm = Pixmap::new(size, size).unwrap();
    let s = size as f32;
    let pad = s * 0.04;
    let inner = s - pad * 2.0;
    draw_clay_tomato(
        &mut pm,
        pad,
        pad,
        inner,
        inner,
        TomatoVisualState::Completed,
        FIXED_FOCUS_ACCENT,
        true,
    );
    pm
}

// MARK: - Conversion Helpers

pub fn pixmap_to_egui_color_image(pm: &Pixmap) -> egui::ColorImage {
    let w = pm.width() as usize;
    let h = pm.height() as usize;
    let mut rgba = vec![0u8; w * h * 4];
    for (dst, src) in rgba.chunks_exact_mut(4).zip(pm.data().chunks_exact(4)) {
        let a = src[3] as f32 / 255.0;
        if a > 0.001 {
            dst[0] = ((src[0] as f32 / a).clamp(0.0, 255.0)).round() as u8;
            dst[1] = ((src[1] as f32 / a).clamp(0.0, 255.0)).round() as u8;
            dst[2] = ((src[2] as f32 / a).clamp(0.0, 255.0)).round() as u8;
            dst[3] = src[3];
        }
    }
    egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba)
}

pub fn pixmap_to_unpremul_rgba(pm: &Pixmap) -> Vec<u8> {
    let mut rgba = vec![0u8; pm.data().len()];
    for (dst, src) in rgba.chunks_exact_mut(4).zip(pm.data().chunks_exact(4)) {
        let a = src[3] as f32 / 255.0;
        if a > 0.001 {
            dst[0] = ((src[0] as f32 / a).clamp(0.0, 255.0)).round() as u8;
            dst[1] = ((src[1] as f32 / a).clamp(0.0, 255.0)).round() as u8;
            dst[2] = ((src[2] as f32 / a).clamp(0.0, 255.0)).round() as u8;
            dst[3] = src[3];
        }
    }
    rgba
}

pub fn pixmap_to_premul_bgra(pm: &Pixmap) -> Vec<u8> {
    let mut bgra = vec![0u8; pm.data().len()];
    for (dst, src) in bgra.chunks_exact_mut(4).zip(pm.data().chunks_exact(4)) {
        dst[0] = src[2];
        dst[1] = src[1];
        dst[2] = src[0];
        dst[3] = src[3];
    }
    bgra
}

pub fn render_tomato_pixmap(
    w: u32,
    h: u32,
    state: TomatoVisualState,
    active_base: Rgb,
    is_dark: bool,
) -> Pixmap {
    let mut pm = Pixmap::new(w, h).unwrap();
    draw_clay_tomato(&mut pm, 0.0, 0.0, w as f32, h as f32, state, active_base, is_dark);
    pm
}

pub fn render_break_icon_pixmap(
    w: u32,
    h: u32,
    style: BreakIconStyle,
    state: TomatoVisualState,
    active_base: Rgb,
    is_dark: bool,
) -> Pixmap {
    let mut pm = Pixmap::new(w, h).unwrap();
    draw_clay_break_icon(&mut pm, style, 0.0, 0.0, w as f32, h as f32, state, active_base, is_dark);
    pm
}
