use std::collections::HashMap;
use std::f32::consts::PI;

use egui::{
    Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Id, Order,
    Painter, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, TextureHandle, TextureOptions,
    Ui, Vec2,
};

use crate::artwork::{self, editorial_accent, TomatoVisualState};
use crate::models::{BreakIconStyle, MenuBarTextColorPreset, Rgb};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelTab {
    Timer,
    DayCountdown,
    History,
    Settings,
}

impl PanelTab {
    pub const ALL: [PanelTab; 4] = [
        PanelTab::Timer,
        PanelTab::DayCountdown,
        PanelTab::History,
        PanelTab::Settings,
    ];

    pub fn title(self) -> &'static str {
        match self {
            PanelTab::Timer => "专注",
            PanelTab::DayCountdown => "倒计时",
            PanelTab::History => "统计",
            PanelTab::Settings => "设置",
        }
    }
}

// MARK: - Windows 11 Multi-Weight Typography (Regular / SemiBold / Semilight Display)

pub fn font_regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn font_semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

pub fn font_display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("display".into()))
}

pub fn install_cjk_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let load = |fonts: &mut FontDefinitions, key: &str, paths: &[&str]| -> bool {
        for path in paths {
            if let Ok(bytes) = std::fs::read(path) {
                fonts
                    .font_data
                    .insert(key.to_owned(), FontData::from_owned(bytes).into());
                return true;
            }
        }
        false
    };

    let has_reg_lat = load(&mut fonts, "segoe_reg", &["C:\\Windows\\Fonts\\segoeui.ttf", "C:\\Windows\\Fonts\\SegUIVar.ttf"]);
    let has_sb_lat = load(&mut fonts, "segoe_sb", &["C:\\Windows\\Fonts\\seguisb.ttf", "C:\\Windows\\Fonts\\segoeuib.ttf"]);
    let has_disp_lat = load(&mut fonts, "segoe_disp", &["C:\\Windows\\Fonts\\segoeuisl.ttf", "C:\\Windows\\Fonts\\segoeuil.ttf", "C:\\Windows\\Fonts\\segoeui.ttf"]);

    let has_cjk_reg = load(&mut fonts, "cjk_reg", &["C:\\Windows\\Fonts\\msyh.ttc", "C:\\Windows\\Fonts\\simhei.ttf"]);
    let has_cjk_sb = load(&mut fonts, "cjk_sb", &["C:\\Windows\\Fonts\\msyhbd.ttc", "C:\\Windows\\Fonts\\msyh.ttc"]);
    let has_cjk_light = load(&mut fonts, "cjk_light", &["C:\\Windows\\Fonts\\msyhl.ttc", "C:\\Windows\\Fonts\\msyh.ttc"]);

    let mut prop_chain = Vec::new();
    if has_reg_lat { prop_chain.push("segoe_reg".to_owned()); }
    if has_cjk_reg { prop_chain.push("cjk_reg".to_owned()); }
    let base_prop: Vec<String> = {
        let prop_entry = fonts.families.entry(FontFamily::Proportional).or_default();
        for (i, k) in prop_chain.into_iter().enumerate() {
            prop_entry.insert(i, k);
        }
        prop_entry.clone()
    };
    if has_cjk_reg {
        fonts.families.entry(FontFamily::Monospace).or_default().push("cjk_reg".to_owned());
    }

    let mut sb_chain = Vec::new();
    if has_sb_lat { sb_chain.push("segoe_sb".to_owned()); } else if has_reg_lat { sb_chain.push("segoe_reg".to_owned()); }
    if has_cjk_sb { sb_chain.push("cjk_sb".to_owned()); } else if has_cjk_reg { sb_chain.push("cjk_reg".to_owned()); }
    sb_chain.extend(base_prop.iter().cloned());
    fonts.families.insert(FontFamily::Name("semibold".into()), sb_chain);

    let mut disp_chain = Vec::new();
    if has_disp_lat { disp_chain.push("segoe_disp".to_owned()); } else if has_reg_lat { disp_chain.push("segoe_reg".to_owned()); }
    if has_cjk_light { disp_chain.push("cjk_light".to_owned()); } else if has_cjk_reg { disp_chain.push("cjk_reg".to_owned()); }
    disp_chain.extend(base_prop.iter().cloned());
    fonts.families.insert(FontFamily::Name("display".into()), disp_chain);

    ctx.set_fonts(fonts);
}

// MARK: - Clean Modern Flat Palette (Zero Shadows, Zero Gradients, Crisp Surface Contrast)

pub fn canvas_bg(is_dark: bool) -> Color32 {
    if is_dark {
        Color32::from_rgb(24, 25, 30)
    } else {
        Color32::from_rgb(246, 247, 249)
    }
}

pub fn surface_bg(is_dark: bool) -> Color32 {
    if is_dark {
        Color32::from_rgb(33, 35, 42)
    } else {
        Color32::from_rgb(255, 255, 255)
    }
}

pub fn surface_subtle(is_dark: bool) -> Color32 {
    if is_dark {
        Color32::from_rgb(29, 31, 37)
    } else {
        Color32::from_rgb(248, 249, 251)
    }
}

pub fn recessed_well_bg(is_dark: bool) -> Color32 {
    if is_dark {
        Color32::from_rgb(28, 30, 36)
    } else {
        Color32::from_rgb(236, 238, 243)
    }
}

pub fn hairline(is_dark: bool) -> Color32 {
    if is_dark {
        Color32::from_rgb(47, 50, 59)
    } else {
        Color32::from_rgb(228, 231, 237)
    }
}

pub fn hairline_strong(is_dark: bool) -> Color32 {
    if is_dark {
        Color32::from_rgb(66, 70, 82)
    } else {
        Color32::from_rgb(204, 209, 219)
    }
}

pub fn hover_bg(is_dark: bool) -> Color32 {
    if is_dark {
        Color32::from_rgb(42, 45, 54)
    } else {
        Color32::from_rgb(240, 242, 246)
    }
}

pub fn active_neutral_bg(is_dark: bool) -> Color32 {
    if is_dark {
        Color32::from_rgb(48, 51, 61)
    } else {
        Color32::from_rgb(255, 255, 255)
    }
}

pub fn text_primary(is_dark: bool) -> Color32 {
    if is_dark {
        Color32::from_rgb(242, 243, 247)
    } else {
        Color32::from_rgb(24, 26, 32)
    }
}

pub fn text_secondary(is_dark: bool) -> Color32 {
    if is_dark {
        Color32::from_rgb(158, 162, 174)
    } else {
        Color32::from_rgb(94, 99, 112)
    }
}

pub fn text_tertiary(is_dark: bool) -> Color32 {
    if is_dark {
        Color32::from_rgb(108, 113, 126)
    } else {
        Color32::from_rgb(144, 149, 162)
    }
}

/// Solid sRGB-safe blend (eliminates egui_glow dark-mode alpha washout)
pub fn blend_c32(bg: Color32, fg: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |a: u8, b: u8| ((a as f32) + (b as f32 - a as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(mix(bg.r(), fg.r()), mix(bg.g(), fg.g()), mix(bg.b(), fg.b()))
}

// MARK: - Crisp Flat Card Container (Zero drop shadows, zero specular bevel lines)

pub fn flat_card<R>(
    ui: &mut Ui,
    is_dark: bool,
    margin: egui::Margin,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    egui::Frame::NONE
        .fill(surface_bg(is_dark))
        .stroke(Stroke::new(1.0_f32, hairline(is_dark)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(margin)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add_contents(ui)
        })
        .inner
}

pub fn subtle_divider(ui: &mut Ui, is_dark: bool) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
    ui.painter().line_segment(
        [Pos2::new(r.left(), r.center().y), Pos2::new(r.right(), r.center().y)],
        Stroke::new(1.0_f32, hairline(is_dark)),
    );
}

pub fn apply_egui_visuals(ctx: &egui::Context, is_dark: bool, accent: Rgb) {
    let mut v = if is_dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let tone = editorial_accent(accent);
    v.panel_fill = canvas_bg(is_dark);
    v.window_fill = surface_bg(is_dark);
    v.override_text_color = Some(text_primary(is_dark));
    v.selection.bg_fill = blend_c32(surface_bg(is_dark), tone.to_color32(), 0.22);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, hairline(is_dark));
    v.widgets.inactive.bg_fill = surface_bg(is_dark);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, hairline(is_dark));
    v.widgets.inactive.corner_radius = CornerRadius::same(8);
    v.widgets.hovered.bg_fill = hover_bg(is_dark);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, hairline_strong(is_dark));
    v.widgets.hovered.corner_radius = CornerRadius::same(8);
    v.widgets.active.bg_fill = active_neutral_bg(is_dark);
    v.widgets.active.corner_radius = CornerRadius::same(8);
    v.window_corner_radius = CornerRadius::same(10);
    v.popup_shadow = egui::Shadow::NONE;
    v.window_shadow = egui::Shadow::NONE;
    ctx.set_visuals(v);

    ctx.style_mut(|s| {
        s.spacing.button_padding = Vec2::new(12.0, 6.0);
        s.spacing.item_spacing = Vec2::new(8.0, 6.0);
        s.spacing.scroll = egui::style::ScrollStyle::floating();
    });
}

// MARK: - Crisp Flat Controls (Zero shadows, zero bevels, exact text centering)

#[derive(Clone, Copy)]
pub enum PrimaryIcon {
    Play,
    Pause,
}

pub fn fluent_primary_button(
    ui: &mut Ui,
    width: f32,
    height: f32,
    label: &str,
    icon_kind: PrimaryIcon,
    is_accent_filled: bool,
    accent: Rgb,
    is_dark: bool,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let r = 10u8;
    let tone = editorial_accent(accent);

    let (bg, fg, border) = if is_accent_filled {
        let base = if resp.is_pointer_button_down_on() {
            tone.blend(Rgb::rgb(0.0, 0.0, 0.0), 0.12)
        } else if resp.hovered() {
            tone.blend(Rgb::rgb(0.0, 0.0, 0.0), 0.06)
        } else {
            tone
        };
        (base.to_color32(), Color32::WHITE, Stroke::NONE)
    } else {
        let bc = if resp.is_pointer_button_down_on() {
            recessed_well_bg(is_dark)
        } else if resp.hovered() {
            hover_bg(is_dark)
        } else {
            surface_bg(is_dark)
        };
        (
            bc,
            text_primary(is_dark),
            Stroke::new(1.0_f32, hairline_strong(is_dark)),
        )
    };

    ui.painter().rect(rect, CornerRadius::same(r), bg, border, egui::StrokeKind::Inside);

    let fid = font_semibold(14.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), fid.clone(), fg);
    let icon_sz = 12.0_f32;
    let gap = 9.0_f32;
    let content_w = icon_sz + gap + galley.size().x;
    let start_x = rect.center().x - content_w * 0.5;
    let icon_cx = start_x + icon_sz * 0.5;
    let text_x = start_x + icon_sz + gap;

    match icon_kind {
        PrimaryIcon::Play => draw_icon_play(ui.painter(), Pos2::new(icon_cx, rect.center().y), icon_sz, fg),
        PrimaryIcon::Pause => draw_icon_pause(ui.painter(), Pos2::new(icon_cx, rect.center().y), icon_sz, fg),
    }
    ui.painter().text(
        Pos2::new(text_x, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        fid,
        fg,
    );
    resp
}

pub fn fluent_button(ui: &mut Ui, label: &str, is_dark: bool, enabled: bool, font_size: f32) -> Response {
    let fg = if !enabled {
        text_tertiary(is_dark)
    } else {
        text_primary(is_dark)
    };
    let fid = font_semibold(font_size);
    let galley = ui.painter().layout_no_wrap(label.to_string(), fid.clone(), fg);
    let sz = Vec2::new((galley.size().x + 24.0).max(52.0), (galley.size().y + 13.0).max(29.0));
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(sz, sense);

    let bg = if !enabled {
        surface_subtle(is_dark)
    } else if resp.is_pointer_button_down_on() {
        recessed_well_bg(is_dark)
    } else if resp.hovered() {
        hover_bg(is_dark)
    } else {
        surface_bg(is_dark)
    };
    let border = if enabled && resp.hovered() {
        hairline_strong(is_dark)
    } else {
        hairline(is_dark)
    };
    ui.painter().rect(rect, CornerRadius::same(8), bg, Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, fid, fg);
    resp
}

pub fn fluent_segmented<T: Copy + PartialEq>(
    ui: &mut Ui,
    items: &[(T, &str)],
    selected: &mut T,
    accent: Rgb,
    is_dark: bool,
    full_width: Option<f32>,
    height: f32,
    font_size: f32,
) -> bool {
    let mut changed = false;
    let pad = 3.0_f32;
    let n = items.len().max(1);

    let widths: Vec<f32> = if let Some(fw) = full_width {
        let each = ((fw - pad * 2.0) / n as f32).max(36.0);
        vec![each; n]
    } else {
        items
            .iter()
            .map(|(_, lbl)| {
                let g = ui.painter().layout_no_wrap(lbl.to_string(), font_semibold(font_size), text_primary(is_dark));
                (g.size().x + 22.0).max(34.0)
            })
            .collect()
    };
    let total_w: f32 = widths.iter().sum::<f32>() + pad * 2.0;

    let (tray_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, height), Sense::hover());
    ui.painter().rect_filled(tray_rect, CornerRadius::same(8), recessed_well_bg(is_dark));

    let mut x = tray_rect.left() + pad;
    let tone = editorial_accent(accent).to_color32();
    for (idx, &(val, lbl)) in items.iter().enumerate() {
        let w = widths[idx];
        let seg_r = Rect::from_min_size(Pos2::new(x, tray_rect.top() + pad), Vec2::new(w, height - pad * 2.0));
        let seg_id = ui.id().with(("fseg", idx, lbl, tray_rect.left() as i32));
        let resp = ui.interact(seg_r, seg_id, Sense::click());
        let is_sel = *selected == val;

        if is_sel {
            ui.painter().rect(
                seg_r,
                CornerRadius::same(6),
                surface_bg(is_dark),
                Stroke::new(1.0_f32, hairline(is_dark)),
                egui::StrokeKind::Inside,
            );
            let bar = Rect::from_center_size(Pos2::new(seg_r.center().x, seg_r.bottom() - 2.0), Vec2::new(14.0, 2.0));
            ui.painter().rect_filled(bar, CornerRadius::same(1), tone);
        } else if resp.hovered() {
            ui.painter().rect_filled(
                seg_r,
                CornerRadius::same(6),
                blend_c32(recessed_well_bg(is_dark), surface_bg(is_dark), 0.50),
            );
        }

        let fg = if is_sel || resp.hovered() {
            text_primary(is_dark)
        } else {
            text_secondary(is_dark)
        };
        ui.painter().text(
            Pos2::new(seg_r.center().x, seg_r.center().y - if is_sel { 0.5 } else { 0.0 }),
            Align2::CENTER_CENTER,
            lbl,
            if is_sel { font_semibold(font_size) } else { font_regular(font_size) },
            fg,
        );

        if resp.clicked() && !is_sel {
            *selected = val;
            changed = true;
        }
        x += w;
    }
    changed
}

/// Crisp Flat Custom Dropdown (zero drop shadows, crisp hairline border flyout)
pub fn fluent_dropdown<T: Copy + PartialEq>(
    ui: &mut Ui,
    id_salt: &str,
    width: f32,
    selected: &mut T,
    selected_label: &str,
    options: &[(T, String)],
    accent: Rgb,
    is_dark: bool,
) -> bool {
    let mut changed = false;
    let popup_id = Id::new(("fluent_dd_popup", id_salt));
    let mut is_open = ui.ctx().memory(|m| m.data.get_temp::<bool>(popup_id).unwrap_or(false));

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::click());
    if resp.clicked() {
        is_open = !is_open;
    }

    let bg = if is_open || resp.hovered() {
        hover_bg(is_dark)
    } else {
        surface_subtle(is_dark)
    };
    let border = if is_open {
        editorial_accent(accent).to_color32()
    } else if resp.hovered() {
        hairline_strong(is_dark)
    } else {
        hairline(is_dark)
    };
    ui.painter().rect(rect, CornerRadius::same(7), bg, Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);

    ui.painter().text(
        Pos2::new(rect.left() + 11.0, rect.center().y),
        Align2::LEFT_CENTER,
        selected_label,
        font_regular(12.0),
        text_primary(is_dark),
    );
    draw_icon_chevron_down(
        ui.painter(),
        Pos2::new(rect.right() - 13.0, rect.center().y),
        10.0,
        if is_open { editorial_accent(accent).to_color32() } else { text_secondary(is_dark) },
    );

    if is_open {
        let mut close_now = false;
        let max_h = 216.0_f32;
        let content_h = (options.len() as f32 * 30.0 + 10.0).min(max_h);
        let screen = ui.ctx().screen_rect();
        let pop_y = if rect.bottom() + 4.0 + content_h <= screen.bottom() - 8.0 {
            rect.bottom() + 4.0
        } else {
            (rect.top() - 4.0 - content_h).max(screen.top() + 8.0)
        };
        let pop_pos = Pos2::new(rect.left().min(screen.right() - width - 8.0).max(8.0), pop_y);
        let area_resp = egui::Area::new(popup_id.with("area"))
            .order(Order::Foreground)
            .fixed_pos(pop_pos)
            .show(ui.ctx(), |ui| {
                let frame = egui::Frame::NONE
                    .fill(surface_bg(is_dark))
                    .stroke(Stroke::new(1.0_f32, hairline_strong(is_dark)))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(4));
                frame.show(ui, |ui| {
                    ui.set_width((width - 8.0).max(80.0));
                    egui::ScrollArea::vertical()
                        .max_height(max_h - 8.0)
                        .id_salt(popup_id.with("scroll"))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            let tone = editorial_accent(accent).to_color32();
                            for (val, text) in options {
                                let is_sel = *selected == *val;
                                let (ir, iresp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 28.0),
                                    Sense::click(),
                                );
                                if is_sel {
                                    ui.painter().rect_filled(ir, CornerRadius::same(6), hover_bg(is_dark));
                                    let pill = Rect::from_center_size(
                                        Pos2::new(ir.left() + 3.0, ir.center().y),
                                        Vec2::new(3.0, 14.0),
                                    );
                                    ui.painter().rect_filled(pill, CornerRadius::same(2), tone);
                                } else if iresp.hovered() {
                                    ui.painter().rect_filled(ir, CornerRadius::same(6), hover_bg(is_dark));
                                }
                                ui.painter().text(
                                    Pos2::new(ir.left() + 11.0, ir.center().y),
                                    Align2::LEFT_CENTER,
                                    text,
                                    if is_sel { font_semibold(12.0) } else { font_regular(12.0) },
                                    if is_sel { text_primary(is_dark) } else { text_secondary(is_dark) },
                                );
                                if iresp.clicked() {
                                    *selected = *val;
                                    changed = true;
                                    close_now = true;
                                }
                            }
                        });
                });
            });

        let esc = ui.ctx().input(|i| i.key_pressed(egui::Key::Escape));
        let clicked_outside = ui.ctx().input(|i| {
            i.pointer.any_pressed()
                && i.pointer.interact_pos().map_or(false, |p| {
                    !rect.contains(p) && !area_resp.response.rect.contains(p)
                })
        });
        if close_now || esc || clicked_outside {
            is_open = false;
        }
    }

    ui.ctx().memory_mut(|m| m.data.insert_temp(popup_id, is_open));
    changed
}

pub fn draw_hud_text_color_dropdown(
    ui: &mut Ui,
    id_salt: &str,
    label: &str,
    selected: &mut MenuBarTextColorPreset,
    custom_hue: &mut f64,
    accent: Rgb,
    is_dark: bool,
) {
    let opts: Vec<(MenuBarTextColorPreset, String)> = MenuBarTextColorPreset::ALL
        .iter()
        .map(|&p| (p, p.title().to_string()))
        .collect();
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).font(font_regular(12.0)).color(text_primary(is_dark)));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            fluent_dropdown(ui, id_salt, 134.0, selected, selected.title(), &opts, accent, is_dark);
        });
    });
    if *selected == MenuBarTextColorPreset::Custom {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("色相微调").font(font_regular(11.0)).color(text_secondary(is_dark)));
            let mut h = *custom_hue as f32;
            if ui.add(egui::Slider::new(&mut h, 0.0..=1.0).show_value(false)).changed() {
                *custom_hue = h as f64;
            }
        });
    }
}

/// Clean Flat Toggle Switch
pub fn toggle_switch(ui: &mut Ui, on: &mut bool, accent: Rgb, is_dark: bool) -> Response {
    let size = Vec2::new(38.0, 20.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool(resp.id, *on);
    let tone = editorial_accent(accent);
    let off_bg = recessed_well_bg(is_dark);
    let off_stroke = hairline_strong(is_dark);
    let bg = blend_c32(off_bg, tone.to_color32(), t);
    let border = blend_c32(off_stroke, tone.to_color32(), t);
    ui.painter().rect(
        rect,
        CornerRadius::same(10),
        bg,
        Stroke::new(1.0_f32, border),
        egui::StrokeKind::Inside,
    );
    let knob_x = egui::lerp(rect.left() + 10.0..=rect.right() - 10.0, t);
    let knob_r = 6.2_f32;
    let knob_col = if *on {
        Color32::WHITE
    } else if is_dark {
        Color32::from_rgb(184, 188, 200)
    } else {
        Color32::from_rgb(112, 118, 132)
    };
    ui.painter().circle_filled(Pos2::new(knob_x, rect.center().y), knob_r, knob_col);
    resp
}

pub fn setting_toggle_row(
    ui: &mut Ui,
    title: &str,
    subtitle: Option<&str>,
    on: &mut bool,
    accent: Rgb,
    is_dark: bool,
) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(title).font(font_regular(12.5)).color(text_primary(is_dark)));
            if let Some(sub) = subtitle {
                ui.label(RichText::new(sub).font(font_regular(10.5)).color(text_tertiary(is_dark)));
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            toggle_switch(ui, on, accent, is_dark);
        });
    });
}

// MARK: - Crisp Flat Vector Icons

pub fn draw_nav_timer(p: &Painter, c: Pos2, col: Color32, fill: Color32) {
    let dial_c = c + Vec2::new(0.0, 1.1);
    let r = 5.9;
    let st = Stroke::new(1.45_f32, col);
    p.circle_filled(dial_c, r - 0.4, fill);
    p.line_segment([c + Vec2::new(0.0, -4.8), c + Vec2::new(0.0, -6.7)], st);
    p.line_segment([c + Vec2::new(-2.1, -6.8), c + Vec2::new(2.1, -6.8)], Stroke::new(1.55_f32, col));
    p.circle_stroke(dial_c, r, st);
    p.line_segment([dial_c, dial_c + Vec2::new(0.0, -3.0)], st);
    p.line_segment([dial_c, dial_c + Vec2::new(2.6, 1.3)], st);
    p.circle_filled(dial_c, 1.2, col);
}

pub fn draw_nav_day(p: &Painter, c: Pos2, col: Color32, fill: Color32) {
    let st = Stroke::new(1.45_f32, col);
    let hy = c.y + 3.6;
    let r = 4.0;
    let mut disc = Vec::with_capacity(16);
    for i in 0..=14 {
        let a = PI + PI * (i as f32 / 14.0);
        disc.push(Pos2::new(c.x + r * a.cos(), hy + r * a.sin()));
    }
    p.add(Shape::convex_polygon(disc.clone(), fill, Stroke::NONE));
    p.add(Shape::line(disc, st));
    p.line_segment([Pos2::new(c.x, hy - 6.1), Pos2::new(c.x, hy - 8.1)], st);
    p.line_segment([Pos2::new(c.x - 4.4, hy - 4.4), Pos2::new(c.x - 5.8, hy - 5.8)], st);
    p.line_segment([Pos2::new(c.x + 4.4, hy - 4.4), Pos2::new(c.x + 5.8, hy - 5.8)], st);
    p.line_segment([Pos2::new(c.x - 6.6, hy), Pos2::new(c.x + 6.6, hy)], Stroke::new(1.55_f32, col));
}

pub fn draw_nav_stats(p: &Painter, c: Pos2, col: Color32, fill: Color32) {
    let st = Stroke::new(1.4_f32, col);
    let base_y = c.y + 5.6;
    let bw = 3.4;
    for (dx, h) in [(-4.7_f32, 5.6_f32), (0.0, 11.2), (4.7, 8.0)] {
        let r = Rect::from_min_max(
            Pos2::new(c.x + dx - bw * 0.5, base_y - h),
            Pos2::new(c.x + dx + bw * 0.5, base_y),
        );
        p.rect(r, CornerRadius::same(1), fill, st, egui::StrokeKind::Inside);
    }
}

pub fn draw_nav_settings(p: &Painter, c: Pos2, col: Color32, fill: Color32) {
    let st = Stroke::new(1.4_f32, col);
    for (dy, kx) in [(-4.2_f32, -2.2_f32), (0.0, 2.6), (4.2, -0.7)] {
        let y = c.y + dy;
        let knob = Pos2::new(c.x + kx, y);
        p.line_segment([Pos2::new(c.x - 6.4, y), Pos2::new(knob.x - 2.1, y)], st);
        p.line_segment([Pos2::new(knob.x + 2.1, y), Pos2::new(c.x + 6.4, y)], st);
        p.circle_filled(knob, 2.2, fill);
        p.circle_stroke(knob, 2.2, Stroke::new(1.4_f32, col));
    }
}

pub fn draw_icon_palette(p: &Painter, c: Pos2, col: Color32, fill: Color32) {
    let r = 6.0;
    p.circle_filled(c, r - 0.5, fill);
    p.circle_stroke(c, r, Stroke::new(1.45_f32, col));
    for off in [Vec2::new(-2.2, -1.8), Vec2::new(2.0, -2.0), Vec2::new(2.4, 1.8)] {
        p.circle_filled(c + off, 1.25, col);
    }
}

pub fn draw_icon_hud(p: &Painter, c: Pos2, col: Color32, fill: Color32) {
    let rect = Rect::from_center_size(c, Vec2::new(13.0, 7.6));
    p.rect(rect, CornerRadius::same(4), fill, Stroke::new(1.45_f32, col), egui::StrokeKind::Inside);
    p.circle_filled(Pos2::new(rect.left() + 4.0, rect.center().y), 1.5, col);
    p.line_segment([Pos2::new(rect.left() + 7.2, rect.center().y), Pos2::new(rect.right() - 2.6, rect.center().y)], Stroke::new(1.4_f32, col));
}

pub fn draw_icon_bell(p: &Painter, c: Pos2, col: Color32, fill: Color32) {
    let st = Stroke::new(1.45_f32, col);
    let body = Rect::from_center_size(c + Vec2::new(0.0, -0.4), Vec2::new(9.2, 8.6));
    p.rect(body, CornerRadius { nw: 5, ne: 5, sw: 1, se: 1 }, fill, st, egui::StrokeKind::Inside);
    p.line_segment([Pos2::new(c.x - 6.0, c.y + 3.8), Pos2::new(c.x + 6.0, c.y + 3.8)], st);
    p.circle_filled(Pos2::new(c.x, c.y + 5.7), 1.3, col);
}

pub fn draw_icon_reset(p: &Painter, c: Pos2, sz: f32, col: Color32, fill: Color32) {
    let r = sz * 0.36;
    let st = Stroke::new(1.5_f32, col);
    p.circle_filled(c, r * 0.82, fill);
    let mut pts = Vec::with_capacity(24);
    let a0 = -PI * 0.62;
    let a1 = PI * 1.15;
    for i in 0..=22 {
        let a = a0 + (a1 - a0) * (i as f32 / 22.0);
        pts.push(Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()));
    }
    p.add(Shape::line(pts, st));
    let tip = Pos2::new(c.x + r * a0.cos(), c.y + r * a0.sin());
    let head = vec![
        tip + Vec2::new(-sz * 0.06, -sz * 0.16),
        tip + Vec2::new(sz * 0.22, -sz * 0.02),
        tip + Vec2::new(-sz * 0.04, sz * 0.12),
    ];
    p.add(Shape::convex_polygon(head, col, Stroke::NONE));
}

pub fn draw_icon_play(p: &Painter, c: Pos2, sz: f32, col: Color32) {
    let dx = sz * 0.06;
    let pts = vec![
        Pos2::new(c.x - sz * 0.30 + dx, c.y - sz * 0.38),
        Pos2::new(c.x + sz * 0.38 + dx, c.y),
        Pos2::new(c.x - sz * 0.30 + dx, c.y + sz * 0.38),
    ];
    p.add(Shape::convex_polygon(pts, col, Stroke::NONE));
}

pub fn draw_icon_pause(p: &Painter, c: Pos2, sz: f32, col: Color32) {
    let bw = (sz * 0.23).max(2.8);
    let bh = sz * 0.72;
    let gap = sz * 0.13;
    let r = CornerRadius::same(1);
    p.rect_filled(Rect::from_center_size(Pos2::new(c.x - gap - bw * 0.5, c.y), Vec2::new(bw, bh)), r, col);
    p.rect_filled(Rect::from_center_size(Pos2::new(c.x + gap + bw * 0.5, c.y), Vec2::new(bw, bh)), r, col);
}

pub fn draw_icon_skip(p: &Painter, c: Pos2, sz: f32, col: Color32, fill: Color32) {
    let tri = vec![
        Pos2::new(c.x - sz * 0.33, c.y - sz * 0.30),
        Pos2::new(c.x + sz * 0.14, c.y),
        Pos2::new(c.x - sz * 0.33, c.y + sz * 0.30),
    ];
    p.add(Shape::convex_polygon(tri.clone(), fill, Stroke::NONE));
    p.add(Shape::closed_line(tri, Stroke::new(1.45_f32, col)));
    let bar = Rect::from_center_size(
        Pos2::new(c.x + sz * 0.27, c.y),
        Vec2::new((sz * 0.14).max(2.0), sz * 0.62),
    );
    p.rect_filled(bar, CornerRadius::same(1), col);
}

pub fn draw_icon_pin(p: &Painter, c: Pos2, sz: f32, col: Color32, fill: Color32, filled: bool) {
    let st = Stroke::new(1.45_f32, col);
    let head = c + Vec2::new(sz * 0.15, -sz * 0.15);
    let needle = c + Vec2::new(-sz * 0.30, sz * 0.30);
    p.line_segment([c + Vec2::new(-sz * 0.03, sz * 0.03), needle], Stroke::new(1.55_f32, col));
    let body = vec![
        head + Vec2::new(-sz * 0.10, -sz * 0.23),
        head + Vec2::new(sz * 0.23, sz * 0.10),
        c + Vec2::new(sz * 0.07, sz * 0.19),
        c + Vec2::new(-sz * 0.19, -sz * 0.07),
    ];
    if filled {
        p.add(Shape::convex_polygon(body, col, Stroke::NONE));
    } else {
        p.add(Shape::convex_polygon(body.clone(), fill, Stroke::NONE));
        p.add(Shape::closed_line(body, st));
    }
}

pub fn draw_icon_minimize(p: &Painter, c: Pos2, sz: f32, col: Color32, fill: Color32) {
    let st = Stroke::new(1.45_f32, col);
    let hw = sz * 0.38;
    let tray = Rect::from_min_max(
        Pos2::new(c.x - hw, c.y + sz * 0.10),
        Pos2::new(c.x + hw, c.y + sz * 0.38),
    );
    p.rect_filled(tray, CornerRadius::same(2), fill);
    let u = vec![
        Pos2::new(tray.left(), tray.top()),
        Pos2::new(tray.left(), tray.bottom()),
        Pos2::new(tray.right(), tray.bottom()),
        Pos2::new(tray.right(), tray.top()),
    ];
    p.add(Shape::line(u, st));
    p.line_segment([Pos2::new(c.x, c.y - sz * 0.36), Pos2::new(c.x, c.y + sz * 0.08)], st);
    p.line_segment([Pos2::new(c.x - sz * 0.18, c.y - sz * 0.08), Pos2::new(c.x, c.y + sz * 0.10)], st);
    p.line_segment([Pos2::new(c.x + sz * 0.18, c.y - sz * 0.08), Pos2::new(c.x, c.y + sz * 0.10)], st);
}

pub fn draw_icon_close(p: &Painter, c: Pos2, sz: f32, col: Color32) {
    let r = sz * 0.28;
    let st = Stroke::new(1.55_f32, col);
    p.line_segment([Pos2::new(c.x - r, c.y - r), Pos2::new(c.x + r, c.y + r)], st);
    p.line_segment([Pos2::new(c.x + r, c.y - r), Pos2::new(c.x - r, c.y + r)], st);
}

pub fn draw_icon_chevron_left(p: &Painter, c: Pos2, sz: f32, col: Color32) {
    let st = Stroke::new(1.6_f32, col);
    let r = sz * 0.24;
    p.line_segment([Pos2::new(c.x + r * 0.55, c.y - r), Pos2::new(c.x - r * 0.55, c.y)], st);
    p.line_segment([Pos2::new(c.x - r * 0.55, c.y), Pos2::new(c.x + r * 0.55, c.y + r)], st);
}

pub fn draw_icon_chevron_right(p: &Painter, c: Pos2, sz: f32, col: Color32) {
    let st = Stroke::new(1.6_f32, col);
    let r = sz * 0.24;
    p.line_segment([Pos2::new(c.x - r * 0.55, c.y - r), Pos2::new(c.x + r * 0.55, c.y)], st);
    p.line_segment([Pos2::new(c.x + r * 0.55, c.y), Pos2::new(c.x - r * 0.55, c.y + r)], st);
}

pub fn draw_icon_chevron_down(p: &Painter, c: Pos2, sz: f32, col: Color32) {
    let st = Stroke::new(1.5_f32, col);
    let r = sz * 0.30;
    p.line_segment([Pos2::new(c.x - r, c.y - r * 0.45), Pos2::new(c.x, c.y + r * 0.55)], st);
    p.line_segment([Pos2::new(c.x, c.y + r * 0.55), Pos2::new(c.x + r, c.y - r * 0.45)], st);
}

pub fn draw_icon_minus(p: &Painter, c: Pos2, sz: f32, col: Color32) {
    let hw = sz * 0.28;
    p.line_segment([Pos2::new(c.x - hw, c.y), Pos2::new(c.x + hw, c.y)], Stroke::new(1.6_f32, col));
}

pub fn draw_icon_plus(p: &Painter, c: Pos2, sz: f32, col: Color32) {
    let hw = sz * 0.28;
    let st = Stroke::new(1.6_f32, col);
    p.line_segment([Pos2::new(c.x - hw, c.y), Pos2::new(c.x + hw, c.y)], st);
    p.line_segment([Pos2::new(c.x, c.y - hw), Pos2::new(c.x, c.y + hw)], st);
}

// MARK: - Cached Vector Texture Store

pub struct TextureCache {
    entries: HashMap<String, TextureHandle>,
}

impl TextureCache {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    pub fn dial_ring(
        &mut self,
        ctx: &egui::Context,
        size: u32,
        progress: f64,
        accent: Rgb,
        line_width: f32,
        is_dark: bool,
    ) -> &TextureHandle {
        let p_key = (progress.clamp(0.0, 1.0) * 360.0).round() as i32;
        let c = editorial_accent(accent).to_color32();
        let key = format!(
            "flatring_{}_{}_{}_{}_{}_{}_{}",
            size, p_key, c.r(), c.g(), c.b(), line_width as i32, is_dark as u8
        );
        self.entries.entry(key.clone()).or_insert_with(|| {
            let pm = artwork::render_dial_ring_pixmap(size, progress, accent, line_width, 0, 0.0, is_dark);
            ctx.load_texture(key, artwork::pixmap_to_egui_color_image(&pm), TextureOptions::LINEAR)
        })
    }

    pub fn tomato(
        &mut self,
        ctx: &egui::Context,
        w: u32,
        h: u32,
        state: TomatoVisualState,
        accent: Rgb,
        is_dark: bool,
    ) -> &TextureHandle {
        let st_key = match state {
            TomatoVisualState::Planned => "P".to_string(),
            TomatoVisualState::Skipped => "S".to_string(),
            TomatoVisualState::Completed => "C".to_string(),
            TomatoVisualState::InProgress(f) => format!("I{}", (f.clamp(0.0, 1.0) * 100.0).round() as i32),
        };
        let c = accent.to_color32();
        let key = format!("ftom_{}_{}_{}_{}_{}_{}_{}", w, h, st_key, c.r(), c.g(), c.b(), is_dark as u8);
        self.entries.entry(key.clone()).or_insert_with(|| {
            let pm = artwork::render_tomato_pixmap(w, h, state, accent, is_dark);
            ctx.load_texture(key, artwork::pixmap_to_egui_color_image(&pm), TextureOptions::LINEAR)
        })
    }

    pub fn break_icon(
        &mut self,
        ctx: &egui::Context,
        w: u32,
        h: u32,
        style: BreakIconStyle,
        state: TomatoVisualState,
        accent: Rgb,
        is_dark: bool,
    ) -> &TextureHandle {
        let st_key = match state {
            TomatoVisualState::Planned => "P".to_string(),
            TomatoVisualState::Skipped => "S".to_string(),
            TomatoVisualState::Completed => "C".to_string(),
            TomatoVisualState::InProgress(f) => format!("I{}", (f.clamp(0.0, 1.0) * 100.0).round() as i32),
        };
        let c = accent.to_color32();
        let key = format!(
            "fbrk_{:?}_{}_{}_{}_{}_{}_{}_{}",
            style, w, h, st_key, c.r(), c.g(), c.b(), is_dark as u8
        );
        self.entries.entry(key.clone()).or_insert_with(|| {
            let pm = artwork::render_break_icon_pixmap(w, h, style, state, accent, is_dark);
            ctx.load_texture(key, artwork::pixmap_to_egui_color_image(&pm), TextureOptions::LINEAR)
        })
    }

    pub fn prune_if_large(&mut self) {
        if self.entries.len() > 260 {
            self.entries.clear();
        }
    }
}
