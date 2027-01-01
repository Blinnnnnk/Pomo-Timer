use std::collections::HashSet;

use chrono::{Datelike, Duration, Local, NaiveDate};
use egui::{Align2, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};

use crate::artwork::editorial_accent;
use crate::models::{PomodoroRecord, SessionOutcome, TimerPhase, WorkDayCalendar};
use crate::storage::StorageManager;
use crate::timer_engine::TimerEngine;
use crate::ui_theme::{
    blend_c32, draw_icon_chevron_left, draw_icon_chevron_right, draw_icon_close, flat_card,
    fluent_button, fluent_segmented, font_regular, font_semibold, hairline, hover_bg,
    subtle_divider, surface_bg, text_primary, text_secondary, text_tertiary,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryScope {
    Week,
    Month,
    Year,
}

pub struct HistoryTabState {
    pub scope: HistoryScope,
    pub period_offset: i32,
    pub hovered_bucket: Option<usize>,
    pub export_feedback: Option<String>,
}

impl Default for HistoryTabState {
    fn default() -> Self {
        Self {
            scope: HistoryScope::Week,
            period_offset: 0,
            hovered_bucket: None,
            export_feedback: None,
        }
    }
}

struct ChartBucket {
    label: String,
    full_title: String,
    completed: usize,
    focus_minutes: i64,
}

pub fn show_history_tab(
    ui: &mut Ui,
    engine: &mut TimerEngine,
    state: &mut HistoryTabState,
    is_dark: bool,
) {
    let accent = editorial_accent(engine.settings.theme.focus_rgb(engine.settings.custom_hue));
    let start_hour = engine.settings.work_day_start_hour;
    let anchor = WorkDayCalendar::logical_day(Local::now(), start_hour);
    let (range_start, range_end_excl) = period_interval(state.scope, state.period_offset, anchor);

    let period_focus: Vec<PomodoroRecord> = engine
        .records
        .iter()
        .filter(|r| {
            if r.phase != TimerPhase::Focus {
                return false;
            }
            let d = WorkDayCalendar::logical_day(r.started_at, start_hour);
            d >= range_start && d < range_end_excl
        })
        .cloned()
        .collect();

    let buckets = build_buckets(state.scope, range_start, range_end_excl, &period_focus, start_hour);

    // 1. Clean Editorial Control Strip
    ui.horizontal(|ui| {
        ui.label(RichText::new("专注统计").font(font_semibold(15.5)).color(text_primary(is_dark)));

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;

            let can_next = state.period_offset < 0;
            let (nr, nresp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
            if can_next && nresp.hovered() {
                ui.painter().rect_filled(nr, CornerRadius::same(7), hover_bg(is_dark));
            }
            draw_icon_chevron_right(
                ui.painter(),
                nr.center(),
                13.0,
                if can_next { text_primary(is_dark) } else { text_tertiary(is_dark) },
            );
            if can_next && nresp.clicked() {
                state.period_offset += 1;
                state.hovered_bucket = None;
            }

            let title = period_title(state.scope, state.period_offset, range_start, range_end_excl);
            let tg = ui.painter().layout_no_wrap(title.clone(), font_semibold(12.0), text_secondary(is_dark));
            let (tr, tresp) = ui.allocate_exact_size(Vec2::new(tg.size().x + 14.0, 28.0), Sense::click());
            if tresp.hovered() {
                ui.painter().rect_filled(tr, CornerRadius::same(7), hover_bg(is_dark));
            }
            ui.painter().text(
                tr.center(),
                Align2::CENTER_CENTER,
                title,
                font_semibold(12.0),
                if tresp.hovered() { text_primary(is_dark) } else { text_secondary(is_dark) },
            );
            if tresp.on_hover_text("回到当前周期").clicked() {
                state.period_offset = 0;
                state.hovered_bucket = None;
            }

            let (pr, presp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
            if presp.hovered() {
                ui.painter().rect_filled(pr, CornerRadius::same(7), hover_bg(is_dark));
            }
            draw_icon_chevron_left(ui.painter(), pr.center(), 13.0, text_primary(is_dark));
            if presp.clicked() {
                state.period_offset -= 1;
                state.hovered_bucket = None;
            }

            ui.add_space(6.0);

            let scope_opts = [
                (HistoryScope::Week, "周"),
                (HistoryScope::Month, "月"),
                (HistoryScope::Year, "年"),
            ];
            if fluent_segmented(ui, &scope_opts, &mut state.scope, accent, is_dark, Some(126.0), 30.0, 11.5) {
                state.period_offset = 0;
                state.hovered_bucket = None;
            }
        });
    });

    ui.add_space(12.0);

    // 2. 4-Column Elevated Fluent KPI Cards
    let completed: Vec<&PomodoroRecord> = period_focus
        .iter()
        .filter(|r| r.outcome == SessionOutcome::Completed)
        .collect();
    let total_secs: i64 = completed.iter().map(|r| r.duration_seconds).sum();
    let total_mins = (total_secs as f64 / 60.0).round() as i64;
    let total_attempts = period_focus.len();
    let rate = if total_attempts > 0 {
        format!("{}%", ((completed.len() as f64 / total_attempts as f64) * 100.0).round() as i32)
    } else {
        "—".to_string()
    };
    let streak = compute_streak_days(&engine.records, start_hour, anchor);
    let dur_short = if total_mins < 60 {
        format!("{}m", total_mins)
    } else {
        format!("{:.1}h", total_mins as f64 / 60.0)
    };

    let kpi_gap = 12.0;
    let kpi_w = (ui.available_width() - kpi_gap * 3.0) / 4.0;
    let metrics = [
        ("完成番茄", format!("{}", completed.len()), true),
        ("专注时长", dur_short, false),
        ("完成率", rate, false),
        ("连续打卡", format!("{} 天", streak), false),
    ];
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = kpi_gap;
        for (lbl, val, highlight) in metrics {
            ui.allocate_ui_with_layout(
                Vec2::new(kpi_w, 68.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    flat_card(ui, is_dark, egui::Margin::symmetric(14, 11), |ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::hover());
                        let mut lx = r.left();
                        if highlight {
                            ui.painter().circle_filled(Pos2::new(lx + 3.5, r.top() + 8.0), 3.0, accent.to_color32());
                            lx += 12.0;
                        }
                        ui.painter().text(
                            Pos2::new(lx, r.top() + 8.0),
                            Align2::LEFT_CENTER,
                            lbl,
                            font_regular(11.0),
                            text_tertiary(is_dark),
                        );
                        ui.painter().text(
                            Pos2::new(r.left(), r.bottom() - 10.0),
                            Align2::LEFT_CENTER,
                            val,
                            font_semibold(21.0),
                            text_primary(is_dark),
                        );
                    });
                },
            );
        }
    });

    ui.add_space(12.0);

    // 3. Bottom Split: Wide Swiss Bar Chart (Left) + Recent Sessions & CSV Export (Right)
    let split_gap = 14.0;
    let chart_w = 368.0_f32;
    let rec_w = (ui.available_width() - chart_w - split_gap).max(210.0);
    let rem_h = ui.available_height();

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = split_gap;

        // Left: Swiss Data Visualization Card
        ui.allocate_ui_with_layout(
            Vec2::new(chart_w, rem_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                flat_card(ui, is_dark, egui::Margin::symmetric(16, 14), |ui| {
                    ui.horizontal(|ui| {
                        if let Some(idx) = state.hovered_bucket {
                            if let Some(b) = buckets.get(idx) {
                                ui.label(
                                    RichText::new(format!(
                                        "{} · {} 个 · {}",
                                        b.full_title,
                                        b.completed,
                                        WorkDayCalendar::format_duration_chinese(b.focus_minutes)
                                    ))
                                    .font(font_semibold(12.0))
                                    .color(text_primary(is_dark)),
                                );
                            }
                        } else {
                            ui.label(
                                RichText::new(if state.scope == HistoryScope::Year {
                                    "月度专注趋势"
                                } else {
                                    "每日完成分布"
                                })
                                .font(font_semibold(12.5))
                                .color(text_primary(is_dark)),
                            );
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if state.scope != HistoryScope::Year {
                                ui.label(
                                    RichText::new(format!("每日目标 {}", engine.settings.daily_goal))
                                        .font(font_regular(11.0))
                                        .color(text_tertiary(is_dark)),
                                );
                            }
                        });
                    });

                    ui.add_space(12.0);

                    let chart_h = (rem_h - 68.0).max(168.0);
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), chart_h), Sense::hover());
                    let plot = Rect::from_min_max(rect.min + Vec2::new(2.0, 8.0), rect.max - Vec2::new(24.0, 24.0));
                    let n = buckets.len().max(1);
                    let max_val = buckets
                        .iter()
                        .map(|b| b.completed as i32)
                        .max()
                        .unwrap_or(0)
                        .max(if state.scope == HistoryScope::Year {
                            10
                        } else {
                            engine.settings.daily_goal
                        })
                        .max(4)
                        + 1;

                    for i in 0..=3 {
                        let frac = i as f32 / 3.0;
                        let y = plot.bottom() - plot.height() * frac;
                        ui.painter().line_segment(
                            [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
                            Stroke::new(0.8_f32, hairline(is_dark)),
                        );
                        let val = (max_val as f32 * frac).round() as i32;
                        ui.painter().text(
                            Pos2::new(plot.right() + 8.0, y),
                            Align2::LEFT_CENTER,
                            val.to_string(),
                            font_regular(10.0),
                            text_tertiary(is_dark),
                        );
                    }

                    // Dashed daily goal reference line
                    if state.scope != HistoryScope::Year && engine.settings.daily_goal > 0 && engine.settings.daily_goal <= max_val {
                        let gy = plot.bottom() - plot.height() * (engine.settings.daily_goal as f32 / max_val as f32);
                        let mut x = plot.left();
                        let dash_col = blend_c32(surface_bg(is_dark), accent.to_color32(), 0.36);
                        while x < plot.right() {
                            let x2 = (x + 5.0).min(plot.right());
                            ui.painter().line_segment([Pos2::new(x, gy), Pos2::new(x2, gy)], Stroke::new(1.0_f32, dash_col));
                            x += 9.0;
                        }
                    }

                    let slot_w = plot.width() / n as f32;
                    let bar_w = (slot_w * 0.44).clamp(4.0, 22.0);
                    let mut new_hover = None;
                    let pointer = resp.hover_pos();

                    for (i, b) in buckets.iter().enumerate() {
                        let cx = plot.left() + slot_w * (i as f32 + 0.5);
                        if let Some(p) = pointer {
                            if p.x >= cx - slot_w * 0.5 && p.x <= cx + slot_w * 0.5 && p.y >= plot.top() && p.y <= plot.bottom() + 20.0 {
                                new_hover = Some(i);
                            }
                        }
                        let bh = (plot.height() * (b.completed as f32 / max_val as f32))
                            .max(if b.completed > 0 { 5.0 } else { 0.0 });
                        if bh > 0.0 {
                            let br = Rect::from_min_max(
                                Pos2::new(cx - bar_w * 0.5, plot.bottom() - bh),
                                Pos2::new(cx + bar_w * 0.5, plot.bottom()),
                            );
                            let dim = state.hovered_bucket.is_some() && state.hovered_bucket != Some(i);
                            let base_c = accent.to_color32();
                            let col = if dim {
                                blend_c32(surface_bg(is_dark), base_c, 0.30)
                            } else {
                                base_c
                            };
                            ui.painter().rect_filled(br, CornerRadius::same(3), col);
                        }

                        let show_tick = match state.scope {
                            HistoryScope::Week => true,
                            HistoryScope::Month => {
                                let d = i + 1;
                                d == 1 || d % 5 == 0
                            }
                            HistoryScope::Year => i % 2 == 0,
                        };
                        if show_tick {
                            ui.painter().text(
                                Pos2::new(cx, plot.bottom() + 14.0),
                                Align2::CENTER_CENTER,
                                &b.label,
                                font_regular(10.5),
                                text_tertiary(is_dark),
                            );
                        }
                    }
                    state.hovered_bucket = new_hover;
                });
            },
        );

        // Right: Recent Sessions & CSV Export Card
        ui.allocate_ui_with_layout(
            Vec2::new(rec_w, rem_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                flat_card(ui, is_dark, egui::Margin::symmetric(14, 14), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("近期记录").font(font_semibold(12.5)).color(text_primary(is_dark)));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let has_data = !engine.records.is_empty();
                            if fluent_button(ui, "导出 CSV", is_dark, has_data, 11.0).clicked() {
                                let (ok, name) = StorageManager::export_csv_interactively(
                                    &engine.records,
                                    engine.settings.work_day_start_hour,
                                );
                                if ok {
                                    if let Some(n) = name {
                                        state.export_feedback = Some(format!("已导出 {}", n));
                                    }
                                } else if let Some(err) = name {
                                    state.export_feedback = Some(format!("导出失败：{}", err));
                                }
                            }
                        });
                    });

                    if let Some(ref fb) = state.export_feedback {
                        ui.add_space(4.0);
                        ui.label(RichText::new(fb).font(font_regular(10.5)).color(text_secondary(is_dark)));
                    }

                    ui.add_space(8.0);
                    subtle_divider(ui, is_dark);
                    ui.add_space(6.0);

                    let mut recent = period_focus.clone();
                    recent.sort_by_key(|r| std::cmp::Reverse(r.started_at));
                    recent.truncate(12);

                    let list_h = (rem_h - 80.0).max(150.0);
                    if recent.is_empty() {
                        let (er, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), list_h), Sense::hover());
                        ui.painter().text(
                            er.center(),
                            Align2::CENTER_CENTER,
                            "当前周期暂无记录",
                            font_regular(12.0),
                            text_tertiary(is_dark),
                        );
                    } else {
                        let mut delete_id = None;
                        egui::ScrollArea::vertical()
                            .id_salt("recent_sessions_scroll")
                            .max_height(list_h)
                            .show(ui, |ui| {
                                for (idx, rec) in recent.iter().enumerate() {
                                    if idx > 0 {
                                        subtle_divider(ui, is_dark);
                                    }
                                    ui.add_space(6.0);
                                    ui.horizontal(|ui| {
                                        let dot_col = if rec.outcome == SessionOutcome::Completed {
                                            accent.to_color32()
                                        } else {
                                            text_tertiary(is_dark)
                                        };
                                        let (dr, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                                        ui.painter().circle_filled(dr.center(), 3.0, dot_col);
                                        ui.label(
                                            RichText::new(rec.started_at.format("%m-%d %H:%M").to_string())
                                                .font(font_regular(11.5))
                                                .color(text_primary(is_dark)),
                                        );
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            let (xr, xresp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                                            if xresp.hovered() {
                                                ui.painter().rect_filled(xr, CornerRadius::same(5), hover_bg(is_dark));
                                            }
                                            draw_icon_close(
                                                ui.painter(),
                                                xr.center(),
                                                10.0,
                                                if xresp.hovered() { text_primary(is_dark) } else { text_tertiary(is_dark) },
                                            );
                                            if xresp.on_hover_text("删除此条记录").clicked() {
                                                delete_id = Some(rec.id);
                                            }
                                            ui.label(
                                                RichText::new(format!("{}m", rec.rounded_minutes()))
                                                    .font(font_semibold(11.5))
                                                    .color(text_secondary(is_dark)),
                                            );
                                        });
                                    });
                                    ui.add_space(6.0);
                                }
                            });
                        if let Some(id) = delete_id {
                            engine.delete_record(id);
                        }
                    }
                });
            },
        );
    });
}

fn period_interval(scope: HistoryScope, offset: i32, anchor: NaiveDate) -> (NaiveDate, NaiveDate) {
    match scope {
        HistoryScope::Week => {
            let days_from_mon = anchor.weekday().num_days_from_monday() as i64;
            let this_mon = anchor - Duration::days(days_from_mon);
            let start = this_mon + Duration::days(offset as i64 * 7);
            (start, start + Duration::days(7))
        }
        HistoryScope::Month => {
            let total_m = anchor.year() * 12 + (anchor.month() as i32 - 1) + offset;
            let y = total_m.div_euclid(12);
            let m = total_m.rem_euclid(12) as u32 + 1;
            let start = NaiveDate::from_ymd_opt(y, m, 1).unwrap_or(anchor);
            let next_m = total_m + 1;
            let ny = next_m.div_euclid(12);
            let nm = next_m.rem_euclid(12) as u32 + 1;
            let end = NaiveDate::from_ymd_opt(ny, nm, 1).unwrap_or(start + Duration::days(30));
            (start, end)
        }
        HistoryScope::Year => {
            let y = anchor.year() + offset;
            let start = NaiveDate::from_ymd_opt(y, 1, 1).unwrap_or(anchor);
            let end = NaiveDate::from_ymd_opt(y + 1, 1, 1).unwrap_or(start + Duration::days(365));
            (start, end)
        }
    }
}

fn period_title(scope: HistoryScope, offset: i32, start: NaiveDate, end_excl: NaiveDate) -> String {
    match scope {
        HistoryScope::Week => {
            if offset == 0 {
                "本周".to_string()
            } else if offset == -1 {
                "上周".to_string()
            } else {
                let end_inc = end_excl - Duration::days(1);
                format!("{}/{}–{}/{}", start.month(), start.day(), end_inc.month(), end_inc.day())
            }
        }
        HistoryScope::Month => format!("{}年{}月", start.year(), start.month()),
        HistoryScope::Year => format!("{}年", start.year()),
    }
}

fn build_buckets(
    scope: HistoryScope,
    start: NaiveDate,
    end_excl: NaiveDate,
    records: &[PomodoroRecord],
    start_hour: i32,
) -> Vec<ChartBucket> {
    match scope {
        HistoryScope::Week => (0..7)
            .map(|i| {
                let day = start + Duration::days(i);
                let wd = WorkDayCalendar::weekday_short_zh(day);
                let day_recs: Vec<&PomodoroRecord> = records
                    .iter()
                    .filter(|r| WorkDayCalendar::logical_day(r.started_at, start_hour) == day)
                    .collect();
                let comp = day_recs.iter().filter(|r| r.outcome == SessionOutcome::Completed).count();
                let mins = (day_recs
                    .iter()
                    .filter(|r| r.outcome == SessionOutcome::Completed)
                    .map(|r| r.duration_seconds)
                    .sum::<i64>() as f64
                    / 60.0)
                    .round() as i64;
                ChartBucket {
                    label: wd.to_string(),
                    full_title: format!("{}月{}日 ({})", day.month(), day.day(), wd),
                    completed: comp,
                    focus_minutes: mins,
                }
            })
            .collect(),
        HistoryScope::Month => {
            let days = (end_excl - start).num_days().max(1);
            (0..days)
                .map(|i| {
                    let day = start + Duration::days(i);
                    let day_recs: Vec<&PomodoroRecord> = records
                        .iter()
                        .filter(|r| WorkDayCalendar::logical_day(r.started_at, start_hour) == day)
                        .collect();
                    let comp = day_recs.iter().filter(|r| r.outcome == SessionOutcome::Completed).count();
                    let mins = (day_recs
                        .iter()
                        .filter(|r| r.outcome == SessionOutcome::Completed)
                        .map(|r| r.duration_seconds)
                        .sum::<i64>() as f64
                        / 60.0)
                        .round() as i64;
                    ChartBucket {
                        label: format!("{}", i + 1),
                        full_title: format!("{}月{}日", day.month(), day.day()),
                        completed: comp,
                        focus_minutes: mins,
                    }
                })
                .collect()
        }
        HistoryScope::Year => {
            let y = start.year();
            (1..=12u32)
                .map(|m| {
                    let recs: Vec<&PomodoroRecord> = records
                        .iter()
                        .filter(|r| {
                            let d = WorkDayCalendar::logical_day(r.started_at, start_hour);
                            d.year() == y && d.month() == m
                        })
                        .collect();
                    let comp = recs.iter().filter(|r| r.outcome == SessionOutcome::Completed).count();
                    let mins = (recs
                        .iter()
                        .filter(|r| r.outcome == SessionOutcome::Completed)
                        .map(|r| r.duration_seconds)
                        .sum::<i64>() as f64
                        / 60.0)
                        .round() as i64;
                    ChartBucket {
                        label: format!("{}月", m),
                        full_title: format!("{}年{}月", y, m),
                        completed: comp,
                        focus_minutes: mins,
                    }
                })
                .collect()
        }
    }
}

fn compute_streak_days(records: &[PomodoroRecord], start_hour: i32, anchor: NaiveDate) -> i32 {
    let completed_days: HashSet<NaiveDate> = records
        .iter()
        .filter(|r| r.phase == TimerPhase::Focus && r.outcome == SessionOutcome::Completed)
        .map(|r| WorkDayCalendar::logical_day(r.started_at, start_hour))
        .collect();
    if completed_days.is_empty() {
        return 0;
    }
    let mut check = anchor;
    if !completed_days.contains(&check) {
        let yesterday = anchor - Duration::days(1);
        if completed_days.contains(&yesterday) {
            check = yesterday;
        } else {
            return 0;
        }
    }
    let mut streak = 0;
    while completed_days.contains(&check) {
        streak += 1;
        check -= Duration::days(1);
    }
    streak
}
