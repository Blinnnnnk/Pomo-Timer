use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, TimeZone, Timelike};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Simple sRGB color helper (0.0..=1.0)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgb {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgb {
    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b, a: 1.0 }
    }

    pub fn with_alpha(self, a: f32) -> Self {
        Self { a: a.clamp(0.0, 1.0), ..self }
    }

    pub fn to_color32(self) -> egui::Color32 {
        egui::Color32::from_rgba_unmultiplied(
            (self.r.clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.g.clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.b.clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.a.clamp(0.0, 1.0) * 255.0).round() as u8,
        )
    }

    pub fn to_tiny_skia(self) -> tiny_skia::Color {
        tiny_skia::Color::from_rgba(
            self.r.clamp(0.0, 1.0),
            self.g.clamp(0.0, 1.0),
            self.b.clamp(0.0, 1.0),
            self.a.clamp(0.0, 1.0),
        )
        .unwrap_or(tiny_skia::Color::BLACK)
    }

    pub fn from_hsv(h: f32, s: f32, v: f32, a: f32) -> Self {
        let h = h.rem_euclid(1.0) * 6.0;
        let s = s.clamp(0.0, 1.0);
        let v = v.clamp(0.0, 1.0);
        let i = h.floor() as i32;
        let f = h - h.floor();
        let p = v * (1.0 - s);
        let q = v * (1.0 - s * f);
        let t = v * (1.0 - s * (1.0 - f));
        let (r, g, b) = match i.rem_euclid(6) {
            0 => (v, t, p),
            1 => (q, v, p),
            2 => (p, v, t),
            3 => (p, q, v),
            4 => (t, p, v),
            _ => (v, p, q),
        };
        Self::rgba(r, g, b, a)
    }

    pub fn to_hsv(self) -> (f32, f32, f32) {
        let max = self.r.max(self.g).max(self.b);
        let min = self.r.min(self.g).min(self.b);
        let delta = max - min;
        let h = if delta < 1e-6 {
            0.0
        } else if (max - self.r).abs() < 1e-6 {
            ((self.g - self.b) / delta).rem_euclid(6.0) / 6.0
        } else if (max - self.g).abs() < 1e-6 {
            ((self.b - self.r) / delta + 2.0) / 6.0
        } else {
            ((self.r - self.g) / delta + 4.0) / 6.0
        };
        let s = if max < 1e-6 { 0.0 } else { delta / max };
        (h.rem_euclid(1.0), s.clamp(0.0, 1.0), max.clamp(0.0, 1.0))
    }

    pub fn blend(self, other: Rgb, fraction: f32) -> Self {
        let t = fraction.clamp(0.0, 1.0);
        Self::rgba(
            self.r + (other.r - self.r) * t,
            self.g + (other.g - self.g) * t,
            self.b + (other.b - self.b) * t,
            self.a + (other.a - self.a) * t,
        )
    }
}

// MARK: - Timer Phase & Run State

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TimerPhase {
    Focus,
    ShortBreak,
    LongBreak,
}

#[allow(dead_code)]
impl TimerPhase {
    pub const ALL: [TimerPhase; 3] = [
        TimerPhase::Focus,
        TimerPhase::ShortBreak,
        TimerPhase::LongBreak,
    ];

    pub fn title(self) -> &'static str {
        match self {
            TimerPhase::Focus => "专注",
            TimerPhase::ShortBreak => "短休息",
            TimerPhase::LongBreak => "长休息",
        }
    }

    pub fn active_title(self) -> &'static str {
        match self {
            TimerPhase::Focus => "专注中",
            TimerPhase::ShortBreak => "短休息中",
            TimerPhase::LongBreak => "长休息中",
        }
    }

    pub fn is_break(self) -> bool {
        matches!(self, TimerPhase::ShortBreak | TimerPhase::LongBreak)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TimerRunState {
    Idle,
    Running,
    Paused,
    AwaitingNext,
}

// MARK: - Session Record & History

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionOutcome {
    Completed,
    Skipped,
}

impl SessionOutcome {
    pub fn label(self) -> &'static str {
        match self {
            SessionOutcome::Completed => "已完成",
            SessionOutcome::Skipped => "已跳过",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PomodoroRecord {
    pub id: Uuid,
    pub started_at: DateTime<Local>,
    pub ended_at: DateTime<Local>,
    pub duration_seconds: i64,
    pub phase: TimerPhase,
    pub outcome: SessionOutcome,
}

impl PomodoroRecord {
    pub fn new(
        started_at: DateTime<Local>,
        ended_at: DateTime<Local>,
        duration_seconds: i64,
        phase: TimerPhase,
        outcome: SessionOutcome,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            started_at,
            ended_at,
            duration_seconds,
            phase,
            outcome,
        }
    }

    pub fn duration_minutes(&self) -> f64 {
        self.duration_seconds as f64 / 60.0
    }

    pub fn rounded_minutes(&self) -> i64 {
        ((self.duration_seconds as f64 / 60.0).round() as i64).max(1)
    }
}

// MARK: - Duration Presets

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DurationPreset {
    pub id: String,
    pub name: String,
    pub focus_minutes: i32,
    pub short_break_minutes: i32,
    pub long_break_minutes: i32,
    pub is_built_in: bool,
}

impl DurationPreset {
    pub fn built_in_presets() -> Vec<DurationPreset> {
        vec![
            DurationPreset {
                id: "15-5".to_string(),
                name: "15 / 5".to_string(),
                focus_minutes: 15,
                short_break_minutes: 5,
                long_break_minutes: 15,
                is_built_in: true,
            },
            DurationPreset {
                id: "25-5".to_string(),
                name: "25 / 5".to_string(),
                focus_minutes: 25,
                short_break_minutes: 5,
                long_break_minutes: 15,
                is_built_in: true,
            },
            DurationPreset {
                id: "50-10".to_string(),
                name: "50 / 10".to_string(),
                focus_minutes: 50,
                short_break_minutes: 10,
                long_break_minutes: 20,
                is_built_in: true,
            },
        ]
    }
}

// MARK: - Visual & Status Bar Customization

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MenuBarIconStyle {
    Ring,
    Pie,
    Tomato,
}

#[allow(dead_code)]
impl MenuBarIconStyle {
    pub const ALL: [MenuBarIconStyle; 3] = [
        MenuBarIconStyle::Ring,
        MenuBarIconStyle::Pie,
        MenuBarIconStyle::Tomato,
    ];

    pub fn title(self) -> &'static str {
        match self {
            MenuBarIconStyle::Ring => "进度圆环",
            MenuBarIconStyle::Pie => "实心扇形",
            MenuBarIconStyle::Tomato => "极简番茄",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MenuBarTimeMode {
    ActiveOnly,
    Always,
    Hidden,
}

impl MenuBarTimeMode {
    pub const ALL: [MenuBarTimeMode; 3] = [
        MenuBarTimeMode::ActiveOnly,
        MenuBarTimeMode::Always,
        MenuBarTimeMode::Hidden,
    ];

    pub fn title(self) -> &'static str {
        match self {
            MenuBarTimeMode::ActiveOnly => "仅计时中显示",
            MenuBarTimeMode::Always => "始终显示",
            MenuBarTimeMode::Hidden => "仅显示图标",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProgressDirection {
    FillUp,
    CountDown,
}

#[allow(dead_code)]
impl ProgressDirection {
    pub const ALL: [ProgressDirection; 2] = [
        ProgressDirection::FillUp,
        ProgressDirection::CountDown,
    ];

    pub fn title(self) -> &'static str {
        match self {
            ProgressDirection::FillUp => "正向填充",
            ProgressDirection::CountDown => "倒计递减",
        }
    }
}

/// Single fixed Focus accent: refined, warm tomato red (#D64D4A) — iconic yet comfortable.
pub const FIXED_FOCUS_ACCENT: Rgb = Rgb::rgb(0.84, 0.30, 0.29);

/// Single fixed Break accent: low-saturation Tomato Calyx leaf green (#4C8253) — calm, cohesive, zero purple.
pub const FIXED_BREAK_ACCENT: Rgb = Rgb::rgb(0.298, 0.510, 0.325);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ThemePreset {
    Tomato,
    Coral,
    Forest,
    Ocean,
    Violet,
    Rose,
    Custom,
}

#[allow(dead_code)]
impl ThemePreset {
    pub fn title(self) -> &'static str {
        "朱砂番茄红"
    }

    /// Focus accent is intentionally fixed to a single curated tomato red (non-configurable).
    pub fn focus_rgb(self, _custom_hue: f64) -> Rgb {
        FIXED_FOCUS_ACCENT
    }
}

// MARK: - Fixed Soothing Break Color & Flat Rest Icon Customization

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BreakColorPreset {
    Sage,
    FjordBlue,
    ChamomileLatte,
    LavenderMist,
}

#[allow(dead_code)]
impl BreakColorPreset {
    pub fn title(self) -> &'static str {
        "番茄蒂叶绿"
    }

    /// Break accent is intentionally fixed to a single low-saturation soothing sage green (non-configurable).
    pub fn rgb(self) -> Rgb {
        FIXED_BREAK_ACCENT
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BreakIconStyle {
    Mug,
    Sprout,
    SleepingTomato,
    MoonStar,
    ClassicTomato,
}

#[allow(dead_code)]
impl BreakIconStyle {
    pub const ALL: [BreakIconStyle; 5] = [
        BreakIconStyle::Mug,
        BreakIconStyle::Sprout,
        BreakIconStyle::SleepingTomato,
        BreakIconStyle::MoonStar,
        BreakIconStyle::ClassicTomato,
    ];

    pub fn title(self) -> &'static str {
        match self {
            BreakIconStyle::Mug => "热气茶咖",
            BreakIconStyle::Sprout => "双叶嫩芽",
            BreakIconStyle::SleepingTomato => "打盹番茄",
            BreakIconStyle::MoonStar => "小憩弯月",
            BreakIconStyle::ClassicTomato => "经典番茄",
        }
    }
}

// MARK: - Menu Bar Text Color & Workday Countdown Models

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MenuBarTextColorPreset {
    SystemAdaptive,
    FollowTheme,
    CoralRed,
    AmberGold,
    EmeraldJade,
    CeruleanBlue,
    IrisViolet,
    MutedSlate,
    Custom,
}

impl MenuBarTextColorPreset {
    pub const ALL: [MenuBarTextColorPreset; 9] = [
        MenuBarTextColorPreset::SystemAdaptive,
        MenuBarTextColorPreset::FollowTheme,
        MenuBarTextColorPreset::CoralRed,
        MenuBarTextColorPreset::AmberGold,
        MenuBarTextColorPreset::EmeraldJade,
        MenuBarTextColorPreset::CeruleanBlue,
        MenuBarTextColorPreset::IrisViolet,
        MenuBarTextColorPreset::MutedSlate,
        MenuBarTextColorPreset::Custom,
    ];

    pub fn title(self) -> &'static str {
        match self {
            MenuBarTextColorPreset::SystemAdaptive => "系统默认",
            MenuBarTextColorPreset::FollowTheme => "跟随主题",
            MenuBarTextColorPreset::CoralRed => "珊瑚绯红",
            MenuBarTextColorPreset::AmberGold => "暖阳琥珀",
            MenuBarTextColorPreset::EmeraldJade => "翡翠草木",
            MenuBarTextColorPreset::CeruleanBlue => "晴空蔚蓝",
            MenuBarTextColorPreset::IrisViolet => "鸢尾罗兰",
            MenuBarTextColorPreset::MutedSlate => "低调冷灰",
            MenuBarTextColorPreset::Custom => "自定义色",
        }
    }

    pub fn resolve_rgb(self, is_dark: bool, custom_hue: f64, theme_fallback: Rgb) -> Rgb {
        match self {
            MenuBarTextColorPreset::SystemAdaptive => {
                if is_dark { Rgb::rgb(0.95, 0.94, 0.92) } else { Rgb::rgb(0.14, 0.13, 0.12) }
            }
            MenuBarTextColorPreset::FollowTheme => {
                let (h, s, b) = theme_fallback.to_hsv();
                if is_dark {
                    Rgb::from_hsv(h, (s * 0.88).max(0.35), b.max(0.92), 1.0)
                } else {
                    Rgb::from_hsv(h, (s * 1.08).min(1.0), (b * 0.88).min(0.76), 1.0)
                }
            }
            MenuBarTextColorPreset::CoralRed => {
                if is_dark { Rgb::rgb(1.00, 0.42, 0.39) } else { Rgb::rgb(0.84, 0.18, 0.18) }
            }
            MenuBarTextColorPreset::AmberGold => {
                if is_dark { Rgb::rgb(1.00, 0.68, 0.24) } else { Rgb::rgb(0.80, 0.40, 0.04) }
            }
            MenuBarTextColorPreset::EmeraldJade => {
                if is_dark { Rgb::rgb(0.36, 0.86, 0.50) } else { Rgb::rgb(0.11, 0.56, 0.27) }
            }
            MenuBarTextColorPreset::CeruleanBlue => {
                if is_dark { Rgb::rgb(0.38, 0.72, 1.00) } else { Rgb::rgb(0.10, 0.43, 0.83) }
            }
            MenuBarTextColorPreset::IrisViolet => {
                if is_dark { Rgb::rgb(0.70, 0.54, 1.00) } else { Rgb::rgb(0.45, 0.24, 0.82) }
            }
            MenuBarTextColorPreset::MutedSlate => {
                if is_dark { Rgb::rgb(0.72, 0.72, 0.72) } else { Rgb::rgb(0.38, 0.38, 0.38) }
            }
            MenuBarTextColorPreset::Custom => {
                let h = custom_hue.clamp(0.0, 1.0) as f32;
                if is_dark {
                    Rgb::from_hsv(h, 0.68, 0.96, 1.0)
                } else {
                    Rgb::from_hsv(h, 0.85, 0.74, 1.0)
                }
            }
        }
    }
}

/// Single fixed Workday Countdown accent: warm calm amber (#D68A3D).
pub const FIXED_WORKDAY_AMBER: Rgb = Rgb::rgb(0.84, 0.54, 0.24);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum FloatingPillStyle {
    #[default]
    ClassicCapsule,
    TwoLineCard,
    SplitCapsules,
    BottomTrackCard,
}

impl FloatingPillStyle {
    pub const ALL: [FloatingPillStyle; 4] = [
        FloatingPillStyle::ClassicCapsule,
        FloatingPillStyle::TwoLineCard,
        FloatingPillStyle::SplitCapsules,
        FloatingPillStyle::BottomTrackCard,
    ];

    #[allow(dead_code)]
    pub fn title(self) -> &'static str {
        match self {
            FloatingPillStyle::ClassicCapsule => "宽敞双舱胶囊",
            FloatingPillStyle::TwoLineCard => "双行信息卡片",
            FloatingPillStyle::SplitCapsules => "分体双圆胶囊",
            FloatingPillStyle::BottomTrackCard => "底轨分栏卡片",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DayEnergyGlassPalette {
    SunAmber,
    SkyCerulean,
    EmeraldVitality,
    AuroraViolet,
    WarmCoral,
    SmartDynamic,
}

#[allow(dead_code)]
impl DayEnergyGlassPalette {
    pub fn title(self) -> &'static str {
        "暖阳琥珀"
    }

    pub fn short_title(self) -> &'static str {
        self.title()
    }

    /// Workday countdown accent is intentionally fixed to default warm amber (non-configurable).
    pub fn resolved_base_rgb(self, _fraction: f64) -> Rgb {
        FIXED_WORKDAY_AMBER
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DayCountdownMenuBarFormat {
    HoursMinutes,
    Percentage,
    Both,
}

#[allow(dead_code)]
impl DayCountdownMenuBarFormat {
    pub const ALL: [DayCountdownMenuBarFormat; 3] = [
        DayCountdownMenuBarFormat::HoursMinutes,
        DayCountdownMenuBarFormat::Percentage,
        DayCountdownMenuBarFormat::Both,
    ];

    pub fn title(self) -> &'static str {
        match self {
            DayCountdownMenuBarFormat::HoursMinutes => "剩余时间",
            DayCountdownMenuBarFormat::Percentage => "百分比",
            DayCountdownMenuBarFormat::Both => "时间+百分比",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkdayCountdownStatus {
    BeforeStart,
    InProgress,
    Ended,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkdayCountdownSnapshot {
    pub status: WorkdayCountdownStatus,
    pub start_date: DateTime<Local>,
    pub end_date: DateTime<Local>,
    pub total_seconds: i64,
    pub remaining_seconds: i64,
    pub elapsed_seconds: i64,
    pub seconds_until_start: i64,
}

impl WorkdayCountdownSnapshot {
    pub fn remaining_fraction(&self) -> f64 {
        if self.total_seconds <= 0 {
            return 0.0;
        }
        (self.remaining_seconds as f64 / self.total_seconds as f64).clamp(0.0, 1.0)
    }

    pub fn elapsed_fraction(&self) -> f64 {
        (1.0 - self.remaining_fraction()).clamp(0.0, 1.0)
    }

    pub fn remaining_percentage_int(&self) -> i32 {
        (self.remaining_fraction() * 100.0).round() as i32
    }

    pub fn remaining_percentage_one_decimal(&self) -> String {
        format!("{:.1}%", self.remaining_fraction() * 100.0)
    }

    pub fn elapsed_percentage_one_decimal(&self) -> String {
        format!("{:.1}%", self.elapsed_fraction() * 100.0)
    }

    pub fn formatted_remaining_hms(&self) -> String {
        let clamped = self.remaining_seconds.max(0);
        let h = clamped / 3600;
        let m = (clamped % 3600) / 60;
        let s = clamped % 60;
        format!("{:02}:{:02}:{:02}", h, m, s)
    }

    pub fn formatted_remaining_hours_minutes_chinese(&self) -> String {
        if self.remaining_seconds <= 0 {
            return "0分".to_string();
        }
        let total_mins = (self.remaining_seconds as f64 / 60.0).ceil() as i64;
        let h = total_mins / 60;
        let m = total_mins % 60;
        if h > 0 {
            format!("{}小时{:02}分", h, m)
        } else {
            format!("{}分", m)
        }
    }

    pub fn formatted_compact_hours_minutes(&self) -> String {
        if self.remaining_seconds <= 0 {
            return "0m".to_string();
        }
        let total_mins = (self.remaining_seconds as f64 / 60.0).ceil() as i64;
        let h = total_mins / 60;
        let m = total_mins % 60;
        if h > 0 {
            format!("{}h {:02}m", h, m)
        } else {
            format!("{}m", m)
        }
    }

    pub fn menu_bar_parts(&self, format: DayCountdownMenuBarFormat) -> (String, Option<String>) {
        let time_str = self.formatted_compact_hours_minutes();
        let pct_str = format!("{}%", self.remaining_percentage_int());
        match format {
            DayCountdownMenuBarFormat::HoursMinutes => (time_str, None),
            DayCountdownMenuBarFormat::Percentage => (pct_str, None),
            DayCountdownMenuBarFormat::Both => (time_str, Some(pct_str)),
        }
    }

    #[allow(dead_code)]
    pub fn format_for_menu_bar(&self, format: DayCountdownMenuBarFormat) -> String {
        let (p, s) = self.menu_bar_parts(format);
        match s {
            Some(sec) => format!("{} | {}", p, sec),
            None => p,
        }
    }

    pub fn format_clock_minutes(total_minutes: i32) -> String {
        let wrapped = total_minutes.rem_euclid(1440);
        format!("{:02}:{:02}", wrapped / 60, wrapped % 60)
    }

    pub fn compute(now: DateTime<Local>, start_minutes: i32, end_minutes: i32) -> Self {
        let s_min = start_minutes.rem_euclid(1440) as i64;
        let e_min = end_minutes.rem_euclid(1440) as i64;

        let today = now.date_naive();
        let at_minutes = |d: NaiveDate, mins: i64| -> DateTime<Local> {
            let naive = d.and_hms_opt(0, 0, 0).unwrap() + Duration::minutes(mins);
            Local
                .from_local_datetime(&naive)
                .earliest()
                .or_else(|| Local.from_local_datetime(&naive).latest())
                .unwrap_or(now)
        };

        let (start_date, end_date) = if s_min < e_min {
            (at_minutes(today, s_min), at_minutes(today, e_min))
        } else if s_min > e_min {
            // Overnight shift (e.g., 20:00 -> 04:00 next day)
            let now_min = (now.hour() * 60 + now.minute()) as i64;
            if now_min < e_min {
                let yesterday = today - Duration::days(1);
                (at_minutes(yesterday, s_min), at_minutes(today, e_min))
            } else {
                let tomorrow = today + Duration::days(1);
                (at_minutes(today, s_min), at_minutes(tomorrow, e_min))
            }
        } else {
            let s = at_minutes(today, s_min);
            (s, s + Duration::hours(1))
        };

        let total_sec = (end_date - start_date).num_seconds().max(60);

        if now < start_date {
            let diff_ms = (start_date - now).num_milliseconds();
            let until = ((diff_ms as f64) / 1000.0).ceil() as i64;
            Self {
                status: WorkdayCountdownStatus::BeforeStart,
                start_date,
                end_date,
                total_seconds: total_sec,
                remaining_seconds: total_sec,
                elapsed_seconds: 0,
                seconds_until_start: until.max(0),
            }
        } else if now >= end_date {
            Self {
                status: WorkdayCountdownStatus::Ended,
                start_date,
                end_date,
                total_seconds: total_sec,
                remaining_seconds: 0,
                elapsed_seconds: total_sec,
                seconds_until_start: 0,
            }
        } else {
            let diff_ms = (end_date - now).num_milliseconds();
            let rem = (((diff_ms as f64) / 1000.0).ceil() as i64).clamp(0, total_sec);
            let elap = (total_sec - rem).max(0);
            Self {
                status: WorkdayCountdownStatus::InProgress,
                start_date,
                end_date,
                total_seconds: total_sec,
                remaining_seconds: rem,
                elapsed_seconds: elap,
                seconds_until_start: 0,
            }
        }
    }
}

// MARK: - Sound Choice

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlertSoundOption {
    #[serde(rename = "Glass")]
    Glass,
    #[serde(rename = "Hero")]
    Hero,
    #[serde(rename = "Ping")]
    Ping,
    #[serde(rename = "Purr")]
    Purr,
    #[serde(rename = "Pop")]
    Pop,
    #[serde(rename = "Mute")]
    Mute,
}

impl AlertSoundOption {
    pub const ALL: [AlertSoundOption; 6] = [
        AlertSoundOption::Glass,
        AlertSoundOption::Hero,
        AlertSoundOption::Ping,
        AlertSoundOption::Purr,
        AlertSoundOption::Pop,
        AlertSoundOption::Mute,
    ];

    pub fn title(self) -> &'static str {
        match self {
            AlertSoundOption::Glass => "清脆琉璃 (Glass)",
            AlertSoundOption::Hero => "明快和弦 (Hero)",
            AlertSoundOption::Ping => "轻盈叮咚 (Ping)",
            AlertSoundOption::Purr => "柔和木琴 (Purr)",
            AlertSoundOption::Pop => "极简气泡 (Pop)",
            AlertSoundOption::Mute => "静音",
        }
    }
}

// MARK: - App Settings

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub schema_version: i32,
    pub focus_minutes: i32,
    pub short_break_minutes: i32,
    pub long_break_minutes: i32,
    pub pomodoros_per_cycle: i32,
    pub daily_goal: i32,

    // Pro Autopilot & Workflow
    pub auto_start_break: bool,
    pub auto_start_next_focus: bool,
    pub auto_hide_panel_on_start: bool,

    // Pro Menu Bar / Floating Pill & Visuals
    pub theme: ThemePreset,
    pub custom_hue: f64,
    pub break_color_preset: BreakColorPreset,
    pub break_icon_style: BreakIconStyle,
    pub menu_bar_icon_style: MenuBarIconStyle,
    pub menu_bar_time_mode: MenuBarTimeMode,
    pub colored_menu_bar_icon: bool,
    pub progress_direction: ProgressDirection,
    pub pomo_menu_bar_text_color: MenuBarTextColorPreset,
    pub pomo_menu_bar_custom_hue: f64,

    // Workday Countdown ("日倒计时")
    pub workday_start_minutes: i32,
    pub workday_end_minutes: i32,
    pub day_countdown_show_in_menu_bar: bool,
    pub day_countdown_menu_bar_format: DayCountdownMenuBarFormat,
    pub day_energy_palette: DayEnergyGlassPalette,
    pub day_countdown_menu_bar_color: MenuBarTextColorPreset,
    pub day_countdown_custom_hue: f64,

    // Pro History & Work Day Boundary
    pub work_day_start_hour: i32,

    // Notifications & Audio
    pub alert_sound: AlertSoundOption,
    pub system_notification_enabled: bool,

    // Saved Custom Presets
    pub custom_presets: Vec<DurationPreset>,

    // Windows Desktop Floating Pill
    pub show_floating_pill: bool,
    #[serde(default)]
    pub floating_pill_style: FloatingPillStyle,
    pub floating_pill_x: Option<i32>,
    pub floating_pill_y: Option<i32>,
    pub dark_mode_preference: i32, // 0 = follow system, 1 = light, 2 = dark
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            schema_version: 4,
            focus_minutes: 25,
            short_break_minutes: 5,
            long_break_minutes: 15,
            pomodoros_per_cycle: 4,
            daily_goal: 8,
            auto_start_break: true,
            auto_start_next_focus: false,
            auto_hide_panel_on_start: true,
            theme: ThemePreset::Tomato,
            custom_hue: 0.03,
            break_color_preset: BreakColorPreset::Sage,
            break_icon_style: BreakIconStyle::Sprout,
            menu_bar_icon_style: MenuBarIconStyle::Tomato,
            menu_bar_time_mode: MenuBarTimeMode::Always,
            colored_menu_bar_icon: true,
            progress_direction: ProgressDirection::FillUp,
            pomo_menu_bar_text_color: MenuBarTextColorPreset::SystemAdaptive,
            pomo_menu_bar_custom_hue: 0.03,
            workday_start_minutes: 9 * 60,
            workday_end_minutes: 18 * 60,
            day_countdown_show_in_menu_bar: true,
            day_countdown_menu_bar_format: DayCountdownMenuBarFormat::Both,
            day_energy_palette: DayEnergyGlassPalette::SunAmber,
            day_countdown_menu_bar_color: MenuBarTextColorPreset::SystemAdaptive,
            day_countdown_custom_hue: 0.09,
            work_day_start_hour: 4,
            alert_sound: AlertSoundOption::Glass,
            system_notification_enabled: true,
            custom_presets: Vec::new(),
            show_floating_pill: true,
            floating_pill_style: FloatingPillStyle::ClassicCapsule,
            floating_pill_x: None,
            floating_pill_y: None,
            dark_mode_preference: 0,
        }
    }
}

impl AppSettings {
    pub fn active_rgb(&self, phase: TimerPhase) -> Rgb {
        match phase {
            TimerPhase::Focus => self.theme.focus_rgb(self.custom_hue),
            TimerPhase::ShortBreak | TimerPhase::LongBreak => self.break_color_preset.rgb(),
        }
    }

    pub fn all_presets(&self) -> Vec<DurationPreset> {
        let mut list = DurationPreset::built_in_presets();
        list.extend(self.custom_presets.iter().cloned());
        list
    }

    pub fn duration_seconds(&self, phase: TimerPhase) -> i64 {
        match phase {
            TimerPhase::Focus => self.focus_minutes.max(1) as i64 * 60,
            TimerPhase::ShortBreak => self.short_break_minutes.max(1) as i64 * 60,
            TimerPhase::LongBreak => self.long_break_minutes.max(1) as i64 * 60,
        }
    }

    pub fn matching_preset_id(&self) -> Option<String> {
        self.all_presets().into_iter().find_map(|p| {
            if p.focus_minutes == self.focus_minutes
                && p.short_break_minutes == self.short_break_minutes
                && p.long_break_minutes == self.long_break_minutes
            {
                Some(p.id)
            } else {
                None
            }
        })
    }
}

// MARK: - Work Day Calendar Helper

pub struct WorkDayCalendar;

impl WorkDayCalendar {
    /// Shifts timestamp backward by `work_day_start_hour` hours so sessions after midnight
    /// before `work_day_start_hour` belong to the previous work day.
    pub fn logical_day(dt: DateTime<Local>, start_hour: i32) -> NaiveDate {
        let clamped = start_hour.clamp(0, 12) as i64;
        (dt - Duration::hours(clamped)).date_naive()
    }

    pub fn is_same_work_day(lhs: DateTime<Local>, rhs: DateTime<Local>, start_hour: i32) -> bool {
        Self::logical_day(lhs, start_hour) == Self::logical_day(rhs, start_hour)
    }

    pub fn format_mmss(total_seconds: i64) -> String {
        let clamped = total_seconds.max(0);
        let hours = clamped / 3600;
        let minutes = (clamped % 3600) / 60;
        let seconds = clamped % 60;
        if hours > 0 {
            format!("{}:{:02}:{:02}", hours, minutes, seconds)
        } else {
            format!("{:02}:{:02}", minutes, seconds)
        }
    }

    pub fn format_duration_chinese(minutes: i64) -> String {
        if minutes < 60 {
            return format!("{} 分钟", minutes);
        }
        let h = minutes / 60;
        let m = minutes % 60;
        if m == 0 {
            format!("{} 小时", h)
        } else {
            format!("{} 小时 {} 分", h, m)
        }
    }

    pub fn weekday_short_zh(date: NaiveDate) -> &'static str {
        match date.weekday() {
            chrono::Weekday::Mon => "周一",
            chrono::Weekday::Tue => "周二",
            chrono::Weekday::Wed => "周三",
            chrono::Weekday::Thu => "周四",
            chrono::Weekday::Fri => "周五",
            chrono::Weekday::Sat => "周六",
            chrono::Weekday::Sun => "周日",
        }
    }
}
