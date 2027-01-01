use chrono::Local;
use egui::{Align2, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};

use crate::artwork::editorial_accent;
use crate::models::{
    DayCountdownMenuBarFormat, WorkDayCalendar, WorkdayCountdownSnapshot, WorkdayCountdownStatus,
    FIXED_WORKDAY_AMBER,
};
use crate::timer_engine::TimerEngine;
use crate::ui_theme::{
    draw_hud_text_color_dropdown, flat_card, fluent_dropdown, fluent_segmented, font_display,
    font_regular, font_semibold, hairline, hover_bg, recessed_well_bg, setting_toggle_row,
    subtle_divider, surface_subtle, text_primary, text_secondary, text_tertiary,
};

struct SchedulePreset {
    label: &'static str,
    start_min: i32,
    end_min: i32,
}

const SCHEDULE_PRESETS: [SchedulePreset; 5] = [
    SchedulePreset { label: "08:30–17:30", start_min: 8 * 60 + 30, end_min: 17 * 60 + 30 },
    SchedulePreset { label: "09:00–18:00", start_min: 9 * 60, end_min: 18 * 60 },
    SchedulePreset { label: "09:30–18:30", start_min: 9 * 60 + 30, end_min: 18 * 60 + 30 },
    SchedulePreset { label: "10:00–19:00", start_min: 10 * 60, end_min: 19 * 60 },
    SchedulePreset { label: "09:00–21:00", start_min: 9 * 60, end_min: 21 * 60 },
];

pub fn show_day_countdown_tab(ui: &mut Ui, engine: &mut TimerEngine, is_dark: bool) {
    let snap = WorkdayCountdownSnapshot::compute(
        Local::now(),
        engine.settings.workday_start_minutes,
        engine.settings.workday_end_minutes,
    );
    let accent = editorial_accent(FIXED_WORKDAY_AMBER);
    let start_label = WorkdayCountdownSnapshot::format_clock_minutes(engine.settings.workday_start_minutes);
    let end_label = WorkdayCountdownSnapshot::format_clock_minutes(engine.settings.workday_end_minutes);

    let total_w = ui.available_width();
    let stage_h = ui.available_height().max(360.0);
    let col_gap = 14.0_f32;
    let row_gap = 14.0_f32;
    let left_w = ((total_w - col_gap) * 0.51).round();
    let right_w = (total_w - left_w - col_gap).max(260.0);

    // Exact shared top & bottom vertical budget so left card & right 2-card stack align pixel-for-pixel!
    let right_top_h = 204.0_f32;
    let right_bot_h = (stage_h - right_top_h - row_gap).max(140.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = col_gap;

        // ============================================================
        // LEFT HERO CARD: Full-Height Aligned Workday Horizon Dashboard
        // ============================================================
        ui.allocate_ui_with_layout(
            Vec2::new(left_w, stage_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                flat_card(ui, is_dark, egui::Margin::symmetric(18, 16), |ui| {
                    let inner_target_h = (stage_h - 32.0).max(280.0);
                    ui.set_min_height(inner_target_h);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let start_y = ui.cursor().top();

                    // Header + Status Badge
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("今日工作倒计时").font(font_semibold(15.0)).color(text_primary(is_dark)));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (status_txt, dot_col) = match snap.status {
                                WorkdayCountdownStatus::InProgress => ("工作中", accent.to_color32()),
                                WorkdayCountdownStatus::BeforeStart => ("未开始", text_tertiary(is_dark)),
                                WorkdayCountdownStatus::Ended => ("已下班", text_tertiary(is_dark)),
                            };
                            let g = ui.painter().layout_no_wrap(status_txt.into(), font_semibold(11.0), text_secondary(is_dark));
                            let (br, _) = ui.allocate_exact_size(Vec2::new(g.size().x + 28.0, 24.0), Sense::hover());
                            ui.painter().rect(
                                br,
                                CornerRadius::same(12),
                                surface_subtle(is_dark),
                                Stroke::new(1.0_f32, hairline(is_dark)),
                                egui::StrokeKind::Inside,
                            );
                            ui.painter().circle_filled(Pos2::new(br.left() + 11.0, br.center().y), 3.2, dot_col);
                            ui.painter().text(
                                Pos2::new(br.left() + 19.0, br.center().y),
                                Align2::LEFT_CENTER,
                                status_txt,
                                font_semibold(11.0),
                                text_secondary(is_dark),
                            );
                        });
                    });

                    ui.add_space(28.0);

                    // Monumental Remaining Ratio
                    ui.label(RichText::new("今日剩余工作比例").font(font_regular(12.0)).color(text_tertiary(is_dark)));
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(snap.remaining_percentage_one_decimal())
                            .font(font_display(54.0))
                            .color(text_primary(is_dark)),
                    );

                    ui.add_space(24.0);

                    // Crisp Flat Linear Progress Bar (fixed warm amber)
                    let bar_w = ui.available_width();
                    let (bar_r, _) = ui.allocate_exact_size(Vec2::new(bar_w, 16.0), Sense::hover());
                    let track_h = 7.0_f32;
                    let track = Rect::from_min_size(
                        Pos2::new(bar_r.left(), bar_r.center().y - track_h * 0.5),
                        Vec2::new(bar_w, track_h),
                    );
                    ui.painter().rect_filled(track, CornerRadius::same(4), recessed_well_bg(is_dark));

                    let rem_w = (bar_w * snap.remaining_fraction() as f32).clamp(0.0, bar_w);
                    if rem_w > 2.0 {
                        let fill = Rect::from_min_size(track.min, Vec2::new(rem_w, track_h));
                        ui.painter().rect_filled(fill, CornerRadius::same(4), accent.to_color32());
                    }

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&start_label).font(font_semibold(11.5)).color(text_secondary(is_dark)));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(&end_label).font(font_semibold(11.5)).color(text_secondary(is_dark)));
                        });
                    });

                    // Flex spacer anchors divider + bottom stat tiles cleanly to exact card bottom!
                    let used_h = ui.cursor().top() - start_y;
                    let footer_block_h = 1.0 + 16.0 + 84.0;
                    let flex = (inner_target_h - used_h - footer_block_h).max(12.0);
                    ui.add_space(flex);

                    subtle_divider(ui, is_dark);
                    ui.add_space(16.0);

                    let sub_left = match snap.status {
                        WorkdayCountdownStatus::InProgress => format!("距下班 {}", snap.formatted_remaining_hours_minutes_chinese()),
                        WorkdayCountdownStatus::BeforeStart => format!("距开始 {}", WorkDayCalendar::format_mmss(snap.seconds_until_start)),
                        WorkdayCountdownStatus::Ended => "今日时段已结束".to_string(),
                    };
                    let tile_gap = 10.0;
                    let tile_w = (ui.available_width() - tile_gap) * 0.5;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = tile_gap;
                        for (title, main_val, sub_val, use_disp) in [
                            ("倒计时", snap.formatted_remaining_hms(), sub_left, true),
                            (
                                "今日已工作",
                                WorkDayCalendar::format_duration_chinese(snap.elapsed_seconds / 60),
                                format!("{} · 共 {}", snap.elapsed_percentage_one_decimal(), WorkDayCalendar::format_duration_chinese(snap.total_seconds / 60)),
                                false,
                            ),
                        ] {
                            let (tr, _) = ui.allocate_exact_size(Vec2::new(tile_w, 84.0), Sense::hover());
                            ui.painter().rect(
                                tr,
                                CornerRadius::same(8),
                                surface_subtle(is_dark),
                                Stroke::new(1.0_f32, hairline(is_dark)),
                                egui::StrokeKind::Inside,
                            );
                            ui.painter().text(
                                Pos2::new(tr.left() + 12.0, tr.top() + 16.0),
                                Align2::LEFT_CENTER,
                                title,
                                font_regular(11.0),
                                text_tertiary(is_dark),
                            );
                            ui.painter().text(
                                Pos2::new(tr.left() + 12.0, tr.top() + 44.0),
                                Align2::LEFT_CENTER,
                                main_val,
                                if use_disp { font_semibold(18.5) } else { font_semibold(16.0) },
                                text_primary(is_dark),
                            );
                            ui.painter().text(
                                Pos2::new(tr.left() + 12.0, tr.bottom() - 14.0),
                                Align2::LEFT_CENTER,
                                sub_val,
                                font_regular(10.5),
                                text_secondary(is_dark),
                            );
                        }
                    });
                });
            },
        );

        // ============================================================
        // RIGHT COLUMN: Aligned 2-Card Stack (Schedule + HUD)
        // ============================================================
        ui.allocate_ui_with_layout(
            Vec2::new(right_w, stage_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;

                // Card 1: Workday Schedule (exact height = right_top_h)
                flat_card(ui, is_dark, egui::Margin::symmetric(16, 14), |ui| {
                    ui.set_min_height((right_top_h - 28.0).max(160.0));
                    ui.spacing_mut().item_spacing.y = 6.0;

                    ui.label(RichText::new("工作时间段").font(font_semibold(13.0)).color(text_primary(is_dark)));
                    ui.add_space(4.0);

                    clock_picker_row(ui, "day_start", "上班时间", &mut engine.settings.workday_start_minutes, accent, is_dark);
                    ui.add_space(2.0);
                    clock_picker_row(ui, "day_end", "下班时间", &mut engine.settings.workday_end_minutes, accent, is_dark);

                    ui.add_space(4.0);
                    subtle_divider(ui, is_dark);
                    ui.add_space(4.0);

                    // Clean 3-column uniform preset grid (Row 1: 3 pills, Row 2: 2 equal-width pills)
                    let p_gap = 6.0_f32;
                    let pill_w = ((ui.available_width() - p_gap * 2.0) / 3.0).floor();
                    for row in SCHEDULE_PRESETS.chunks(3) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = p_gap;
                            for p in row {
                                let matched = engine.settings.workday_start_minutes == p.start_min
                                    && engine.settings.workday_end_minutes == p.end_min;
                                let fid = if matched { font_semibold(10.5) } else { font_regular(10.5) };
                                let fg = if matched { text_primary(is_dark) } else { text_secondary(is_dark) };
                                let (pr, presp) = ui.allocate_exact_size(Vec2::new(pill_w, 25.0), Sense::click());
                                if matched {
                                    ui.painter().rect(
                                        pr,
                                        CornerRadius::same(6),
                                        recessed_well_bg(is_dark),
                                        Stroke::new(1.2_f32, accent.to_color32()),
                                        egui::StrokeKind::Inside,
                                    );
                                } else if presp.hovered() {
                                    ui.painter().rect_filled(pr, CornerRadius::same(6), hover_bg(is_dark));
                                } else {
                                    ui.painter().rect(
                                        pr,
                                        CornerRadius::same(6),
                                        surface_subtle(is_dark),
                                        Stroke::new(1.0_f32, hairline(is_dark)),
                                        egui::StrokeKind::Inside,
                                    );
                                }
                                ui.painter().text(pr.center(), Align2::CENTER_CENTER, p.label, fid, fg);
                                if presp.clicked() {
                                    engine.settings.workday_start_minutes = p.start_min;
                                    engine.settings.workday_end_minutes = p.end_min;
                                }
                            }
                        });
                    }
                });

                ui.add_space(row_gap);

                // Card 2: Desktop Floating HUD Integration (fills exact remaining height -> flush bottom alignment!)
                flat_card(ui, is_dark, egui::Margin::symmetric(16, 14), |ui| {
                    ui.set_min_height((right_bot_h - 28.0).max(110.0));
                    ui.spacing_mut().item_spacing.y = 6.0;

                    setting_toggle_row(
                        ui,
                        "悬浮条显示日倒计时",
                        Some("在桌面悬浮条左侧实时展示下班进度"),
                        &mut engine.settings.day_countdown_show_in_menu_bar,
                        accent,
                        is_dark,
                    );

                    if engine.settings.day_countdown_show_in_menu_bar {
                        ui.add_space(6.0);
                        subtle_divider(ui, is_dark);
                        ui.add_space(6.0);

                        let fmt_opts = [
                            (DayCountdownMenuBarFormat::HoursMinutes, "剩余时长"),
                            (DayCountdownMenuBarFormat::Percentage, "百分比"),
                            (DayCountdownMenuBarFormat::Both, "双显"),
                        ];
                        fluent_segmented(
                            ui,
                            &fmt_opts,
                            &mut engine.settings.day_countdown_menu_bar_format,
                            accent,
                            is_dark,
                            Some(ui.available_width()),
                            30.0,
                            11.5,
                        );

                        ui.add_space(8.0);
                        draw_hud_text_color_dropdown(
                            ui,
                            "day_hud_text_col",
                            "悬浮条文字色",
                            &mut engine.settings.day_countdown_menu_bar_color,
                            &mut engine.settings.day_countdown_custom_hue,
                            accent,
                            is_dark,
                        );
                    }
                });
            },
        );
    });
}

fn clock_picker_row(
    ui: &mut Ui,
    id_salt: &str,
    label: &str,
    total_minutes: &mut i32,
    accent: crate::models::Rgb,
    is_dark: bool,
) {
    let wrapped = total_minutes.rem_euclid(1440);
    let mut hour = wrapped / 60;
    let mut min = (wrapped % 60 / 5) * 5;

    let hour_opts: Vec<(i32, String)> = (0..24).map(|h| (h, format!("{:02} 时", h))).collect();
    let min_opts: Vec<(i32, String)> = (0..=55).step_by(5).map(|m| (m, format!("{:02} 分", m))).collect();

    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), 30.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.label(RichText::new(label).font(font_regular(12.0)).color(text_secondary(is_dark)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let min_lbl = format!("{:02} 分", min);
                if fluent_dropdown(
                    ui,
                    &format!("{}_m", id_salt),
                    74.0,
                    &mut min,
                    &min_lbl,
                    &min_opts,
                    accent,
                    is_dark,
                ) {
                    *total_minutes = hour * 60 + min;
                }
                ui.label(RichText::new(":").font(font_semibold(12.5)).color(text_tertiary(is_dark)));
                let hour_lbl = format!("{:02} 时", hour);
                if fluent_dropdown(
                    ui,
                    &format!("{}_h", id_salt),
                    74.0,
                    &mut hour,
                    &hour_lbl,
                    &hour_opts,
                    accent,
                    is_dark,
                ) {
                    *total_minutes = hour * 60 + min;
                }
            });
        },
    );
}
