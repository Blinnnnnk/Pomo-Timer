use std::fs;
use std::path::PathBuf;

use chrono::Local;
use directories::ProjectDirs;

use crate::models::{AppSettings, PomodoroRecord, WorkDayCalendar};

pub struct StorageManager {
    base_dir: PathBuf,
    settings_path: PathBuf,
    history_path: PathBuf,
}

impl StorageManager {
    pub fn new() -> Self {
        // Portable mode: if a `data` folder or `portable.txt` exists beside PomoTimer.exe,
        // store settings & history locally so the whole folder can travel on any PC / USB drive.
        let portable_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .and_then(|exe_dir| {
                let data_dir = exe_dir.join("data");
                if data_dir.is_dir() || exe_dir.join("portable.txt").is_file() {
                    Some(data_dir)
                } else {
                    None
                }
            });

        let base_dir = portable_dir.unwrap_or_else(|| {
            ProjectDirs::from("", "", "PomoTimerClone")
                .map(|pd| pd.data_dir().to_path_buf())
                .unwrap_or_else(|| std::env::temp_dir().join("PomoTimerClone"))
        });
        let _ = fs::create_dir_all(&base_dir);
        let settings_path = base_dir.join("settings.json");
        let history_path = base_dir.join("history.json");
        Self {
            base_dir,
            settings_path,
            history_path,
        }
    }

    #[cfg(test)]
    pub fn new_in_dir(base_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&base_dir);
        let settings_path = base_dir.join("settings.json");
        let history_path = base_dir.join("history.json");
        Self {
            base_dir,
            settings_path,
            history_path,
        }
    }

    #[allow(dead_code)]
    pub fn data_dir_path(&self) -> String {
        self.base_dir.to_string_lossy().to_string()
    }

    pub fn load_settings(&self) -> AppSettings {
        let Ok(raw) = fs::read_to_string(&self.settings_path) else {
            return AppSettings::default();
        };
        let Ok(mut decoded) = serde_json::from_str::<AppSettings>(&raw) else {
            return AppSettings::default();
        };
        if decoded.schema_version < 4 {
            decoded.schema_version = 4;
            decoded.menu_bar_icon_style = crate::models::MenuBarIconStyle::Tomato;
            decoded.progress_direction = crate::models::ProgressDirection::FillUp;
            self.save_settings(&decoded);
        }
        decoded
    }

    pub fn save_settings(&self, settings: &AppSettings) {
        let Ok(json) = serde_json::to_string_pretty(settings) else {
            return;
        };
        let tmp = self.settings_path.with_extension("json.tmp");
        if fs::write(&tmp, json.as_bytes()).is_ok() {
            let _ = fs::rename(&tmp, &self.settings_path);
        } else {
            let _ = fs::write(&self.settings_path, json.as_bytes());
        }
    }

    pub fn load_history(&self) -> Vec<PomodoroRecord> {
        let Ok(raw) = fs::read_to_string(&self.history_path) else {
            return Vec::new();
        };
        let Ok(mut decoded) = serde_json::from_str::<Vec<PomodoroRecord>>(&raw) else {
            return Vec::new();
        };
        decoded.sort_by_key(|r| r.started_at);
        decoded
    }

    pub fn save_history(&self, records: &[PomodoroRecord]) {
        let Ok(json) = serde_json::to_string_pretty(records) else {
            return;
        };
        let tmp = self.history_path.with_extension("json.tmp");
        if fs::write(&tmp, json.as_bytes()).is_ok() {
            let _ = fs::rename(&tmp, &self.history_path);
        } else {
            let _ = fs::write(&self.history_path, json.as_bytes());
        }
    }

    /// UTF-8 BOM CSV ensures Microsoft Excel renders Chinese characters cleanly.
    pub fn generate_csv(records: &[PomodoroRecord], work_day_start_hour: i32) -> String {
        let mut lines = Vec::with_capacity(records.len() + 1);
        lines.push("\u{FEFF}归属工作日,开始时间,结束时间,阶段,状态,时长(秒),时长(分钟)".to_string());

        let mut sorted: Vec<&PomodoroRecord> = records.iter().collect();
        sorted.sort_by_key(|r| r.started_at);

        for rec in sorted {
            let work_day = WorkDayCalendar::logical_day(rec.started_at, work_day_start_hour);
            let work_day_str = work_day.format("%Y-%m-%d");
            let start_str = rec.started_at.format("%Y-%m-%d %H:%M:%S");
            let end_str = rec.ended_at.format("%Y-%m-%d %H:%M:%S");
            let phase_str = rec.phase.title();
            let outcome_str = rec.outcome.label();
            let mins_str = format!("{:.1}", rec.duration_minutes());
            lines.push(format!(
                "{},{},{},{},{},{},{}",
                work_day_str, start_str, end_str, phase_str, outcome_str, rec.duration_seconds, mins_str
            ));
        }

        lines.join("\r\n")
    }

    pub fn export_csv_interactively(records: &[PomodoroRecord], work_day_start_hour: i32) -> (bool, Option<String>) {
        let csv = Self::generate_csv(records, work_day_start_hour);
        let default_name = format!("PomoTimer_专注记录_{}.csv", Local::now().format("%Y%m%d_%H%M"));

        let Some(path) = rfd::FileDialog::new()
            .set_title("导出番茄钟专注记录 (CSV)")
            .set_file_name(&default_name)
            .add_filter("CSV 文件", &["csv"])
            .save_file()
        else {
            return (false, None);
        };

        match fs::write(&path, csv.as_bytes()) {
            Ok(()) => {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "export.csv".to_string());
                (true, Some(name))
            }
            Err(e) => (false, Some(e.to_string())),
        }
    }
}
