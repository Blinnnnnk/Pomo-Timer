use egui::{Align2, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};

use crate::artwork::{editorial_accent, TomatoVisualState};
use crate::models::{ProgressDirection, SessionOutcome, TimerPhase, TimerRunState, WorkDayCalendar};
use crate::timer_engine::TimerEngine;
use crate::ui_theme::{
    blend_c32, draw_icon_reset, draw_icon_skip, flat_card, fluent_button,
    fluent_primary_button, fluent_segmented, font_display, font_regular, font_semibold, hairline,
    hairline_strong, hover_bg, recessed_well_bg, subtle_divider, surface_bg, surface_subtle,
    text_primary, text_secondary, text_tertiary, PanelTab, PrimaryIcon, TextureCache,
};

pub fn show_timer_tab(
    ui: &mut Ui,
    engine: &mut TimerEngine,
    cache: &mut TextureCache,
    selected_tab: &mut PanelTab,
    is_dark: bool,
) {
    let accent = editorial_accent(engine.active_theme_rgb());
    let focus_accent = editorial_accent(engine.settings.theme.focus_rgb(engine.settings.custom_hue));
    let total_w = ui.available_width();
    let total_h = ui.available_height();
    let left_w = 330.0_f32;
    let gap = 20.0_f32;
    let right_w = (total_w - left_w - gap).max(240.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;

        // ============================================================
        // LEFT HERO STAGE: 3D Horology Chronograph Dial + Cycle Dots
        // ============================================================
        ui.allocate_ui_with_layout(
            Vec2::new(left_w, total_h),
            egui::Layout::top_down(egui::Align::Center),
            |ui| {
                ui.add_space(16.0);

                let dial_size = 304.0_f32;
                let ring_progress = if engine.run_state == TimerRunState::Idle {
                    match engine.settings.progress_direction {
                        ProgressDirection::CountDown => 1.0,
                        ProgressDirection::FillUp => 0.0,
                    }
                } else if engine.run_state == TimerRunState::AwaitingNext {
                    engine.visual_progress()
                } else {
                    engine.visual_progress().max(0.012)
                };
                let emblem_state = match engine.run_state {
                    TimerRunState::Idle | TimerRunState::AwaitingNext => TomatoVisualState::Completed,
                    TimerRunState::Running | TimerRunState::Paused => {
                        TomatoVisualState::InProgress(engine.completion_fraction().max(0.08))
                    }
                };

                let (dial_rect, _) = ui.allocate_exact_size(Vec2::splat(dial_size), Sense::hover());
                let ring_tex = cache.dial_ring(
                    ui.ctx(),
                    (dial_size * 2.0) as u32,
                    ring_progress,
                    accent,
                    16.0, // crisp 8px logical modern flat ring
                    is_dark,
                );
                ui.painter().image(
                    ring_tex.id(),
                    dial_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );

                // Sculpted Tomato / Break Mark poised inside concave satin watch face
                let icon_rect = Rect::from_center_size(
                    dial_rect.center() - Vec2::new(0.0, 56.0),
                    Vec2::new(48.0, 48.0),
                );
                let icon_id = if engine.current_phase.is_break() {
                    cache
                        .break_icon(
                            ui.ctx(),
                            96,
                            96,
                            engine.settings.break_icon_style,
                            emblem_state,
                            accent,
                            is_dark,
                        )
                        .id()
                } else {
                    cache
                        .tomato(ui.ctx(), 96, 96, emblem_state, accent, is_dark)
                        .id()
                };
                ui.painter().image(
                    icon_id,
                    icon_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );

                // Architectural Semilight Display Tabular Numerals
                ui.painter().text(
                    dial_rect.center() + Vec2::new(0.0, 6.0),
                    Align2::CENTER_CENTER,
                    engine.formatted_remaining_time(),
                    font_display(54.0),
                    text_primary(is_dark),
                );

                // Whisper-subtle horology divider line inside dial
                let div_y = dial_rect.center().y + 39.0;
                ui.painter().line_segment(
                    [Pos2::new(dial_rect.center().x - 18.0, div_y), Pos2::new(dial_rect.center().x + 18.0, div_y)],
                    Stroke::new(1.0_f32, hairline(is_dark)),
                );

                // Refined status caption
                let status_text = match engine.run_state {
                    TimerRunState::Running => {
                        if let Some(eta) = engine.estimated_finish_time_string() {
                            format!("预计 {} 完成", eta)
                        } else {
                            engine.current_phase.active_title().to_string()
                        }
                    }
                    TimerRunState::Paused => {
                        format!("已暂停 · 已进行 {}", WorkDayCalendar::format_mmss(engine.elapsed_seconds()))
                    }
                    TimerRunState::AwaitingNext => format!("{}已完成", engine.current_phase.title()),
                    TimerRunState::Idle => format!(
                        "{} · {} 分钟",
                        engine.current_phase.title(),
                        engine.phase_total_seconds / 60
                    ),
                };
                ui.painter().text(
                    dial_rect.center() + Vec2::new(0.0, 56.0),
                    Align2::CENTER_CENTER,
                    status_text,
                    font_regular(11.5),
                    text_secondary(is_dark),
                );

                ui.add_space(12.0);

                // Quiet Tactile Cycle Progress Indicator Pill (clickable to reset cycle)
                let cycle_total = engine.settings.pomodoros_per_cycle.max(1) as usize;
                let done_in_cycle = (engine.cycle_completed_count.max(0) as usize).min(cycle_total);
                let step = (done_in_cycle + 1).min(cycle_total);
                let cycle_lbl = format!("第 {}/{} 轮", step, cycle_total);
                let lbl_galley = ui.painter().layout_no_wrap(cycle_lbl.clone(), font_regular(11.0), text_secondary(is_dark));
                let dots_w = cycle_total.min(8) as f32 * 10.0;
                let pill_w = dots_w + 10.0 + lbl_galley.size().x + 22.0;
                let (cr, cresp) = ui.allocate_exact_size(Vec2::new(pill_w, 26.0), Sense::click());
                if cresp.hovered() {
                    ui.painter().rect(
                        cr,
                        CornerRadius::same(13),
                        surface_bg(is_dark),
                        Stroke::new(1.0_f32, hairline(is_dark)),
                        egui::StrokeKind::Inside,
                    );
                }
                let start_dot_x = cr.left() + 13.0;
                for i in 0..cycle_total.min(8) {
                    let dx = start_dot_x + i as f32 * 10.0;
                    let filled = i < done_in_cycle;
                    let current = i == done_in_cycle && engine.current_phase == TimerPhase::Focus;
                    let col = if filled {
                        accent.to_color32()
                    } else if current {
                        blend_c32(recessed_well_bg(is_dark), accent.to_color32(), 0.48)
                    } else {
                        hairline_strong(is_dark)
                    };
                    ui.painter().circle_filled(Pos2::new(dx, cr.center().y), if current { 3.3 } else { 2.7 }, col);
                }
                ui.painter().text(
                    Pos2::new(start_dot_x + dots_w + 6.0, cr.center().y),
                    Align2::LEFT_CENTER,
                    cycle_lbl,
                    font_regular(11.0),
                    if cresp.hovered() { text_primary(is_dark) } else { text_tertiary(is_dark) },
                );
                if cresp.on_hover_text("点击重置长休息循环计数").clicked() {
                    engine.reset_cycle_counter();
                }
            },
        );

        // ============================================================
        // RIGHT INSTRUMENT COLUMN: Phase Switcher | Action Dock | Harvest
        // ============================================================
        ui.allocate_ui_with_layout(
            Vec2::new(right_w, total_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.add_space(6.0);

                // 1. Recessed Fluent Segmented Phase Selector
                let mut phase = engine.current_phase;
                let phase_opts = [
                    (TimerPhase::Focus, "专注"),
                    (TimerPhase::ShortBreak, "短休息"),
                    (TimerPhase::LongBreak, "长休息"),
                ];
                if fluent_segmented(ui, &phase_opts, &mut phase, accent, is_dark, Some(right_w), 36.0, 12.0) {
                    engine.switch_phase_manually(phase);
                }

                // Contextual completion / 60s rollback strip
                if engine.run_state == TimerRunState::AwaitingNext {
                    ui.add_space(10.0);
                    let next_phase = engine
                        .pending_next_phase
                        .unwrap_or(if engine.current_phase == TimerPhase::Focus {
                            TimerPhase::ShortBreak
                        } else {
                            TimerPhase::Focus
                        });
                    flat_card(ui, is_dark, egui::Margin::symmetric(12, 9), |ui| {
                        ui.horizontal(|ui| {
                            let msg = if engine.current_phase == TimerPhase::Focus {
                                "本轮专注已完成"
                            } else {
                                "休息已结束"
                            };
                            ui.label(RichText::new(msg).font(font_semibold(12.0)).color(text_primary(is_dark)));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if fluent_button(ui, &format!("进入{}", next_phase.title()), is_dark, true, 11.0).clicked() {
                                    engine.proceed_to_next_phase(true);
                                }
                            });
                        });
                    });
                } else if engine.can_rollback_break_to_extend_focus() {
                    ui.add_space(10.0);
                    flat_card(ui, is_dark, egui::Margin::symmetric(12, 9), |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("刚结束专注").font(font_regular(11.5)).color(text_secondary(is_dark)));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if fluent_button(ui, "+5m 延续心流", is_dark, true, 11.0).clicked() {
                                    engine.rollback_break_and_extend_focus_five_minutes();
                                }
                            });
                        });
                    });
                }

                ui.add_space(14.0);

                // 2. Hero Tactile Action Cluster
                let cta_label = match engine.run_state {
                    TimerRunState::Idle => format!("开始{}", engine.current_phase.title()),
                    TimerRunState::Running => "暂停计时".to_string(),
                    TimerRunState::Paused => "继续计时".to_string(),
                    TimerRunState::AwaitingNext => {
                        let next = engine.pending_next_phase.unwrap_or(TimerPhase::ShortBreak);
                        format!("开始{}", next.title())
                    }
                };
                let is_running = engine.run_state == TimerRunState::Running;
                if fluent_primary_button(
                    ui,
                    right_w,
                    46.0,
                    &cta_label,
                    if is_running { PrimaryIcon::Pause } else { PrimaryIcon::Play },
                    !is_running,
                    accent,
                    is_dark,
                )
                .clicked()
                {
                    engine.toggle_start_pause(true);
                }

                ui.add_space(10.0);

                // 3-Column Equal Tactile Utility Dock: [↺ 重置] | [+5 分钟] | [⏭ 跳过]
                let util_gap = 8.0_f32;
                let util_w = (right_w - util_gap * 2.0) / 3.0;
                let util_h = 35.0_f32;
                let reset_disabled = engine.run_state == TimerRunState::Idle
                    && engine.phase_total_seconds == engine.settings.duration_seconds(engine.current_phase);

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = util_gap;

                    // Reset
                    let (rr, rresp) = ui.allocate_exact_size(
                        Vec2::new(util_w, util_h),
                        if reset_disabled { Sense::hover() } else { Sense::click() },
                    );
                    let rbg = if reset_disabled {
                        surface_subtle(is_dark)
                    } else if rresp.hovered() {
                        hover_bg(is_dark)
                    } else {
                        surface_bg(is_dark)
                    };
                    ui.painter().rect(
                        rr,
                        CornerRadius::same(8),
                        rbg,
                        Stroke::new(1.0_f32, if !reset_disabled && rresp.hovered() { hairline_strong(is_dark) } else { hairline(is_dark) }),
                        egui::StrokeKind::Inside,
                    );
                    let rfg = if reset_disabled {
                        text_tertiary(is_dark)
                    } else if rresp.hovered() {
                        text_primary(is_dark)
                    } else {
                        text_secondary(is_dark)
                    };
                    let rg = ui.painter().layout_no_wrap("重置".into(), font_regular(12.0), rfg);
                    let rcw = 13.0 + 5.0 + rg.size().x;
                    let rsx = rr.center().x - rcw * 0.5;
                    draw_icon_reset(ui.painter(), Pos2::new(rsx + 6.5, rr.center().y), 14.0, rfg, blend_c32(rbg, rfg, 0.14));
                    ui.painter().text(Pos2::new(rsx + 18.0, rr.center().y), Align2::LEFT_CENTER, "重置", font_regular(12.0), rfg);
                    if !reset_disabled && rresp.on_hover_text("重置当前阶段").clicked() {
                        engine.reset_current_phase();
                    }

                    // +5 分钟
                    let (p5r, p5resp) = ui.allocate_exact_size(Vec2::new(util_w, util_h), Sense::click());
                    let p5bg = if p5resp.hovered() { hover_bg(is_dark) } else { surface_bg(is_dark) };
                    ui.painter().rect(
                        p5r,
                        CornerRadius::same(8),
                        p5bg,
                        Stroke::new(1.0_f32, if p5resp.hovered() { hairline_strong(is_dark) } else { hairline(is_dark) }),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().text(
                        p5r.center(),
                        Align2::CENTER_CENTER,
                        "+5 分钟",
                        font_regular(12.0),
                        if p5resp.hovered() { text_primary(is_dark) } else { text_secondary(is_dark) },
                    );
                    if p5resp.on_hover_text("延长 5 分钟").clicked() {
                        engine.add_five_minutes();
                    }

                    // Skip
                    let skip_tip = if engine.current_phase == TimerPhase::Focus {
                        "跳过当前番茄"
                    } else {
                        "跳过休息"
                    };
                    let (skr, skresp) = ui.allocate_exact_size(Vec2::new(util_w, util_h), Sense::click());
                    let skbg = if skresp.hovered() { hover_bg(is_dark) } else { surface_bg(is_dark) };
                    ui.painter().rect(
                        skr,
                        CornerRadius::same(8),
                        skbg,
                        Stroke::new(1.0_f32, if skresp.hovered() { hairline_strong(is_dark) } else { hairline(is_dark) }),
                        egui::StrokeKind::Inside,
                    );
                    let skfg = if skresp.hovered() { text_primary(is_dark) } else { text_secondary(is_dark) };
                    let sg = ui.painter().layout_no_wrap("跳过".into(), font_regular(12.0), skfg);
                    let scw = 13.0 + 5.0 + sg.size().x;
                    let ssx = skr.center().x - scw * 0.5;
                    draw_icon_skip(ui.painter(), Pos2::new(ssx + 6.5, skr.center().y), 13.5, skfg, blend_c32(skbg, skfg, 0.20));
                    ui.painter().text(Pos2::new(ssx + 18.0, skr.center().y), Align2::LEFT_CENTER, "跳过", font_regular(12.0), skfg);
                    if skresp.on_hover_text(skip_tip).clicked() {
                        engine.skip_current_phase();
                    }
                });

                ui.add_space(16.0);

                // 3. Today's Harvest Elevated Card (Mini Tomatoes + Quick Presets)
                let today_list = engine.today_records();
                let completed = engine.today_completed_count();
                let goal = engine.settings.daily_goal.max(1) as usize;
                let is_focusing_now = engine.current_phase == TimerPhase::Focus
                    && matches!(engine.run_state, TimerRunState::Running | TimerRunState::Paused);
                let active_offset = if is_focusing_now { 1 } else { 0 };
                let planned_remaining = goal.saturating_sub(completed + active_offset);

                flat_card(ui, is_dark, egui::Margin::symmetric(15, 14), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("今日番茄").font(font_semibold(12.5)).color(text_primary(is_dark)));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{}/{} · {}",
                                    completed,
                                    goal,
                                    WorkDayCalendar::format_duration_chinese(engine.today_focus_minutes())
                                ))
                                .font(font_regular(11.5))
                                .color(text_tertiary(is_dark)),
                            );
                        });
                    });

                    ui.add_space(11.0);

                    // Crisp 2-row tactile miniature tomato grid
                    let mut items: Vec<(TomatoVisualState, String)> = Vec::new();
                    for rec in &today_list {
                        let st_str = rec.started_at.format("%H:%M").to_string();
                        let en_str = rec.ended_at.format("%H:%M").to_string();
                        if rec.outcome == SessionOutcome::Completed {
                            items.push((
                                TomatoVisualState::Completed,
                                format!("已完成 · {}–{} ({} 分钟)", st_str, en_str, rec.rounded_minutes()),
                            ));
                        } else {
                            items.push((
                                TomatoVisualState::Skipped,
                                format!("已跳过 · {} ({} 分钟)", st_str, rec.duration_seconds / 60),
                            ));
                        }
                    }
                    if is_focusing_now {
                        items.push((
                            TomatoVisualState::InProgress(engine.completion_fraction()),
                            format!("进行中 · {}%", (engine.completion_fraction() * 100.0).round() as i32),
                        ));
                    }
                    for i in 0..planned_remaining {
                        items.push((
                            TomatoVisualState::Planned,
                            format!("待完成 #{}", completed + active_offset + i + 1),
                        ));
                    }

                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.5, 6.5);
                        for (st, tip) in items.into_iter().take(16) {
                            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.5), Sense::hover());
                            let tex = cache.tomato(ui.ctx(), 48, 48, st, focus_accent, is_dark);
                            ui.painter().image(
                                tex.id(),
                                rect,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                            resp.on_hover_text(tip);
                        }
                    });

                    ui.add_space(12.0);
                    subtle_divider(ui, is_dark);
                    ui.add_space(10.0);

                    // Sleek Quick Preset Bar
                    let active_preset = engine.settings.matching_preset_id();
                    let presets = engine.settings.all_presets();
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("节奏").font(font_regular(11.5)).color(text_tertiary(is_dark)));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            if active_preset.is_none() {
                                let (sr, sresp) = ui.allocate_exact_size(Vec2::new(46.0, 24.0), Sense::click());
                                if sresp.hovered() {
                                    ui.painter().rect_filled(sr, CornerRadius::same(6), hover_bg(is_dark));
                                }
                                ui.painter().text(sr.center(), Align2::CENTER_CENTER, "+ 保存", font_semibold(10.5), accent.to_color32());
                                if sresp.clicked() {
                                    engine.save_current_as_custom_preset(None);
                                }
                            }
                            for preset in presets.iter().rev().take(3) {
                                let sel = active_preset.as_deref() == Some(preset.id.as_str());
                                let fg = if sel { text_primary(is_dark) } else { text_secondary(is_dark) };
                                let fid = if sel { font_semibold(11.0) } else { font_regular(11.0) };
                                let g = ui.painter().layout_no_wrap(preset.name.clone(), fid.clone(), fg);
                                let (pr, presp) = ui.allocate_exact_size(Vec2::new(g.size().x + 14.0, 24.0), Sense::click());
                                if sel {
                                    ui.painter().rect(
                                        pr,
                                        CornerRadius::same(6),
                                        recessed_well_bg(is_dark),
                                        Stroke::new(1.0_f32, hairline(is_dark)),
                                        egui::StrokeKind::Inside,
                                    );
                                } else if presp.hovered() {
                                    ui.painter().rect_filled(pr, CornerRadius::same(6), hover_bg(is_dark));
                                }
                                ui.painter().text(
                                    pr.center(),
                                    Align2::CENTER_CENTER,
                                    &preset.name,
                                    fid,
                                    if sel || presp.hovered() { text_primary(is_dark) } else { text_secondary(is_dark) },
                                );
                                if presp.clicked() {
                                    engine.apply_preset(preset);
                                }
                            }
                        });
                    });
                });
            },
        );
    });

    let _ = selected_tab;
}
