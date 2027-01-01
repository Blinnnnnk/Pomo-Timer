use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::Local;
use egui::{Align2, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2, ViewportCommand};

use crate::artwork::{self, editorial_accent, TomatoVisualState};
use crate::models::{MenuBarTimeMode, TimerPhase, TimerRunState, WorkdayCountdownSnapshot};
use crate::platform::{self, AppCommand, FloatingPillHandle, MenuSnapshot, PillEvent};
use crate::timer_engine::TimerEngine;
use crate::tray::TrayController;
use crate::ui_day_tab::show_day_countdown_tab;
use crate::ui_history_tab::{show_history_tab, HistoryTabState};
use crate::ui_settings_tab::{show_settings_tab, SettingsTabState};
use crate::ui_theme::{
    apply_egui_visuals, blend_c32, canvas_bg, draw_icon_minimize, draw_icon_pin, draw_nav_day,
    draw_nav_settings, draw_nav_stats, draw_nav_timer, font_regular, font_semibold, hairline,
    hover_bg, install_cjk_fonts, recessed_well_bg, surface_bg, text_primary, text_secondary,
    PanelTab, TextureCache,
};
use crate::ui_timer_tab::show_timer_tab;

/// Authoritative Windows 11 Studio Desk Timepiece proportions (Golden Landscape Architecture)
pub const PANEL_WIDTH: f32 = 664.0;
pub const PANEL_HEIGHT: f32 = 484.0;
const TITLEBAR_HEIGHT: f32 = 58.0;

struct SharedFlags {
    main_hwnd: AtomicIsize,
    is_pinned: AtomicBool,
    on_timer_tab: AtomicBool,
    should_quit: AtomicBool,
    pill_reset_pos: AtomicBool,
}

pub struct PomoApp {
    engine: Arc<Mutex<TimerEngine>>,
    flags: Arc<SharedFlags>,
    cmd_tx: mpsc::Sender<AppCommand>,
    floating_pill: Arc<FloatingPillHandle>,
    selected_tab: PanelTab,
    is_pinned: bool,
    cache: TextureCache,
    history_state: HistoryTabState,
    settings_state: SettingsTabState,
    last_dark_check: Instant,
    last_dwm_dark: Option<bool>,
    system_is_dark: bool,
}

impl PomoApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_cjk_fonts(&cc.egui_ctx);

        let engine = Arc::new(Mutex::new(TimerEngine::new()));
        let system_is_dark = platform::is_system_dark_mode();

        let (initial_dark, initial_accent, initial_pill_vis, initial_pill_pos) = {
            let e = engine.lock().unwrap();
            let d = resolve_dark(e.settings.dark_mode_preference, system_is_dark);
            let pos = match (e.settings.floating_pill_x, e.settings.floating_pill_y) {
                (Some(x), Some(y)) => Some((x, y)),
                _ => None,
            };
            (d, e.active_theme_rgb(), e.settings.show_floating_pill, pos)
        };
        apply_egui_visuals(&cc.egui_ctx, initial_dark, initial_accent);

        let flags = Arc::new(SharedFlags {
            main_hwnd: AtomicIsize::new(platform::find_own_main_hwnd("Pomo Timer")),
            is_pinned: AtomicBool::new(false),
            on_timer_tab: AtomicBool::new(true),
            should_quit: AtomicBool::new(false),
            pill_reset_pos: AtomicBool::new(false),
        });

        let (cmd_tx, cmd_rx) = mpsc::channel::<AppCommand>();
        let dispatch_cmd: Arc<dyn Fn(AppCommand) + Send + Sync> = {
            let tx = cmd_tx.clone();
            let flags = flags.clone();
            let ctx = cc.egui_ctx.clone();
            Arc::new(move |cmd: AppCommand| {
                let hwnd = ensure_main_hwnd(&flags);
                match &cmd {
                    AppCommand::TogglePanel => {
                        if hwnd != 0 {
                            if platform::is_window_actually_visible(hwnd) {
                                platform::hide_window(hwnd);
                            } else {
                                platform::show_and_focus_window(hwnd);
                                ctx.request_repaint();
                            }
                            let _ = tx.send(AppCommand::OpenPanel);
                            return;
                        }
                    }
                    AppCommand::OpenPanel => {
                        if hwnd != 0 {
                            platform::show_and_focus_window(hwnd);
                            ctx.request_repaint();
                        }
                    }
                    AppCommand::HidePanel => {
                        if hwnd != 0 {
                            platform::hide_window(hwnd);
                        }
                    }
                    _ => {}
                }
                let _ = tx.send(cmd);
                ctx.request_repaint();
            })
        };

        let (init_rgba, init_tip, init_menu) = {
            let e = engine.lock().unwrap();
            build_tray_artifacts(&e, initial_dark)
        };
        let tray = Arc::new(Mutex::new(TrayController::spawn(
            init_rgba,
            32,
            init_tip,
            init_menu,
            dispatch_cmd.clone(),
        )));

        let floating_pill = Arc::new(FloatingPillHandle::spawn(
            initial_pill_vis,
            initial_pill_pos,
            dispatch_cmd,
        ));

        // 24/7 background coordinator thread (runs even when main window is hidden)
        {
            let engine_bg = engine.clone();
            let flags_bg = flags.clone();
            let tray_bg = tray.clone();
            let pill_bg = floating_pill.clone();
            let ctx_bg = cc.egui_ctx.clone();

            std::thread::Builder::new()
                .name("pomo-engine-loop".into())
                .spawn(move || {
                    let mut last_sync = Instant::now() - Duration::from_secs(10);
                    let mut last_pill_vis = initial_pill_vis;
                    let mut last_dark_check = Instant::now() - Duration::from_secs(10);
                    let mut sys_dark = system_is_dark;
                    let mut last_pill_sig = String::new();
                    let dpi_scale = platform::system_dpi_scale().max(1.2);

                    loop {
                        if flags_bg.should_quit.load(Ordering::Relaxed) {
                            break;
                        }

                        if last_dark_check.elapsed() > Duration::from_secs(3) {
                            sys_dark = platform::is_system_dark_mode();
                            last_dark_check = Instant::now();
                        }

                        let hwnd = ensure_main_hwnd(&flags_bg);
                        let mut force_sync = false;
                        let mut ui_dirty = false;
                        let mut quit_now = false;

                        while let Ok(cmd) = cmd_rx.try_recv() {
                            match cmd {
                                AppCommand::TogglePanel => {
                                    if hwnd != 0 {
                                        if platform::is_window_actually_visible(hwnd) {
                                            platform::hide_window(hwnd);
                                        } else {
                                            platform::show_and_focus_window(hwnd);
                                            engine_bg.lock().unwrap().cancel_auto_hide();
                                            ui_dirty = true;
                                        }
                                    }
                                }
                                AppCommand::OpenPanel => {
                                    engine_bg.lock().unwrap().cancel_auto_hide();
                                    ui_dirty = true;
                                }
                                AppCommand::HidePanel => {
                                    if hwnd != 0 {
                                        platform::hide_window(hwnd);
                                    }
                                }
                                AppCommand::ToggleStartPause => {
                                    engine_bg.lock().unwrap().toggle_start_pause(false);
                                    force_sync = true;
                                    ui_dirty = true;
                                }
                                AppCommand::AddFiveMinutes => {
                                    engine_bg.lock().unwrap().add_five_minutes();
                                    force_sync = true;
                                    ui_dirty = true;
                                }
                                AppCommand::SkipPhase => {
                                    engine_bg.lock().unwrap().skip_current_phase();
                                    force_sync = true;
                                    ui_dirty = true;
                                }
                                AppCommand::ResetPhase => {
                                    engine_bg.lock().unwrap().reset_current_phase();
                                    force_sync = true;
                                    ui_dirty = true;
                                }
                                AppCommand::ResetCycle => {
                                    engine_bg.lock().unwrap().reset_cycle_counter();
                                    force_sync = true;
                                    ui_dirty = true;
                                }
                                AppCommand::ApplyPreset(id) => {
                                    let mut e = engine_bg.lock().unwrap();
                                    if let Some(p) = e.settings.all_presets().into_iter().find(|p| p.id == id) {
                                        e.apply_preset(&p);
                                    }
                                    force_sync = true;
                                    ui_dirty = true;
                                }
                                AppCommand::ToggleFloatingPill => {
                                    let mut e = engine_bg.lock().unwrap();
                                    e.settings.show_floating_pill = !e.settings.show_floating_pill;
                                    e.flush_settings_if_changed();
                                    force_sync = true;
                                    ui_dirty = true;
                                }
                                AppCommand::Quit => {
                                    quit_now = true;
                                    break;
                                }
                            }
                        }

                        if quit_now {
                            flags_bg.should_quit.store(true, Ordering::Relaxed);
                            engine_bg.lock().unwrap().flush_settings_if_changed();
                            tray_bg.lock().unwrap().shutdown();
                            pill_bg.shutdown();
                            if hwnd != 0 {
                                platform::post_close_window(hwnd);
                            }
                            ctx_bg.request_repaint();
                            std::thread::sleep(Duration::from_millis(350));
                            std::process::exit(0);
                        }

                        for ev in pill_bg.drain_events() {
                            if let PillEvent::Moved(x, y) = ev {
                                let mut e = engine_bg.lock().unwrap();
                                e.settings.floating_pill_x = Some(x);
                                e.settings.floating_pill_y = Some(y);
                                e.flush_settings_if_changed();
                            }
                        }

                        if flags_bg.pill_reset_pos.swap(false, Ordering::Relaxed) {
                            pill_bg.set_position(None);
                            force_sync = true;
                        }

                        let (should_auto_hide, display_dirty, pill_vis, pill_payload, tray_payload) = {
                            let mut e = engine_bg.lock().unwrap();
                            let prev_rem = e.remaining_seconds;
                            let prev_state = e.run_state;
                            let prev_phase = e.current_phase;
                            e.tick();
                            if e.remaining_seconds != prev_rem
                                || e.run_state != prev_state
                                || e.current_phase != prev_phase
                            {
                                ui_dirty = true;
                            }

                            let auto_hide = e.take_auto_hide_due()
                                && !flags_bg.is_pinned.load(Ordering::Relaxed)
                                && flags_bg.on_timer_tab.load(Ordering::Relaxed);

                            let dark = resolve_dark(e.settings.dark_mode_preference, sys_dark);
                            let need_sync = force_sync
                                || e.display_dirty
                                || last_sync.elapsed() >= Duration::from_secs(1);

                            if !need_sync {
                                (auto_hide, false, e.settings.show_floating_pill, None, None)
                            } else {
                                e.display_dirty = false;
                                let tray_art = build_tray_artifacts(&e, dark);

                                let day_snap = if e.settings.day_countdown_show_in_menu_bar {
                                    Some(WorkdayCountdownSnapshot::compute(
                                        Local::now(),
                                        e.settings.workday_start_minutes,
                                        e.settings.workday_end_minutes,
                                    ))
                                } else {
                                    None
                                };
                                let show_pomo_time = match e.settings.menu_bar_time_mode {
                                    MenuBarTimeMode::Always => true,
                                    MenuBarTimeMode::ActiveOnly => e.run_state != TimerRunState::Idle,
                                    MenuBarTimeMode::Hidden => false,
                                };
                                let right_text = show_pomo_time.then(|| e.formatted_remaining_time());

                                let pill_sig = format!(
                                    "{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{}|{:?}|{:?}|{}|{:?}|{:?}|{}|{}|{:?}|{:?}|{}|{}",
                                    e.settings.floating_pill_style,
                                    day_snap.as_ref().map(|s| (s.remaining_percentage_int(), s.formatted_compact_hours_minutes())),
                                    e.settings.day_countdown_menu_bar_format,
                                    e.settings.day_energy_palette,
                                    e.settings.day_countdown_menu_bar_color,
                                    e.settings.day_countdown_custom_hue.to_bits(),
                                    right_text.as_deref().unwrap_or(""),
                                    e.settings.pomo_menu_bar_text_color,
                                    e.settings.pomo_menu_bar_custom_hue.to_bits(),
                                    e.settings.menu_bar_icon_style as i32,
                                    e.settings.break_icon_style,
                                    e.run_state,
                                    (e.completion_fraction() * 100.0).round() as i32,
                                    (e.visual_progress() * 100.0).round() as i32,
                                    e.current_phase,
                                    e.active_theme_rgb().to_color32().to_array(),
                                    e.settings.colored_menu_bar_icon,
                                    dark
                                );

                                let pill_art = if e.settings.show_floating_pill && pill_sig != last_pill_sig {
                                    last_pill_sig = pill_sig;
                                    let pm = artwork::render_composite_pill_bar(
                                        dpi_scale,
                                        e.settings.floating_pill_style,
                                        day_snap.as_ref(),
                                        e.settings.day_countdown_menu_bar_format,
                                        e.settings.day_energy_palette,
                                        e.settings.day_countdown_menu_bar_color,
                                        e.settings.day_countdown_custom_hue,
                                        right_text.as_deref(),
                                        e.settings.pomo_menu_bar_text_color,
                                        e.settings.pomo_menu_bar_custom_hue,
                                        e.settings.menu_bar_icon_style,
                                        e.settings.break_icon_style,
                                        e.visual_progress(),
                                        e.completion_fraction(),
                                        e.current_phase,
                                        e.run_state,
                                        e.active_theme_rgb(),
                                        e.settings.colored_menu_bar_icon,
                                        dark,
                                    );
                                    Some((pm.width(), pm.height(), artwork::pixmap_to_premul_bgra(&pm)))
                                } else {
                                    None
                                };

                                (auto_hide, true, e.settings.show_floating_pill, pill_art, Some(tray_art))
                            }
                        };

                        if should_auto_hide && hwnd != 0 {
                            platform::hide_window(hwnd);
                        }

                        if display_dirty {
                            last_sync = Instant::now();
                            if let Some((rgba, tip, menu)) = tray_payload {
                                pill_bg.update_menu_snapshot(menu.clone());
                                tray_bg.lock().unwrap().update(rgba, 32, &tip, menu);
                            }
                            if pill_vis != last_pill_vis {
                                pill_bg.set_visible(pill_vis);
                                last_pill_vis = pill_vis;
                                if pill_vis {
                                    last_pill_sig.clear();
                                }
                            }
                            if let Some((w, h, bgra)) = pill_payload {
                                pill_bg.update_image(w, h, bgra);
                            }
                        }

                        if ui_dirty && hwnd != 0 && platform::is_window_actually_visible(hwnd) {
                            ctx_bg.request_repaint();
                        }

                        std::thread::sleep(Duration::from_millis(100));
                    }
                })
                .ok();
        }

        Self {
            engine,
            flags,
            cmd_tx,
            floating_pill,
            selected_tab: PanelTab::Timer,
            is_pinned: false,
            cache: TextureCache::new(),
            history_state: HistoryTabState::default(),
            settings_state: SettingsTabState::default(),
            last_dark_check: Instant::now(),
            last_dwm_dark: None,
            system_is_dark,
        }
    }

    fn effective_dark(&mut self, pref: i32) -> bool {
        if self.last_dark_check.elapsed() > Duration::from_secs(3) {
            self.system_is_dark = platform::is_system_dark_mode();
            self.last_dark_check = Instant::now();
        }
        resolve_dark(pref, self.system_is_dark)
    }

    fn hide_to_tray(&self) {
        let hwnd = ensure_main_hwnd(&self.flags);
        if hwnd != 0 {
            platform::hide_window(hwnd);
        }
    }

    fn trigger_quit(&self) {
        let _ = self.cmd_tx.send(AppCommand::Quit);
    }

    /// Unified Windows 11 Studio Titlebar: Brand Left | Floating Segmented Nav Center | Caption Controls Right
    fn render_top_chrome(&mut self, ui: &mut egui::Ui, engine: &mut TimerEngine, is_dark: bool) {
        let focus_rgb = editorial_accent(engine.settings.theme.focus_rgb(engine.settings.custom_hue));
        let active_accent = editorial_accent(engine.active_theme_rgb());
        let bar_rect = ui.max_rect();

        // Full background drag handle (behind interactive controls)
        let drag_resp = ui.interact(bar_rect, ui.id().with("win11_titlebar_drag"), Sense::drag());
        if drag_resp.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }

        // 1. Left Brand Signature: Backgroundless Tomato Emblem + Pomo Wordmark + Running Pip
        let left_x = bar_rect.left() + 22.0;
        let cy = bar_rect.center().y;
        let logo_rect = Rect::from_center_size(Pos2::new(left_x + 12.0, cy), Vec2::splat(24.0));
        let logo_tex = self.cache.tomato(ui.ctx(), 48, 48, TomatoVisualState::Completed, focus_rgb, is_dark);
        ui.painter().image(
            logo_tex.id(),
            logo_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        ui.painter().text(
            Pos2::new(left_x + 31.0, cy),
            Align2::LEFT_CENTER,
            "Pomo",
            font_semibold(14.5),
            text_primary(is_dark),
        );
        if engine.run_state == TimerRunState::Running {
            ui.painter().circle_filled(
                Pos2::new(left_x + 78.0, cy),
                3.2,
                active_accent.to_color32(),
            );
        }

        // 2. Center Floating Fluent Segmented Navigation Bar (4 tactile pills: Icon + Label)
        let seg_w = 78.0_f32;
        let pad = 3.0_f32;
        let nav_w = seg_w * 4.0 + pad * 2.0;
        let nav_h = 36.0_f32;
        let nav_rect = Rect::from_center_size(Pos2::new(bar_rect.center().x, cy), Vec2::new(nav_w, nav_h));
        ui.painter().rect_filled(nav_rect, CornerRadius::same(9), recessed_well_bg(is_dark));

        let accent_c32 = active_accent.to_color32();
        for (idx, tab) in PanelTab::ALL.iter().enumerate() {
            let sel = self.selected_tab == *tab;
            let pill_r = Rect::from_min_size(
                Pos2::new(nav_rect.left() + pad + idx as f32 * seg_w, nav_rect.top() + pad),
                Vec2::new(seg_w, nav_h - pad * 2.0),
            );
            let resp = ui.interact(pill_r, ui.id().with(("top_nav_tab", idx)), Sense::click());
            let pill_bg = if sel {
                surface_bg(is_dark)
            } else if resp.hovered() {
                blend_c32(recessed_well_bg(is_dark), surface_bg(is_dark), 0.50)
            } else {
                recessed_well_bg(is_dark)
            };

            if sel {
                ui.painter().rect(
                    pill_r,
                    CornerRadius::same(7),
                    pill_bg,
                    Stroke::new(1.0_f32, hairline(is_dark)),
                    egui::StrokeKind::Inside,
                );
                let ind = Rect::from_center_size(Pos2::new(pill_r.center().x, pill_r.bottom() - 2.0), Vec2::new(16.0, 2.0));
                ui.painter().rect_filled(ind, CornerRadius::same(1), accent_c32);
            } else if resp.hovered() {
                ui.painter().rect_filled(pill_r, CornerRadius::same(7), pill_bg);
            }

            let fg = if sel || resp.hovered() {
                text_primary(is_dark)
            } else {
                text_secondary(is_dark)
            };
            let duotone_fill = if sel {
                blend_c32(pill_bg, accent_c32, 0.22)
            } else {
                blend_c32(pill_bg, fg, 0.14)
            };

            // Mathematically center [13px icon + 6px gap + label] inside each nav pill
            let fid = if sel { font_semibold(12.0) } else { font_regular(12.0) };
            let galley = ui.painter().layout_no_wrap(tab.title().to_string(), fid.clone(), fg);
            let icon_w = 14.0_f32;
            let gap = 6.0_f32;
            let content_w = icon_w + gap + galley.size().x;
            let sx = pill_r.center().x - content_w * 0.5;
            let ic = Pos2::new(sx + icon_w * 0.5, pill_r.center().y - if sel { 0.5 } else { 0.0 });
            match tab {
                PanelTab::Timer => draw_nav_timer(ui.painter(), ic, fg, duotone_fill),
                PanelTab::DayCountdown => draw_nav_day(ui.painter(), ic, fg, duotone_fill),
                PanelTab::History => draw_nav_stats(ui.painter(), ic, fg, duotone_fill),
                PanelTab::Settings => draw_nav_settings(ui.painter(), ic, fg, duotone_fill),
            }
            ui.painter().text(
                Pos2::new(sx + icon_w + gap, pill_r.center().y - if sel { 0.5 } else { 0.0 }),
                Align2::LEFT_CENTER,
                tab.title(),
                fid,
                fg,
            );

            if resp.clicked() {
                engine.cancel_auto_hide();
                self.selected_tab = *tab;
                self.flags
                    .on_timer_tab
                    .store(*tab == PanelTab::Timer, Ordering::Relaxed);
            }
        }

        // 3. Right Native Windows 11 Caption Controls: Pin + Hide to Tray
        let right_edge = bar_rect.right() - 20.0;
        let btn_sz = Vec2::splat(32.0);

        let min_r = Rect::from_center_size(Pos2::new(right_edge - 16.0, cy), btn_sz);
        let min_resp = ui.interact(min_r, ui.id().with("win11_min_btn"), Sense::click());
        let min_bg = if min_resp.hovered() { hover_bg(is_dark) } else { canvas_bg(is_dark) };
        if min_resp.hovered() {
            ui.painter().rect(min_r, CornerRadius::same(8), min_bg, Stroke::new(1.0_f32, hairline(is_dark)), egui::StrokeKind::Inside);
        }
        let min_col = if min_resp.hovered() { text_primary(is_dark) } else { text_secondary(is_dark) };
        draw_icon_minimize(ui.painter(), min_r.center(), 14.5, min_col, blend_c32(min_bg, min_col, 0.20));
        if min_resp.on_hover_text("收起到系统托盘").clicked() {
            self.hide_to_tray();
        }

        let pin_r = Rect::from_center_size(Pos2::new(right_edge - 54.0, cy), btn_sz);
        let pin_resp = ui.interact(pin_r, ui.id().with("win11_pin_btn"), Sense::click());
        let pin_bg = if self.is_pinned {
            surface_bg(is_dark)
        } else if pin_resp.hovered() {
            hover_bg(is_dark)
        } else {
            canvas_bg(is_dark)
        };
        if self.is_pinned || pin_resp.hovered() {
            ui.painter().rect(pin_r, CornerRadius::same(8), pin_bg, Stroke::new(1.0_f32, hairline(is_dark)), egui::StrokeKind::Inside);
        }
        let pin_col = if self.is_pinned {
            accent_c32
        } else if pin_resp.hovered() {
            text_primary(is_dark)
        } else {
            text_secondary(is_dark)
        };
        draw_icon_pin(ui.painter(), pin_r.center(), 14.5, pin_col, blend_c32(pin_bg, pin_col, 0.22), self.is_pinned);
        if pin_resp
            .on_hover_text(if self.is_pinned { "取消窗口置顶" } else { "窗口置顶" })
            .clicked()
        {
            self.is_pinned = !self.is_pinned;
            self.flags.is_pinned.store(self.is_pinned, Ordering::Relaxed);
            let hwnd = ensure_main_hwnd(&self.flags);
            platform::set_window_topmost(hwnd, self.is_pinned);
        }

        // Subtle bottom separator beneath top chrome
        ui.painter().line_segment(
            [Pos2::new(bar_rect.left() + 20.0, bar_rect.bottom()), Pos2::new(bar_rect.right() - 20.0, bar_rect.bottom())],
            Stroke::new(1.0_f32, hairline(is_dark)),
        );
    }
}

impl eframe::App for PomoApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let hwnd = ensure_main_hwnd(&self.flags);

        if self.flags.should_quit.load(Ordering::Relaxed) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }

        if ctx.input(|i| i.viewport().close_requested()) && !self.flags.should_quit.load(Ordering::Relaxed) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.hide_to_tray();
            return;
        }

        let (dark_pref, accent) = {
            let e = self.engine.lock().unwrap();
            (e.settings.dark_mode_preference, e.active_theme_rgb())
        };
        let is_dark = self.effective_dark(dark_pref);
        apply_egui_visuals(ctx, is_dark, accent);

        if hwnd != 0 && self.last_dwm_dark != Some(is_dark) {
            platform::apply_win11_window_style(hwnd, is_dark);
            self.last_dwm_dark = Some(is_dark);
        }

        self.cache.prune_if_large();

        // Pure clean flat window canvas + crisp 1px outer perimeter border
        let screen_rect = ctx.screen_rect();
        ctx.layer_painter(egui::LayerId::background()).rect_filled(
            screen_rect,
            CornerRadius::ZERO,
            canvas_bg(is_dark),
        );
        ctx.layer_painter(egui::LayerId::background()).rect_stroke(
            screen_rect.shrink(0.5),
            CornerRadius::same(8),
            Stroke::new(1.0_f32, hairline(is_dark)),
            egui::StrokeKind::Inside,
        );

        let mut request_quit = false;
        let mut reset_pill_pos = false;

        {
            let engine_arc = self.engine.clone();
            let mut engine = engine_arc.lock().unwrap();
            let prev_pill_pos = (engine.settings.floating_pill_x, engine.settings.floating_pill_y);

            // Unified Windows 11 Top Chrome
            egui::TopBottomPanel::top("win11_top_chrome")
                .exact_height(TITLEBAR_HEIGHT)
                .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT))
                .show(ctx, |ui| {
                    self.render_top_chrome(ui, &mut engine, is_dark);
                });

            // Spacious Landscape Main Stage
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::NONE
                        .fill(Color32::TRANSPARENT)
                        .inner_margin(egui::Margin {
                            left: 22,
                            right: 22,
                            top: 14,
                            bottom: 18,
                        }),
                )
                .show(ctx, |ui| {
                    match self.selected_tab {
                        PanelTab::Timer => {
                            show_timer_tab(
                                ui,
                                &mut engine,
                                &mut self.cache,
                                &mut self.selected_tab,
                                is_dark,
                            );
                            self.flags
                                .on_timer_tab
                                .store(self.selected_tab == PanelTab::Timer, Ordering::Relaxed);
                        }
                        PanelTab::DayCountdown => {
                            show_day_countdown_tab(ui, &mut engine, is_dark);
                        }
                        PanelTab::History => {
                            show_history_tab(ui, &mut engine, &mut self.history_state, is_dark);
                        }
                        PanelTab::Settings => {
                            show_settings_tab(
                                ui,
                                &mut engine,
                                &mut self.settings_state,
                                is_dark,
                                &mut request_quit,
                            );
                        }
                    }
                });

            if prev_pill_pos.0.is_some()
                && prev_pill_pos.1.is_some()
                && engine.settings.floating_pill_x.is_none()
                && engine.settings.floating_pill_y.is_none()
            {
                reset_pill_pos = true;
            }

            engine.flush_settings_if_changed();
        }

        if reset_pill_pos {
            self.flags.pill_reset_pos.store(true, Ordering::Relaxed);
        }

        if request_quit {
            self.trigger_quit();
        }

        ctx.request_repaint_after(Duration::from_millis(250));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.flags.should_quit.store(true, Ordering::Relaxed);
        self.engine.lock().unwrap().flush_settings_if_changed();
        self.floating_pill.shutdown();
    }
}

fn ensure_main_hwnd(flags: &SharedFlags) -> isize {
    let cur = flags.main_hwnd.load(Ordering::Relaxed);
    if cur != 0 {
        return cur;
    }
    let found = platform::find_own_main_hwnd("Pomo Timer");
    if found != 0 {
        flags.main_hwnd.store(found, Ordering::Relaxed);
    }
    found
}

fn build_tray_artifacts(e: &TimerEngine, is_dark: bool) -> (Vec<u8>, String, MenuSnapshot) {
    let s = &e.settings;
    let active_rgb = e.active_theme_rgb();
    let pm = artwork::render_status_icon(
        32,
        s.menu_bar_icon_style,
        s.break_icon_style,
        e.visual_progress(),
        e.completion_fraction(),
        e.current_phase,
        e.run_state,
        active_rgb,
        s.colored_menu_bar_icon,
        is_dark,
    );
    let rgba = artwork::pixmap_to_unpremul_rgba(&pm);

    let day_snap = if s.day_countdown_show_in_menu_bar {
        Some(WorkdayCountdownSnapshot::compute(
            Local::now(),
            s.workday_start_minutes,
            s.workday_end_minutes,
        ))
    } else {
        None
    };

    let tooltip = if let Some(ref snap) = day_snap {
        format!(
            "Pomo Timer · {} {} | 今日 {}/{} | 下班剩 {}",
            e.current_phase.title(),
            e.formatted_remaining_time(),
            e.today_completed_count(),
            s.daily_goal,
            snap.formatted_compact_hours_minutes()
        )
    } else {
        format!(
            "Pomo Timer · {} {} | 今日 {}/{}",
            e.current_phase.title(),
            e.formatted_remaining_time(),
            e.today_completed_count(),
            s.daily_goal
        )
    };

    let toggle_title = match e.run_state {
        TimerRunState::Idle => format!("开始{}", e.current_phase.title()),
        TimerRunState::Running => "暂停计时".to_string(),
        TimerRunState::Paused => format!("继续{}", e.current_phase.title()),
        TimerRunState::AwaitingNext => "开始下一阶段".to_string(),
    };
    let skip_title = if e.current_phase == TimerPhase::Focus {
        "跳过当前番茄".to_string()
    } else {
        "跳过休息".to_string()
    };
    let presets = s
        .all_presets()
        .into_iter()
        .map(|p| (p.id, format!("{}  (长休 {}m)", p.name, p.long_break_minutes)))
        .collect();

    let menu = MenuSnapshot {
        header_text: format!(
            "{} · {}  (今日 {}/{})",
            e.current_phase.title(),
            e.formatted_remaining_time(),
            e.today_completed_count(),
            s.daily_goal
        ),
        toggle_title,
        skip_title,
        cycle_reset_title: format!(
            "重置长休息周期 ({}/{})",
            e.cycle_completed_count,
            s.pomodoros_per_cycle.max(1)
        ),
        floating_visible: s.show_floating_pill,
        active_preset_id: s.matching_preset_id(),
        presets,
    };

    (rgba, tooltip, menu)
}

fn resolve_dark(pref: i32, system_dark: bool) -> bool {
    match pref {
        1 => false,
        2 => true,
        _ => system_dark,
    }
}
