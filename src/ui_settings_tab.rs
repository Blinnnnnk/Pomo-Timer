use chrono::Local;
use egui::{
    Align2, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, TextureHandle,
    TextureOptions, Ui, Vec2,
};

use crate::artwork::{self, editorial_accent};
use crate::models::{
    AlertSoundOption, FloatingPillStyle, MenuBarIconStyle, MenuBarTimeMode, ProgressDirection,
    TimerRunState, WorkDayCalendar, WorkdayCountdownSnapshot,
};
use crate::platform;
use crate::sound;
use crate::timer_engine::TimerEngine;
use crate::ui_theme::{
    blend_c32, draw_hud_text_color_dropdown, draw_icon_bell, draw_icon_hud, draw_icon_minus,
    draw_icon_palette, draw_icon_plus, draw_nav_timer, flat_card, fluent_button, fluent_dropdown,
    fluent_segmented, font_regular, font_semibold, hairline, hover_bg, recessed_well_bg,
    setting_toggle_row, subtle_divider, surface_bg, surface_subtle, text_primary, text_secondary,
    text_tertiary,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSection {
    Appearance,
    HudAndTray,
    Durations,
    System,
    About,
}

impl SettingsSection {
    const ALL: [SettingsSection; 5] = [
        SettingsSection::Appearance,
        SettingsSection::HudAndTray,
        SettingsSection::Durations,
        SettingsSection::System,
        SettingsSection::About,
    ];

    fn title(self) -> &'static str {
        match self {
            SettingsSection::Appearance => "外观与主题",
            SettingsSection::HudAndTray => "悬浮条与托盘",
            SettingsSection::Durations => "时长与节奏",
            SettingsSection::System => "提醒与系统",
            SettingsSection::About => "关于",
        }
    }
}

pub struct SettingsTabState {
    pub section: SettingsSection,
    pub launch_at_login: bool,
    pub launch_error: Option<String>,
    pub confirming_clear_history: bool,
    preview_tex: Option<TextureHandle>,
    preview_key: String,
    style_card_tex: [Option<TextureHandle>; 4],
    style_cards_key: String,
    about_icon_tex: Option<TextureHandle>,
}

impl Default for SettingsTabState {
    fn default() -> Self {
        Self {
            section: SettingsSection::Appearance,
            launch_at_login: platform::is_launch_at_login_enabled(),
            launch_error: None,
            confirming_clear_history: false,
            preview_tex: None,
            preview_key: String::new(),
            style_card_tex: [None, None, None, None],
            style_cards_key: String::new(),
            about_icon_tex: None,
        }
    }
}

pub fn show_settings_tab(
    ui: &mut Ui,
    engine: &mut TimerEngine,
    state: &mut SettingsTabState,
    is_dark: bool,
    request_quit: &mut bool,
) {
    let active_accent = editorial_accent(engine.active_theme_rgb());
    let total_w = ui.available_width();
    let total_h = ui.available_height();
    let nav_w = 144.0_f32;
    let gap = 16.0_f32;
    let content_w = (total_w - nav_w - gap).max(380.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;

        // ============================================================
        // LEFT FLAT SETTINGS SUB-NAVIGATION
        // ============================================================
        ui.allocate_ui_with_layout(
            Vec2::new(nav_w, total_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.add_space(2.0);
                ui.label(RichText::new("设置").font(font_semibold(16.0)).color(text_primary(is_dark)));
                ui.add_space(12.0);

                let accent_c32 = active_accent.to_color32();
                for sec in SettingsSection::ALL {
                    let sel = state.section == sec;
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(nav_w, 38.0), Sense::click());
                    let bg = if sel {
                        surface_bg(is_dark)
                    } else if resp.hovered() {
                        hover_bg(is_dark)
                    } else {
                        Color32::TRANSPARENT
                    };
                    if sel {
                        ui.painter().rect(
                            rect,
                            CornerRadius::same(8),
                            bg,
                            Stroke::new(1.0_f32, hairline(is_dark)),
                            egui::StrokeKind::Inside,
                        );
                        let ind = Rect::from_center_size(Pos2::new(rect.left() + 3.0, rect.center().y), Vec2::new(3.0, 16.0));
                        ui.painter().rect_filled(ind, CornerRadius::same(1), accent_c32);
                    } else if resp.hovered() {
                        ui.painter().rect_filled(rect, CornerRadius::same(8), bg);
                    }

                    let col = if sel || resp.hovered() {
                        text_primary(is_dark)
                    } else {
                        text_secondary(is_dark)
                    };
                    let fill_base = if bg == Color32::TRANSPARENT { crate::ui_theme::canvas_bg(is_dark) } else { bg };
                    let duotone_fill = if sel {
                        blend_c32(fill_base, accent_c32, 0.22)
                    } else {
                        blend_c32(fill_base, col, 0.14)
                    };
                    let ic = Pos2::new(rect.left() + 20.0, rect.center().y);
                    match sec {
                        SettingsSection::Appearance => draw_icon_palette(ui.painter(), ic, col, duotone_fill),
                        SettingsSection::HudAndTray => draw_icon_hud(ui.painter(), ic, col, duotone_fill),
                        SettingsSection::Durations => draw_nav_timer(ui.painter(), ic, col, duotone_fill),
                        SettingsSection::System => draw_icon_bell(ui.painter(), ic, col, duotone_fill),
                        SettingsSection::About => draw_icon_info(ui.painter(), ic, col, duotone_fill),
                    }
                    ui.painter().text(
                        Pos2::new(rect.left() + 35.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        sec.title(),
                        if sel { font_semibold(12.5) } else { font_regular(12.5) },
                        col,
                    );
                    if resp.clicked() {
                        state.section = sec;
                    }
                    ui.add_space(5.0);
                }

                let rem = (ui.available_height() - 36.0).max(16.0);
                ui.add_space(rem);
                if fluent_button(ui, "退出应用", is_dark, true, 12.0).clicked() {
                    *request_quit = true;
                }
            },
        );

        // ============================================================
        // RIGHT FLAT SETTINGS CONTENT STAGE
        // ============================================================
        ui.allocate_ui_with_layout(
            Vec2::new(content_w, total_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(("settings_subpage", state.section as u8))
                    .show(ui, |ui| match state.section {
                        SettingsSection::Appearance => {
                            show_appearance_section(ui, engine, state, active_accent, is_dark);
                        }
                        SettingsSection::HudAndTray => {
                            show_hud_section(ui, engine, state, active_accent, is_dark);
                        }
                        SettingsSection::Durations => {
                            show_durations_section(ui, engine, active_accent, is_dark);
                        }
                        SettingsSection::System => {
                            show_system_section(ui, engine, state, active_accent, is_dark);
                        }
                        SettingsSection::About => {
                            show_about_section(ui, state, active_accent, is_dark);
                        }
                    });
            },
        );
    });
}

fn show_appearance_section(
    ui: &mut Ui,
    engine: &mut TimerEngine,
    state: &mut SettingsTabState,
    active_accent: crate::models::Rgb,
    is_dark: bool,
) {
    // Card 1: Theme Mode
    flat_card(ui, is_dark, egui::Margin::symmetric(16, 14), |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new("界面外观模式").font(font_semibold(12.5)).color(text_primary(is_dark)));
                ui.label(RichText::new("自动匹配 Windows 11 浅色或深色主题").font(font_regular(10.5)).color(text_tertiary(is_dark)));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mode_opts = [(0, "跟随系统"), (1, "浅色"), (2, "深色")];
                fluent_segmented(
                    ui,
                    &mode_opts,
                    &mut engine.settings.dark_mode_preference,
                    active_accent,
                    is_dark,
                    Some(198.0),
                    30.0,
                    11.5,
                );
            });
        });
    });

    ui.add_space(12.0);

    // Card 2: Floating Pill Style Selector (4 Refined Flat Styles — Preview Only, No Text Labels)
    flat_card(ui, is_dark, egui::Margin::symmetric(16, 14), |ui| {
        ui.label(RichText::new("悬浮条样式").font(font_semibold(12.5)).color(text_primary(is_dark)));
        ui.add_space(10.0);

        let demo_snap = WorkdayCountdownSnapshot::compute(
            Local::now(),
            engine.settings.workday_start_minutes,
            engine.settings.workday_end_minutes,
        );
        let cards_key = format!(
            "{:?}_{:?}_{}_{}_{:?}_{}_{:?}",
            demo_snap.remaining_percentage_int(),
            engine.settings.day_countdown_menu_bar_format,
            engine.settings.menu_bar_icon_style as i32,
            engine.settings.colored_menu_bar_icon,
            engine.current_phase,
            is_dark,
            active_accent.to_color32().to_array(),
        );
        if state.style_cards_key != cards_key {
            for (idx, pill_style) in FloatingPillStyle::ALL.iter().enumerate() {
                let pm = artwork::render_composite_pill_bar(
                    2.0,
                    *pill_style,
                    Some(&demo_snap),
                    engine.settings.day_countdown_menu_bar_format,
                    engine.settings.day_energy_palette,
                    engine.settings.day_countdown_menu_bar_color,
                    engine.settings.day_countdown_custom_hue,
                    Some("24:15"),
                    engine.settings.pomo_menu_bar_text_color,
                    engine.settings.pomo_menu_bar_custom_hue,
                    engine.settings.menu_bar_icon_style,
                    engine.settings.break_icon_style,
                    0.45,
                    0.45,
                    engine.current_phase,
                    TimerRunState::Running,
                    active_accent,
                    engine.settings.colored_menu_bar_icon,
                    is_dark,
                );
                state.style_card_tex[idx] = Some(ui.ctx().load_texture(
                    format!("pill_style_card_{}", idx),
                    artwork::pixmap_to_egui_color_image(&pm),
                    TextureOptions::LINEAR,
                ));
            }
            state.style_cards_key = cards_key;
        }

        let gap = 8.0_f32;
        let card_w = ((ui.available_width() - gap) * 0.5).floor();
        let accent_c32 = active_accent.to_color32();
        for row_idx in 0..2 {
            if row_idx > 0 {
                ui.add_space(gap);
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for col_idx in 0..2 {
                    let idx = row_idx * 2 + col_idx;
                    let pill_style = FloatingPillStyle::ALL[idx];
                    let sel = engine.settings.floating_pill_style == pill_style;
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, 64.0), Sense::click());
                    if resp.clicked() {
                        engine.settings.floating_pill_style = pill_style;
                    }
                    let bg = if sel {
                        recessed_well_bg(is_dark)
                    } else if resp.hovered() {
                        hover_bg(is_dark)
                    } else {
                        surface_subtle(is_dark)
                    };
                    let st = if sel {
                        Stroke::new(1.5_f32, accent_c32)
                    } else {
                        Stroke::new(1.0_f32, hairline(is_dark))
                    };
                    ui.painter().rect(rect, CornerRadius::same(8), bg, st, egui::StrokeKind::Inside);

                    if let Some(ref tex) = state.style_card_tex[idx] {
                        let raw_sz = tex.size_vec2() * 0.5;
                        let max_w = card_w - 22.0;
                        let max_h = 44.0;
                        let fit = (max_w / raw_sz.x).min(max_h / raw_sz.y).min(0.95);
                        let draw_sz = raw_sz * fit;
                        let img_r = Rect::from_center_size(rect.center(), draw_sz);
                        ui.painter().image(
                            tex.id(),
                            img_r,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                }
            });
        }
    });
}

fn show_hud_section(
    ui: &mut Ui,
    engine: &mut TimerEngine,
    state: &mut SettingsTabState,
    active_accent: crate::models::Rgb,
    is_dark: bool,
) {
    flat_card(ui, is_dark, egui::Margin::symmetric(15, 11), |ui| {
        setting_toggle_row(
            ui,
            "显示桌面悬浮条",
            Some("可任意拖动 · 左键开合面板 · 右键快捷菜单"),
            &mut engine.settings.show_floating_pill,
            active_accent,
            is_dark,
        );

        if engine.settings.show_floating_pill {
            ui.add_space(9.0);
            let day_snap = if engine.settings.day_countdown_show_in_menu_bar {
                Some(WorkdayCountdownSnapshot::compute(
                    Local::now(),
                    engine.settings.workday_start_minutes,
                    engine.settings.workday_end_minutes,
                ))
            } else {
                None
            };
            let right_sample = if engine.settings.menu_bar_time_mode == MenuBarTimeMode::Hidden {
                None
            } else if engine.run_state == TimerRunState::Idle {
                Some(WorkDayCalendar::format_mmss(engine.settings.duration_seconds(engine.current_phase)))
            } else {
                Some(engine.formatted_remaining_time())
            };
            let key = format!(
                "flat_{:?}_{:?}_{:?}_{:?}_{}_{:?}_{:?}_{}_{:?}_{}_{}_{:?}_{}_{:?}",
                engine.settings.floating_pill_style,
                day_snap.as_ref().map(|s| s.remaining_percentage_int()),
                engine.settings.day_countdown_menu_bar_format,
                engine.settings.day_countdown_menu_bar_color,
                (engine.settings.day_countdown_custom_hue * 50.0) as i32,
                right_sample,
                engine.settings.pomo_menu_bar_text_color,
                (engine.settings.pomo_menu_bar_custom_hue * 50.0) as i32,
                engine.settings.menu_bar_icon_style,
                engine.settings.break_icon_style as i32,
                engine.settings.colored_menu_bar_icon,
                engine.current_phase,
                is_dark,
                active_accent.to_color32().to_array(),
            );
            if state.preview_key != key || state.preview_tex.is_none() {
                let pm = artwork::render_composite_pill_bar(
                    2.0,
                    engine.settings.floating_pill_style,
                    day_snap.as_ref(),
                    engine.settings.day_countdown_menu_bar_format,
                    engine.settings.day_energy_palette,
                    engine.settings.day_countdown_menu_bar_color,
                    engine.settings.day_countdown_custom_hue,
                    right_sample.as_deref(),
                    engine.settings.pomo_menu_bar_text_color,
                    engine.settings.pomo_menu_bar_custom_hue,
                    engine.settings.menu_bar_icon_style,
                    engine.settings.break_icon_style,
                    0.45,
                    0.45,
                    engine.current_phase,
                    TimerRunState::Running,
                    active_accent,
                    engine.settings.colored_menu_bar_icon,
                    is_dark,
                );
                state.preview_tex = Some(ui.ctx().load_texture(
                    "settings_flat_preview_v5",
                    artwork::pixmap_to_egui_color_image(&pm),
                    TextureOptions::LINEAR,
                ));
                state.preview_key = key;
            }
            egui::Frame::NONE
                .fill(recessed_well_bg(is_dark))
                .stroke(Stroke::new(1.0_f32, hairline(is_dark)))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if let Some(ref tex) = state.preview_tex {
                            let sz = tex.size_vec2() * 0.5;
                            ui.image((tex.id(), sz));
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if fluent_button(ui, "重置位置", is_dark, true, 11.5).clicked() {
                                engine.settings.floating_pill_x = None;
                                engine.settings.floating_pill_y = None;
                            }
                        });
                    });
                });
        }
    });

    ui.add_space(9.0);

    flat_card(ui, is_dark, egui::Margin::symmetric(15, 11), |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("图标样式").font(font_regular(12.0)).color(text_primary(is_dark)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let opts = [
                    (MenuBarIconStyle::Tomato, "极简番茄"),
                    (MenuBarIconStyle::Pie, "实心扇形"),
                    (MenuBarIconStyle::Ring, "进度圆环"),
                ];
                fluent_segmented(ui, &opts, &mut engine.settings.menu_bar_icon_style, active_accent, is_dark, Some(226.0), 28.0, 11.0);
            });
        });

        ui.add_space(7.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("进度方向").font(font_regular(12.0)).color(text_primary(is_dark)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let opts = [
                    (ProgressDirection::FillUp, "正向填充"),
                    (ProgressDirection::CountDown, "倒计递减"),
                ];
                fluent_segmented(ui, &opts, &mut engine.settings.progress_direction, active_accent, is_dark, Some(166.0), 28.0, 11.0);
            });
        });

        ui.add_space(8.0);
        subtle_divider(ui, is_dark);
        ui.add_space(8.0);

        let time_opts: Vec<(MenuBarTimeMode, String)> = MenuBarTimeMode::ALL
            .iter()
            .map(|&m| (m, m.title().to_string()))
            .collect();
        let cur_time_lbl = engine.settings.menu_bar_time_mode.title();
        ui.horizontal(|ui| {
            ui.label(RichText::new("悬浮条倒计时").font(font_regular(12.0)).color(text_primary(is_dark)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                fluent_dropdown(
                    ui,
                    "pomo_time_mode_v4",
                    134.0,
                    &mut engine.settings.menu_bar_time_mode,
                    cur_time_lbl,
                    &time_opts,
                    active_accent,
                    is_dark,
                );
            });
        });

        if engine.settings.menu_bar_time_mode != MenuBarTimeMode::Hidden {
            ui.add_space(7.0);
            draw_hud_text_color_dropdown(
                ui,
                "settings_pomo_hud_col_v4",
                "倒计时文字色",
                &mut engine.settings.pomo_menu_bar_text_color,
                &mut engine.settings.pomo_menu_bar_custom_hue,
                active_accent,
                is_dark,
            );
        }

        ui.add_space(8.0);
        setting_toggle_row(
            ui,
            "托盘与悬浮条彩色图标",
            None,
            &mut engine.settings.colored_menu_bar_icon,
            active_accent,
            is_dark,
        );
    });
}

fn show_durations_section(
    ui: &mut Ui,
    engine: &mut TimerEngine,
    active_accent: crate::models::Rgb,
    is_dark: bool,
) {
    flat_card(ui, is_dark, egui::Margin::symmetric(16, 14), |ui| {
        stepper_row(ui, "专注时长", &mut engine.settings.focus_minutes, 1, 180, 5, "分钟", is_dark);
        ui.add_space(8.0);
        stepper_row(ui, "短休息时长", &mut engine.settings.short_break_minutes, 1, 60, 1, "分钟", is_dark);
        ui.add_space(8.0);
        stepper_row(ui, "长休息时长", &mut engine.settings.long_break_minutes, 1, 90, 5, "分钟", is_dark);
        ui.add_space(8.0);
        stepper_row(ui, "长休息间隔", &mut engine.settings.pomodoros_per_cycle, 2, 10, 1, "轮", is_dark);
        ui.add_space(8.0);
        stepper_row(ui, "每日目标", &mut engine.settings.daily_goal, 1, 24, 1, "个", is_dark);

        if !engine.settings.custom_presets.is_empty() || engine.settings.matching_preset_id().is_none() {
            ui.add_space(10.0);
            subtle_divider(ui, is_dark);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("自定义预设").font(font_regular(12.0)).color(text_secondary(is_dark)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if engine.settings.matching_preset_id().is_none() {
                        let lbl = format!("+ 保存 {}/{}", engine.settings.focus_minutes, engine.settings.short_break_minutes);
                        if fluent_button(ui, &lbl, is_dark, true, 11.0).clicked() {
                            engine.save_current_as_custom_preset(None);
                        }
                    }
                });
            });
            if !engine.settings.custom_presets.is_empty() {
                ui.add_space(6.0);
                let mut del_id = None;
                ui.horizontal_wrapped(|ui| {
                    for p in &engine.settings.custom_presets {
                        egui::Frame::NONE
                            .fill(surface_subtle(is_dark))
                            .stroke(Stroke::new(1.0_f32, hairline(is_dark)))
                            .corner_radius(CornerRadius::same(7))
                            .inner_margin(egui::Margin::symmetric(10, 4))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(&p.name).font(font_regular(11.0)));
                                    if ui
                                        .add(egui::Button::new(RichText::new("×").size(11.5)).fill(Color32::TRANSPARENT).stroke(Stroke::NONE))
                                        .clicked()
                                    {
                                        del_id = Some(p.id.clone());
                                    }
                                });
                            });
                    }
                });
                if let Some(id) = del_id {
                    engine.delete_custom_preset(&id);
                }
            }
        }
    });

    ui.add_space(12.0);

    flat_card(ui, is_dark, egui::Margin::symmetric(16, 14), |ui| {
        setting_toggle_row(ui, "专注结束后自动进入休息", None, &mut engine.settings.auto_start_break, active_accent, is_dark);
        ui.add_space(9.0);
        setting_toggle_row(ui, "休息结束后自动开始专注", None, &mut engine.settings.auto_start_next_focus, active_accent, is_dark);
        ui.add_space(9.0);
        setting_toggle_row(ui, "开始专注后自动收起面板", None, &mut engine.settings.auto_hide_panel_on_start, active_accent, is_dark);
    });
}

fn show_system_section(
    ui: &mut Ui,
    engine: &mut TimerEngine,
    state: &mut SettingsTabState,
    active_accent: crate::models::Rgb,
    is_dark: bool,
) {
    flat_card(ui, is_dark, egui::Margin::symmetric(16, 14), |ui| {
        let day_opts: Vec<(i32, String)> = (0..=8)
            .map(|h| {
                let t = if h == 0 { "00:00 (午夜)".to_string() } else { format!("凌晨 {:02}:00", h) };
                (h, t)
            })
            .collect();
        let cur_day_lbl = if engine.settings.work_day_start_hour == 0 {
            "00:00 (午夜)".to_string()
        } else {
            format!("凌晨 {:02}:00", engine.settings.work_day_start_hour)
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new("新的一天开始于").font(font_regular(12.5)).color(text_primary(is_dark)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                fluent_dropdown(
                    ui,
                    "workday_start_hour_v4",
                    144.0,
                    &mut engine.settings.work_day_start_hour,
                    &cur_day_lbl,
                    &day_opts,
                    active_accent,
                    is_dark,
                );
            });
        });

        ui.add_space(10.0);
        let sound_opts: Vec<(AlertSoundOption, String)> = AlertSoundOption::ALL
            .iter()
            .map(|&opt| (opt, opt.title().to_string()))
            .collect();
        let cur_sound_lbl = engine.settings.alert_sound.title();
        ui.horizontal(|ui| {
            ui.label(RichText::new("完成提示音").font(font_regular(12.5)).color(text_primary(is_dark)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let can_play = engine.settings.alert_sound != AlertSoundOption::Mute;
                if fluent_button(ui, "试听", is_dark, can_play, 11.5).clicked() {
                    sound::play_alert_sound(engine.settings.alert_sound);
                }
                fluent_dropdown(
                    ui,
                    "alert_sound_v4",
                    156.0,
                    &mut engine.settings.alert_sound,
                    cur_sound_lbl,
                    &sound_opts,
                    active_accent,
                    is_dark,
                );
            });
        });

        ui.add_space(12.0);
        subtle_divider(ui, is_dark);
        ui.add_space(12.0);

        setting_toggle_row(
            ui,
            "阶段结束发送 Windows 通知",
            Some("在桌面右下角推送系统提示卡片"),
            &mut engine.settings.system_notification_enabled,
            active_accent,
            is_dark,
        );

        ui.add_space(10.0);
        let prev = state.launch_at_login;
        setting_toggle_row(
            ui,
            "开机自动启动",
            Some("登录 Windows 后自动常驻托盘与悬浮条"),
            &mut state.launch_at_login,
            active_accent,
            is_dark,
        );
        if state.launch_at_login != prev {
            match platform::set_launch_at_login(state.launch_at_login) {
                Ok(()) => state.launch_error = None,
                Err(e) => {
                    state.launch_at_login = platform::is_launch_at_login_enabled();
                    state.launch_error = Some(e);
                }
            }
        }
        if let Some(ref err) = state.launch_error {
            ui.add_space(4.0);
            ui.label(RichText::new(err).font(font_regular(10.5)).color(text_secondary(is_dark)));
        }
    });

    ui.add_space(12.0);

    flat_card(ui, is_dark, egui::Margin::symmetric(16, 14), |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new("历史统计数据").font(font_semibold(12.5)).color(text_primary(is_dark)));
                ui.label(
                    RichText::new(format!("当前已保存 {} 条专注记录", engine.records.len()))
                        .font(font_regular(10.5))
                        .color(text_tertiary(is_dark)),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if state.confirming_clear_history {
                    if fluent_button(ui, "取消", is_dark, true, 11.5).clicked() {
                        state.confirming_clear_history = false;
                    }
                    if fluent_button(ui, "确认清空", is_dark, true, 11.5).clicked() {
                        engine.clear_all_history();
                        state.confirming_clear_history = false;
                    }
                } else {
                    let has_rec = !engine.records.is_empty();
                    if fluent_button(ui, "清空记录", is_dark, has_rec, 11.5).clicked() {
                        state.confirming_clear_history = true;
                    }
                }
            });
        });
    });
}

fn stepper_row(
    ui: &mut Ui,
    title: &str,
    value: &mut i32,
    min_v: i32,
    max_v: i32,
    step: i32,
    unit: &str,
    is_dark: bool,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).font(font_regular(12.5)).color(text_primary(is_dark)));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let can_plus = *value < max_v;
            let (pr, presp) = ui.allocate_exact_size(Vec2::splat(27.0), Sense::click());
            ui.painter().rect(
                pr,
                CornerRadius::same(7),
                if can_plus && presp.hovered() { hover_bg(is_dark) } else { surface_subtle(is_dark) },
                Stroke::new(1.0_f32, hairline(is_dark)),
                egui::StrokeKind::Inside,
            );
            draw_icon_plus(
                ui.painter(),
                pr.center(),
                12.5,
                if can_plus { text_primary(is_dark) } else { text_tertiary(is_dark) },
            );
            if can_plus && presp.clicked() {
                *value = if *value == 1 && step > 1 {
                    step.min(max_v)
                } else {
                    (*value + step).min(max_v)
                };
            }

            let (vr, _) = ui.allocate_exact_size(Vec2::new(72.0, 27.0), Sense::hover());
            ui.painter().text(
                vr.center(),
                Align2::CENTER_CENTER,
                format!("{} {}", *value, unit),
                font_semibold(12.5),
                text_primary(is_dark),
            );

            let can_minus = *value > min_v;
            let (mr, mresp) = ui.allocate_exact_size(Vec2::splat(27.0), Sense::click());
            ui.painter().rect(
                mr,
                CornerRadius::same(7),
                if can_minus && mresp.hovered() { hover_bg(is_dark) } else { surface_subtle(is_dark) },
                Stroke::new(1.0_f32, hairline(is_dark)),
                egui::StrokeKind::Inside,
            );
            draw_icon_minus(
                ui.painter(),
                mr.center(),
                12.5,
                if can_minus { text_primary(is_dark) } else { text_tertiary(is_dark) },
            );
            if can_minus && mresp.clicked() {
                *value = (*value - if *value <= step { 1 } else { step }).max(min_v);
            }
        });
    });
}

fn draw_icon_info(painter: &egui::Painter, center: Pos2, stroke_col: Color32, fill_col: Color32) {
    let r = 6.8_f32;
    painter.circle_filled(center, r, fill_col);
    painter.circle_stroke(center, r, Stroke::new(1.3_f32, stroke_col));
    painter.circle_filled(Pos2::new(center.x, center.y - 2.9), 1.05, stroke_col);
    painter.line_segment(
        [Pos2::new(center.x, center.y - 0.6), Pos2::new(center.x, center.y + 3.4)],
        Stroke::new(1.4_f32, stroke_col),
    );
}

fn show_about_section(
    ui: &mut Ui,
    state: &mut SettingsTabState,
    active_accent: crate::models::Rgb,
    is_dark: bool,
) {
    let accent_c32 = active_accent.to_color32();
    let repo_url = "https://github.com/Blinnnnnk/Pomo-Timer";

    if state.about_icon_tex.is_none() {
        let pm = artwork::render_app_icon_pixmap(128);
        state.about_icon_tex = Some(ui.ctx().load_texture(
            "about_app_icon",
            artwork::pixmap_to_egui_color_image(&pm),
            TextureOptions::LINEAR,
        ));
    }

    // 1. Hero Identity Card
    flat_card(ui, is_dark, egui::Margin::symmetric(16, 10), |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let (icon_r, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
            if let Some(ref tex) = state.about_icon_tex {
                ui.painter().image(
                    tex.id(),
                    icon_r,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(
                        RichText::new("Pomo Timer")
                            .font(font_semibold(16.5))
                            .color(text_primary(is_dark)),
                    );
                    let badge_bg = blend_c32(surface_subtle(is_dark), accent_c32, 0.14);
                    let badge_fg = accent_c32;
                    let g = ui.painter().layout_no_wrap("v0.1.0".into(), font_semibold(10.0), badge_fg);
                    let (br, _) = ui.allocate_exact_size(Vec2::new(g.size().x + 12.0, 18.0), Sense::hover());
                    ui.painter().rect(
                        br,
                        CornerRadius::same(9),
                        badge_bg,
                        Stroke::new(1.0_f32, blend_c32(hairline(is_dark), accent_c32, 0.28)),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().text(br.center(), Align2::CENTER_CENTER, "v0.1.0", font_semibold(10.0), badge_fg);
                });
                ui.label(
                    RichText::new("简洁优雅的 Windows 桌面番茄时钟与工作日倒计时")
                        .font(font_regular(11.0))
                        .color(text_secondary(is_dark)),
                );
            });
        });
    });

    ui.add_space(8.0);

    // 2. Concise 2×2 Feature & Usage Guide Card
    flat_card(ui, is_dark, egui::Margin::symmetric(16, 10), |ui| {
        ui.label(
            RichText::new("使用指南")
                .font(font_semibold(12.0))
                .color(text_primary(is_dark)),
        );
        ui.add_space(7.0);

        let guides = [
            ("专注与休息", "设定专注与短/长休息节奏，通过圆环与今日番茄追踪进度。"),
            ("工作日倒计时", "自定义上下班时间，直观查看当日剩余时间与百分比。"),
            ("数据与统计", "自动记录每次专注，按日 / 周 / 月查看趋势并导出 CSV。"),
            ("悬浮条与托盘", "悬浮条可自由拖动；左键开合面板，右键菜单快速操作。"),
        ];

        let gap = 8.0_f32;
        let cell_h = 54.0_f32;
        let cell_w = ((ui.available_width() - gap) * 0.5).floor();
        for row_idx in 0..2 {
            if row_idx > 0 {
                ui.add_space(gap);
            }
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for col_idx in 0..2 {
                    let (title, desc) = guides[row_idx * 2 + col_idx];
                    ui.allocate_ui_with_layout(
                        Vec2::new(cell_w, cell_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            let (bg_r, _) = ui.allocate_exact_size(Vec2::new(cell_w, cell_h), Sense::hover());
                            ui.painter().rect(
                                bg_r,
                                CornerRadius::same(8),
                                surface_subtle(is_dark),
                                Stroke::new(1.0_f32, hairline(is_dark)),
                                egui::StrokeKind::Inside,
                            );
                            let dot_p = Pos2::new(bg_r.left() + 13.0, bg_r.top() + 15.0);
                            ui.painter().circle_filled(dot_p, 2.4, accent_c32);
                            ui.painter().text(
                                Pos2::new(bg_r.left() + 21.0, bg_r.top() + 15.0),
                                Align2::LEFT_CENTER,
                                title,
                                font_semibold(11.2),
                                text_primary(is_dark),
                            );
                            let desc_galley = ui.painter().layout(
                                desc.into(),
                                font_regular(10.0),
                                text_secondary(is_dark),
                                cell_w - 20.0,
                            );
                            ui.painter().galley(
                                Pos2::new(bg_r.left() + 10.0, bg_r.top() + 25.0),
                                desc_galley,
                                text_secondary(is_dark),
                            );
                        },
                    );
                }
            });
        }
    });

    ui.add_space(8.0);

    // 3. Creator & Open Source Card
    flat_card(ui, is_dark, egui::Margin::symmetric(16, 9), |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("创作者").font(font_regular(11.5)).color(text_secondary(is_dark)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new("Blinnnnnk").font(font_semibold(11.5)).color(text_primary(is_dark)));
            });
        });

        ui.add_space(5.0);
        subtle_divider(ui, is_dark);
        ui.add_space(5.0);

        ui.horizontal(|ui| {
            ui.label(RichText::new("开源仓库").font(font_regular(11.5)).color(text_secondary(is_dark)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let link_resp = ui.add(
                    egui::Label::new(
                        RichText::new("github.com/Blinnnnnk/Pomo-Timer")
                            .font(font_regular(11.2))
                            .color(accent_c32),
                    )
                    .sense(Sense::click()),
                );
                if link_resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if link_resp.clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(repo_url));
                }
            });
        });

        ui.add_space(5.0);
        subtle_divider(ui, is_dark);
        ui.add_space(5.0);

        ui.horizontal(|ui| {
            ui.label(RichText::new("技术栈 · 协议").font(font_regular(11.5)).color(text_secondary(is_dark)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new("Rust / egui / tiny-skia · MIT License")
                        .font(font_regular(10.8))
                        .color(text_tertiary(is_dark)),
                );
            });
        });
    });
}
