use std::time::{Duration as StdDuration, Instant};

use chrono::{DateTime, Duration, Local};
use uuid::Uuid;

use crate::models::{
    AppSettings, DurationPreset, PomodoroRecord, Rgb, SessionOutcome, TimerPhase, TimerRunState,
    WorkDayCalendar,
};
use crate::sound;
use crate::storage::StorageManager;

pub struct TimerEngine {
    pub settings: AppSettings,
    pub records: Vec<PomodoroRecord>,
    pub current_phase: TimerPhase,
    pub run_state: TimerRunState,
    pub remaining_seconds: i64,
    pub phase_total_seconds: i64,
    pub cycle_completed_count: i32,

    pub last_completed_focus_record_id: Option<Uuid>,
    pub can_extend_recent_focus_until: Option<DateTime<Local>>,
    pub pending_next_phase: Option<TimerPhase>,

    pub display_dirty: bool,
    pub auto_hide_at: Option<Instant>,

    storage: StorageManager,
    phase_started_at: Option<DateTime<Local>>,
    phase_end_at: Option<DateTime<Local>>,
    extending_record_id: Option<Uuid>,
    last_saved_settings: AppSettings,
}

impl TimerEngine {
    pub fn new() -> Self {
        let storage = StorageManager::new();
        let settings = storage.load_settings();
        let records = storage.load_history();
        let initial_duration = settings.duration_seconds(TimerPhase::Focus);

        let today_completed = Self::today_focus_records(&records, settings.work_day_start_hour, Local::now())
            .iter()
            .filter(|r| r.outcome == SessionOutcome::Completed)
            .count() as i32;
        let cycle_len = settings.pomodoros_per_cycle.max(1);
        let last_saved_settings = settings.clone();

        Self {
            settings,
            records,
            current_phase: TimerPhase::Focus,
            run_state: TimerRunState::Idle,
            remaining_seconds: initial_duration,
            phase_total_seconds: initial_duration,
            cycle_completed_count: today_completed % cycle_len,
            last_completed_focus_record_id: None,
            can_extend_recent_focus_until: None,
            pending_next_phase: None,
            display_dirty: true,
            auto_hide_at: None,
            storage,
            phase_started_at: None,
            phase_end_at: None,
            extending_record_id: None,
            last_saved_settings,
        }
    }

    /// Call whenever UI or settings fields may have changed.
    pub fn flush_settings_if_changed(&mut self) {
        if self.settings != self.last_saved_settings {
            let old = self.last_saved_settings.clone();
            self.last_saved_settings = self.settings.clone();
            self.storage.save_settings(&self.settings);

            if self.run_state == TimerRunState::Idle {
                let new_dur = self.settings.duration_seconds(self.current_phase);
                if self.phase_total_seconds != new_dur || self.remaining_seconds != new_dur {
                    self.phase_total_seconds = new_dur;
                    self.remaining_seconds = new_dur;
                }
            }
            if old.pomodoros_per_cycle != self.settings.pomodoros_per_cycle {
                let len = self.settings.pomodoros_per_cycle.max(1);
                self.cycle_completed_count %= len;
            }
            self.display_dirty = true;
        }
    }

    /// Call on every UI tick (~4-10 Hz) to sync countdown strictly against wall-clock time (drift-free + sleep/wake safe).
    pub fn tick(&mut self) {
        self.flush_settings_if_changed();
        if self.run_state != TimerRunState::Running {
            return;
        }
        let Some(end_at) = self.phase_end_at else {
            return;
        };
        let diff_ms = (end_at - Local::now()).num_milliseconds();
        let seconds_left = (diff_ms as f64 / 1000.0).ceil() as i64;
        if seconds_left <= 0 {
            self.remaining_seconds = 0;
            self.handle_phase_completed();
        } else if seconds_left != self.remaining_seconds {
            self.remaining_seconds = seconds_left;
            self.display_dirty = true;
        }
    }

    pub fn take_auto_hide_due(&mut self) -> bool {
        if let Some(deadline) = self.auto_hide_at {
            if Instant::now() >= deadline {
                self.auto_hide_at = None;
                return self.run_state == TimerRunState::Running;
            }
        }
        false
    }

    pub fn cancel_auto_hide(&mut self) {
        self.auto_hide_at = None;
    }

    // MARK: - Computed Properties

    pub fn elapsed_seconds(&self) -> i64 {
        (self.phase_total_seconds - self.remaining_seconds).max(0)
    }

    pub fn completion_fraction(&self) -> f64 {
        if self.phase_total_seconds <= 0 {
            return 0.0;
        }
        if self.run_state == TimerRunState::AwaitingNext {
            return 1.0;
        }
        ((self.phase_total_seconds - self.remaining_seconds) as f64 / self.phase_total_seconds as f64)
            .clamp(0.0, 1.0)
    }

    pub fn visual_progress(&self) -> f64 {
        match self.settings.progress_direction {
            crate::models::ProgressDirection::FillUp => self.completion_fraction(),
            crate::models::ProgressDirection::CountDown => (1.0 - self.completion_fraction()).clamp(0.0, 1.0),
        }
    }

    pub fn formatted_remaining_time(&self) -> String {
        WorkDayCalendar::format_mmss(self.remaining_seconds)
    }

    pub fn estimated_finish_time_string(&self) -> Option<String> {
        if self.run_state != TimerRunState::Running {
            return None;
        }
        self.phase_end_at.map(|d| d.format("%H:%M").to_string())
    }

    pub fn can_rollback_break_to_extend_focus(&self) -> bool {
        if !self.current_phase.is_break() {
            return false;
        }
        let (Some(until), Some(id)) = (self.can_extend_recent_focus_until, self.last_completed_focus_record_id) else {
            return false;
        };
        Local::now() < until && self.records.iter().any(|r| r.id == id)
    }

    pub fn today_records(&self) -> Vec<PomodoroRecord> {
        Self::today_focus_records(&self.records, self.settings.work_day_start_hour, Local::now())
    }

    pub fn today_completed_count(&self) -> usize {
        self.today_records()
            .iter()
            .filter(|r| r.outcome == SessionOutcome::Completed)
            .count()
    }

    #[allow(dead_code)]
    pub fn today_skipped_count(&self) -> usize {
        self.today_records()
            .iter()
            .filter(|r| r.outcome == SessionOutcome::Skipped)
            .count()
    }

    pub fn today_focus_minutes(&self) -> i64 {
        let total_sec: i64 = self
            .today_records()
            .iter()
            .filter(|r| r.outcome == SessionOutcome::Completed)
            .map(|r| r.duration_seconds)
            .sum();
        (total_sec as f64 / 60.0).round() as i64
    }

    pub fn active_theme_rgb(&self) -> Rgb {
        self.settings.active_rgb(self.current_phase)
    }

    pub fn today_focus_records(all: &[PomodoroRecord], start_hour: i32, now: DateTime<Local>) -> Vec<PomodoroRecord> {
        all.iter()
            .filter(|r| {
                r.phase == TimerPhase::Focus
                    && WorkDayCalendar::is_same_work_day(r.started_at, now, start_hour)
            })
            .cloned()
            .collect()
    }

    // MARK: - Core Controls

    pub fn toggle_start_pause(&mut self, triggered_from_panel: bool) {
        match self.run_state {
            TimerRunState::Idle | TimerRunState::Paused => self.start_or_resume(triggered_from_panel),
            TimerRunState::Running => self.pause(),
            TimerRunState::AwaitingNext => self.proceed_to_next_phase(true),
        }
    }

    pub fn start_or_resume(&mut self, triggered_from_panel: bool) {
        self.cancel_auto_hide();

        if self.run_state == TimerRunState::AwaitingNext {
            self.proceed_to_next_phase(true);
            return;
        }

        if self.run_state == TimerRunState::Idle {
            self.phase_started_at = Some(Local::now());
            if self.remaining_seconds <= 0 {
                let dur = self.settings.duration_seconds(self.current_phase);
                self.phase_total_seconds = dur;
                self.remaining_seconds = dur;
            }
        }

        if !self.current_phase.is_break() {
            self.can_extend_recent_focus_until = None;
        }

        self.phase_end_at = Some(Local::now() + Duration::seconds(self.remaining_seconds));
        self.run_state = TimerRunState::Running;
        self.display_dirty = true;

        if triggered_from_panel
            && self.current_phase == TimerPhase::Focus
            && self.settings.auto_hide_panel_on_start
        {
            self.auto_hide_at = Some(Instant::now() + StdDuration::from_secs(1));
        }
    }

    pub fn pause(&mut self) {
        self.cancel_auto_hide();
        if self.run_state != TimerRunState::Running {
            return;
        }
        if let Some(end_at) = self.phase_end_at {
            let diff_ms = (end_at - Local::now()).num_milliseconds();
            let left = ((diff_ms as f64) / 1000.0).ceil() as i64;
            self.remaining_seconds = left.max(0);
        }
        self.phase_end_at = None;
        self.run_state = TimerRunState::Paused;
        self.display_dirty = true;
    }

    pub fn reset_current_phase(&mut self) {
        self.cancel_auto_hide();
        self.phase_end_at = None;
        self.phase_started_at = None;
        self.pending_next_phase = None;
        self.extending_record_id = None;
        let dur = self.settings.duration_seconds(self.current_phase);
        self.phase_total_seconds = dur;
        self.remaining_seconds = dur;
        self.run_state = TimerRunState::Idle;
        self.display_dirty = true;
    }

    // MARK: - Pro Controls (+5m, Rollback, Skip, Presets, Cycle Reset)

    pub fn add_five_minutes(&mut self) {
        self.cancel_auto_hide();
        let extra = 5 * 60;

        match self.run_state {
            TimerRunState::Running => {
                self.phase_total_seconds += extra;
                self.remaining_seconds += extra;
                self.phase_end_at = Some(
                    self.phase_end_at
                        .map(|d| d + Duration::seconds(extra))
                        .unwrap_or_else(|| Local::now() + Duration::seconds(self.remaining_seconds)),
                );
                self.display_dirty = true;
            }
            TimerRunState::Paused | TimerRunState::Idle => {
                self.phase_total_seconds += extra;
                self.remaining_seconds += extra;
                self.display_dirty = true;
            }
            TimerRunState::AwaitingNext => {
                if self.current_phase == TimerPhase::Focus {
                    if let Some(last_id) = self.last_completed_focus_record_id {
                        self.extending_record_id = Some(last_id);
                        let len = self.settings.pomodoros_per_cycle.max(1);
                        self.cycle_completed_count = (self.cycle_completed_count - 1 + len) % len;
                    }
                }
                self.pending_next_phase = None;
                self.phase_total_seconds += extra;
                self.remaining_seconds = extra;
                self.phase_end_at = Some(Local::now() + Duration::seconds(extra));
                self.run_state = TimerRunState::Running;
                self.display_dirty = true;
            }
        }
    }

    pub fn rollback_break_and_extend_focus_five_minutes(&mut self) {
        let Some(rec_id) = self.last_completed_focus_record_id else {
            self.add_five_minutes();
            return;
        };
        let Some(prev) = self.records.iter().find(|r| r.id == rec_id).cloned() else {
            self.add_five_minutes();
            return;
        };

        self.cancel_auto_hide();
        self.extending_record_id = Some(rec_id);
        self.can_extend_recent_focus_until = None;
        self.pending_next_phase = None;

        let len = self.settings.pomodoros_per_cycle.max(1);
        self.cycle_completed_count = (self.cycle_completed_count - 1 + len) % len;

        let extra = 5 * 60;
        self.current_phase = TimerPhase::Focus;
        self.phase_started_at = Some(prev.started_at);
        self.phase_total_seconds = prev.duration_seconds + extra;
        self.remaining_seconds = extra;
        self.phase_end_at = Some(Local::now() + Duration::seconds(extra));
        self.run_state = TimerRunState::Running;
        self.display_dirty = true;
    }

    pub fn skip_current_phase(&mut self) {
        self.cancel_auto_hide();
        self.phase_end_at = None;
        self.can_extend_recent_focus_until = None;

        if self.run_state == TimerRunState::AwaitingNext {
            self.proceed_to_next_phase(false);
            return;
        }

        if self.current_phase == TimerPhase::Focus {
            let now = Local::now();
            let elapsed = self.elapsed_seconds();
            let start = self
                .phase_started_at
                .unwrap_or_else(|| now - Duration::seconds(elapsed));

            if let Some(ext_id) = self.extending_record_id {
                if let Some(rec) = self.records.iter_mut().find(|r| r.id == ext_id) {
                    rec.ended_at = now;
                    rec.duration_seconds = rec.duration_seconds.max(elapsed);
                    self.storage.save_history(&self.records);
                    let len = self.settings.pomodoros_per_cycle.max(1);
                    self.cycle_completed_count = (self.cycle_completed_count + 1) % len;
                }
            } else {
                let skipped = PomodoroRecord::new(
                    start,
                    now,
                    elapsed,
                    TimerPhase::Focus,
                    SessionOutcome::Skipped,
                );
                self.records.push(skipped);
                self.storage.save_history(&self.records);
            }
            self.extending_record_id = None;

            let next_break = if self.cycle_completed_count == 0
                && self.today_completed_count() > 0
                && elapsed > 0
            {
                TimerPhase::LongBreak
            } else {
                TimerPhase::ShortBreak
            };
            self.switch_to_phase(next_break, false);
        } else {
            self.extending_record_id = None;
            let auto = self.settings.auto_start_next_focus;
            self.switch_to_phase(TimerPhase::Focus, auto);
        }
    }

    pub fn reset_cycle_counter(&mut self) {
        self.cycle_completed_count = 0;
        self.display_dirty = true;
    }

    pub fn switch_phase_manually(&mut self, target: TimerPhase) {
        self.cancel_auto_hide();
        self.extending_record_id = None;
        self.can_extend_recent_focus_until = None;
        self.pending_next_phase = None;
        self.switch_to_phase(target, false);
    }

    pub fn apply_preset(&mut self, preset: &DurationPreset) {
        self.settings.focus_minutes = preset.focus_minutes;
        self.settings.short_break_minutes = preset.short_break_minutes;
        self.settings.long_break_minutes = preset.long_break_minutes;
        self.flush_settings_if_changed();
        if self.run_state == TimerRunState::Idle {
            let dur = self.settings.duration_seconds(self.current_phase);
            self.phase_total_seconds = dur;
            self.remaining_seconds = dur;
            self.display_dirty = true;
        }
    }

    pub fn save_current_as_custom_preset(&mut self, name: Option<&str>) {
        if self.settings.matching_preset_id().is_some() {
            return;
        }
        let label = name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| {
                format!(
                    "{} / {}",
                    self.settings.focus_minutes, self.settings.short_break_minutes
                )
            });
        self.settings.custom_presets.push(DurationPreset {
            id: Uuid::new_v4().to_string(),
            name: label,
            focus_minutes: self.settings.focus_minutes,
            short_break_minutes: self.settings.short_break_minutes,
            long_break_minutes: self.settings.long_break_minutes,
            is_built_in: false,
        });
        self.flush_settings_if_changed();
    }

    pub fn delete_custom_preset(&mut self, id: &str) {
        self.settings
            .custom_presets
            .retain(|p| !(p.id == id && !p.is_built_in));
        self.flush_settings_if_changed();
    }

    pub fn delete_record(&mut self, id: Uuid) {
        self.records.retain(|r| r.id != id);
        self.storage.save_history(&self.records);
        self.display_dirty = true;
    }

    pub fn clear_all_history(&mut self) {
        self.records.clear();
        self.cycle_completed_count = 0;
        self.last_completed_focus_record_id = None;
        self.can_extend_recent_focus_until = None;
        self.storage.save_history(&self.records);
        self.display_dirty = true;
    }

    pub fn proceed_to_next_phase(&mut self, auto_start: bool) {
        let next = self
            .pending_next_phase
            .unwrap_or_else(|| self.compute_next_phase(self.current_phase));
        self.pending_next_phase = None;
        self.extending_record_id = None;
        self.switch_to_phase(next, auto_start);
    }

    // MARK: - Internal Phase Lifecycle

    fn switch_to_phase(&mut self, phase: TimerPhase, auto_start: bool) {
        self.current_phase = phase;
        let dur = self.settings.duration_seconds(phase);
        self.phase_total_seconds = dur;
        self.remaining_seconds = dur;
        self.phase_started_at = None;
        self.phase_end_at = None;
        self.run_state = TimerRunState::Idle;

        if auto_start {
            self.start_or_resume(false);
        } else {
            self.display_dirty = true;
        }
    }

    fn compute_next_phase(&self, finished: TimerPhase) -> TimerPhase {
        match finished {
            TimerPhase::Focus => {
                if self.cycle_completed_count == 0 {
                    TimerPhase::LongBreak
                } else {
                    TimerPhase::ShortBreak
                }
            }
            TimerPhase::ShortBreak | TimerPhase::LongBreak => TimerPhase::Focus,
        }
    }

    fn handle_phase_completed(&mut self) {
        self.phase_end_at = None;
        let now = Local::now();
        let finished = self.current_phase;

        if finished == TimerPhase::Focus {
            let total_dur = self.phase_total_seconds.max(1);
            if let Some(ext_id) = self.extending_record_id {
                if let Some(rec) = self.records.iter_mut().find(|r| r.id == ext_id) {
                    rec.ended_at = now;
                    rec.duration_seconds = total_dur;
                    rec.outcome = SessionOutcome::Completed;
                    self.last_completed_focus_record_id = Some(ext_id);
                }
            } else {
                let start = self
                    .phase_started_at
                    .unwrap_or_else(|| now - Duration::seconds(total_dur));
                let rec = PomodoroRecord::new(
                    start,
                    now,
                    total_dur,
                    TimerPhase::Focus,
                    SessionOutcome::Completed,
                );
                self.last_completed_focus_record_id = Some(rec.id);
                self.records.push(rec);
            }
            self.extending_record_id = None;
            self.storage.save_history(&self.records);

            let len = self.settings.pomodoros_per_cycle.max(1);
            self.cycle_completed_count = (self.cycle_completed_count + 1) % len;
        } else {
            let total_dur = self.phase_total_seconds.max(1);
            let start = self
                .phase_started_at
                .unwrap_or_else(|| now - Duration::seconds(total_dur));
            let rec = PomodoroRecord::new(
                start,
                now,
                total_dur,
                finished,
                SessionOutcome::Completed,
            );
            self.records.push(rec);
            self.storage.save_history(&self.records);
        }

        let next_phase = self.compute_next_phase(finished);
        let should_auto = if finished == TimerPhase::Focus {
            self.settings.auto_start_break
        } else {
            self.settings.auto_start_next_focus
        };

        sound::play_alert_sound(self.settings.alert_sound);
        sound::post_phase_completion_notification(
            finished,
            next_phase,
            should_auto,
            self.settings.system_notification_enabled,
        );

        if should_auto {
            if finished == TimerPhase::Focus {
                self.can_extend_recent_focus_until = Some(Local::now() + Duration::seconds(60));
            } else {
                self.can_extend_recent_focus_until = None;
            }
            self.switch_to_phase(next_phase, true);
        } else {
            self.pending_next_phase = Some(next_phase);
            self.run_state = TimerRunState::AwaitingNext;
            self.display_dirty = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn test_work_day_boundary() {
        let late_night = Local.with_ymd_and_hms(2026, 12, 20, 2, 30, 0).unwrap();
        let morning = Local.with_ymd_and_hms(2026, 12, 20, 9, 0, 0).unwrap();
        let prev_evening = Local.with_ymd_and_hms(2026, 12, 19, 22, 15, 0).unwrap();

        assert!(WorkDayCalendar::is_same_work_day(late_night, prev_evening, 4));
        assert!(!WorkDayCalendar::is_same_work_day(late_night, morning, 4));
        assert!(WorkDayCalendar::is_same_work_day(late_night, morning, 0));
    }

    #[test]
    fn test_csv_utf8_bom_and_fields() {
        let prev_evening = Local.with_ymd_and_hms(2026, 12, 19, 22, 15, 0).unwrap();
        let late_night = Local.with_ymd_and_hms(2026, 12, 20, 2, 30, 0).unwrap();
        let recs = vec![
            PomodoroRecord::new(prev_evening, prev_evening + Duration::seconds(1500), 1500, TimerPhase::Focus, SessionOutcome::Completed),
            PomodoroRecord::new(late_night, late_night + Duration::seconds(600), 600, TimerPhase::Focus, SessionOutcome::Skipped),
        ];
        let csv = StorageManager::generate_csv(&recs, 4);
        assert!(csv.starts_with('\u{FEFF}'));
        assert!(csv.contains("2026-12-19") && csv.contains("已完成") && csv.contains("已跳过"));
    }

    #[test]
    fn test_formatting_and_presets() {
        assert_eq!(WorkDayCalendar::format_mmss(1500), "25:00");
        assert_eq!(WorkDayCalendar::format_mmss(3665), "1:01:05");
        assert_eq!(WorkDayCalendar::format_duration_chinese(45), "45 分钟");
        assert_eq!(WorkDayCalendar::format_duration_chinese(125), "2 小时 5 分");

        let mut s = AppSettings::default();
        assert_eq!(s.matching_preset_id().as_deref(), Some("25-5"));
        s.focus_minutes = 50;
        s.short_break_minutes = 10;
        s.long_break_minutes = 20;
        assert_eq!(s.matching_preset_id().as_deref(), Some("50-10"));
        s.focus_minutes = 35;
        assert_eq!(s.matching_preset_id(), None);
    }

    #[test]
    fn test_workday_countdown_snapshot() {
        use crate::models::{DayCountdownMenuBarFormat, WorkdayCountdownSnapshot, WorkdayCountdownStatus};

        let mid = Local.with_ymd_and_hms(2026, 12, 22, 13, 30, 0).unwrap();
        let snap = WorkdayCountdownSnapshot::compute(mid, 9 * 60, 18 * 60);
        assert_eq!(snap.status, WorkdayCountdownStatus::InProgress);
        assert_eq!(snap.remaining_seconds, 4 * 3600 + 30 * 60);
        assert_eq!(snap.remaining_percentage_int(), 50);
        assert_eq!(snap.format_for_menu_bar(DayCountdownMenuBarFormat::HoursMinutes), "4h 30m");
        assert_eq!(snap.format_for_menu_bar(DayCountdownMenuBarFormat::Percentage), "50%");
        assert_eq!(snap.format_for_menu_bar(DayCountdownMenuBarFormat::Both), "4h 30m | 50%");

        let pre = Local.with_ymd_and_hms(2026, 12, 22, 8, 0, 0).unwrap();
        let snap_pre = WorkdayCountdownSnapshot::compute(pre, 9 * 60, 18 * 60);
        assert_eq!(snap_pre.status, WorkdayCountdownStatus::BeforeStart);
        assert_eq!(snap_pre.remaining_percentage_int(), 100);

        let post = Local.with_ymd_and_hms(2026, 12, 22, 19, 0, 0).unwrap();
        let snap_post = WorkdayCountdownSnapshot::compute(post, 9 * 60, 18 * 60);
        assert_eq!(snap_post.status, WorkdayCountdownStatus::Ended);
        assert_eq!(snap_post.remaining_seconds, 0);

        let night = Local.with_ymd_and_hms(2026, 12, 22, 1, 0, 0).unwrap();
        let snap_night = WorkdayCountdownSnapshot::compute(night, 20 * 60, 4 * 60);
        assert_eq!(snap_night.status, WorkdayCountdownStatus::InProgress);
        assert_eq!(snap_night.remaining_seconds, 3 * 3600);
    }

    #[test]
    fn test_timer_engine_lifecycle_and_controls() {
        let storage = StorageManager::new_in_dir(
            std::env::temp_dir().join(format!("pomo_test_{}", Uuid::new_v4())),
        );
        let mut engine = TimerEngine {
            settings: AppSettings::default(),
            records: Vec::new(),
            current_phase: TimerPhase::Focus,
            run_state: TimerRunState::Idle,
            remaining_seconds: 1500,
            phase_total_seconds: 1500,
            cycle_completed_count: 0,
            last_completed_focus_record_id: None,
            can_extend_recent_focus_until: None,
            pending_next_phase: None,
            display_dirty: false,
            auto_hide_at: None,
            storage,
            phase_started_at: None,
            phase_end_at: None,
            extending_record_id: None,
            last_saved_settings: AppSettings::default(),
        };
        // Avoid spawning sound/toast during automated unit tests
        engine.settings.alert_sound = crate::models::AlertSoundOption::Mute;
        engine.settings.system_notification_enabled = false;

        // 1. Start -> Pause -> Resume -> Reset
        engine.toggle_start_pause(false);
        assert_eq!(engine.run_state, TimerRunState::Running);
        assert!(engine.phase_end_at.is_some());
        engine.toggle_start_pause(false);
        assert_eq!(engine.run_state, TimerRunState::Paused);
        engine.toggle_start_pause(false);
        assert_eq!(engine.run_state, TimerRunState::Running);

        // 2. +5 minutes while running
        let before = engine.remaining_seconds;
        engine.add_five_minutes();
        assert_eq!(engine.remaining_seconds, before + 300);
        assert_eq!(engine.phase_total_seconds, 1800);

        // 3. Reset
        engine.reset_current_phase();
        assert_eq!(engine.run_state, TimerRunState::Idle);
        assert_eq!(engine.remaining_seconds, 1500);

        // 4. Skip focus logs a skipped record & switches to short break
        engine.start_or_resume(false);
        engine.skip_current_phase();
        assert_eq!(engine.current_phase, TimerPhase::ShortBreak);
        assert_eq!(engine.today_skipped_count(), 1);
        assert_eq!(engine.today_completed_count(), 0);

        // 5. Skip break returns to focus
        engine.skip_current_phase();
        assert_eq!(engine.current_phase, TimerPhase::Focus);
        assert_eq!(engine.run_state, TimerRunState::Idle);

        // 6. Complete focus -> auto-break -> 60s rollback & +5m merges into SAME record
        engine.settings.auto_start_break = true;
        engine.start_or_resume(false);
        engine.handle_phase_completed();
        assert_eq!(engine.current_phase, TimerPhase::ShortBreak);
        assert_eq!(engine.run_state, TimerRunState::Running);
        assert_eq!(engine.today_completed_count(), 1);
        assert_eq!(engine.cycle_completed_count, 1);
        assert!(engine.can_rollback_break_to_extend_focus());
        let first_id = engine.last_completed_focus_record_id.unwrap();

        engine.rollback_break_and_extend_focus_five_minutes();
        assert_eq!(engine.current_phase, TimerPhase::Focus);
        assert_eq!(engine.run_state, TimerRunState::Running);
        assert_eq!(engine.remaining_seconds, 300);
        assert_eq!(engine.cycle_completed_count, 0);
        engine.handle_phase_completed();
        assert_eq!(engine.today_completed_count(), 1, "merged extended tomato stays 1 record");
        assert_eq!(engine.records.iter().find(|r| r.id == first_id).unwrap().duration_seconds, 1800);

        // 7. Custom preset save/apply/delete
        engine.settings.focus_minutes = 35;
        engine.settings.short_break_minutes = 7;
        engine.save_current_as_custom_preset(Some("深度 35/7"));
        assert_eq!(engine.settings.custom_presets.len(), 1);
        let cid = engine.settings.custom_presets[0].id.clone();
        engine.apply_preset(&DurationPreset::built_in_presets()[0]);
        assert_eq!(engine.settings.focus_minutes, 15);
        engine.delete_custom_preset(&cid);
        assert!(engine.settings.custom_presets.is_empty());

        // 8. Clear history & cycle reset
        engine.reset_cycle_counter();
        assert_eq!(engine.cycle_completed_count, 0);
        engine.clear_all_history();
        assert!(engine.records.is_empty());
    }
}
