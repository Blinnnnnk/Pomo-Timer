use std::f32::consts::PI;

use crate::models::{AlertSoundOption, TimerPhase};

/// Generates a short in-memory 16-bit mono PCM WAV buffer and plays it asynchronously via Win32 PlaySoundW.
pub fn play_alert_sound(option: AlertSoundOption) {
    if option == AlertSoundOption::Mute {
        return;
    }

    let wav = synthesize_wav(option);
    std::thread::spawn(move || {
        #[cfg(target_os = "windows")]
        unsafe {
            use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_MEMORY, SND_NODEFAULT, SND_SYNC};
            PlaySoundW(
                wav.as_ptr() as *const u16,
                std::ptr::null_mut(),
                SND_MEMORY | SND_SYNC | SND_NODEFAULT,
            );
        }
        #[cfg(not(target_os = "windows"))]
        let _ = wav;
    });
}

fn synthesize_wav(option: AlertSoundOption) -> Vec<u8> {
    let sample_rate: u32 = 44_100;
    let notes: &[(f32, f32, f32, f32)] = match option {
        // (start_sec, duration_sec, freq_hz, gain)
        AlertSoundOption::Glass => &[
            (0.00, 0.45, 1318.5, 0.28),
            (0.00, 0.45, 2637.0, 0.12),
            (0.14, 0.55, 1760.0, 0.24),
        ],
        AlertSoundOption::Hero => &[
            (0.00, 0.28, 523.25, 0.22),
            (0.11, 0.28, 659.25, 0.24),
            (0.22, 0.55, 783.99, 0.26),
            (0.22, 0.65, 1046.5, 0.20),
        ],
        AlertSoundOption::Ping => &[
            (0.00, 0.55, 1567.98, 0.30),
            (0.00, 0.32, 3135.96, 0.08),
        ],
        AlertSoundOption::Purr => &[
            (0.00, 0.34, 440.0, 0.26),
            (0.09, 0.40, 554.37, 0.22),
            (0.18, 0.45, 659.25, 0.18),
        ],
        AlertSoundOption::Pop => &[
            (0.00, 0.16, 680.0, 0.30),
            (0.07, 0.18, 980.0, 0.24),
        ],
        AlertSoundOption::Mute => &[],
    };

    let total_sec = notes
        .iter()
        .map(|(st, d, _, _)| st + d)
        .fold(0.2f32, f32::max);
    let total_samples = (total_sec * sample_rate as f32).ceil() as usize;
    let mut mix = vec![0.0f32; total_samples];

    for &(start, dur, freq, gain) in notes {
        let s0 = (start * sample_rate as f32) as usize;
        let len = (dur * sample_rate as f32) as usize;
        for i in 0..len {
            let idx = s0 + i;
            if idx >= total_samples {
                break;
            }
            let t = i as f32 / sample_rate as f32;
            let attack = (t / 0.008).min(1.0);
            let decay = (-t * (4.8 / dur.max(0.1))).exp();
            let env = attack * decay;
            let sample = match option {
                AlertSoundOption::Pop => {
                    let sweep = freq * (1.0 + 0.55 * (-t * 24.0).exp());
                    (2.0 * PI * sweep * t).sin()
                }
                AlertSoundOption::Purr => {
                    (2.0 * PI * freq * t).sin() + 0.22 * (4.0 * PI * freq * t).sin()
                }
                _ => (2.0 * PI * freq * t).sin() + 0.14 * (6.0 * PI * freq * t).sin(),
            };
            mix[idx] += sample * env * gain;
        }
    }

    let data_bytes = (total_samples * 2) as u32;
    let mut buf = Vec::with_capacity(44 + data_bytes as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&1u16.to_le_bytes()); // mono
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes()); // block align
    buf.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());

    for s in mix {
        let clamped = (s.clamp(-0.95, 0.95) * i16::MAX as f32) as i16;
        buf.extend_from_slice(&clamped.to_le_bytes());
    }
    buf
}

/// Posts a Windows notification toast (using PowerShell WinRT toast API cleanly in a background thread).
pub fn post_phase_completion_notification(
    finished_phase: TimerPhase,
    next_phase: TimerPhase,
    auto_started_next: bool,
    enabled: bool,
) {
    if !enabled {
        return;
    }

    let (title, body) = match finished_phase {
        TimerPhase::Focus => (
            "🍅 专注完成！",
            if auto_started_next {
                format!(
                    "已自动进入{}，起身活动一下吧（也可点击 +5 分钟继续专注）。",
                    next_phase.title()
                )
            } else {
                format!("干得漂亮！准备好进入{}了吗？", next_phase.title())
            },
        ),
        TimerPhase::ShortBreak | TimerPhase::LongBreak => (
            match finished_phase {
                TimerPhase::ShortBreak => "☕ 短休息结束",
                _ => "☕ 长休息结束",
            },
            if auto_started_next {
                "新的专注番茄已自动开始，保持节奏！".to_string()
            } else {
                "休息完毕，随时可以开启下一个专注番茄。".to_string()
            },
        ),
    };

    let title = title.to_string();
    std::thread::spawn(move || {
        show_windows_toast(&title, &body);
    });
}

#[cfg(target_os = "windows")]
fn show_windows_toast(title: &str, body: &str) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let esc = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&apos;")
    };
    let ps_esc = |s: &str| s.replace('\'', "''");

    let script = format!(
        r#"[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null
$template = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02)
$xml = New-Object Windows.Data.Xml.Dom.XmlDocument
$xml.LoadXml('<toast><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual><audio silent="true"/></toast>')
$toast = [Windows.UI.Notifications.ToastNotification]::new($xml)
$notifier = [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}}\WindowsPowerShell\v1.0\powershell.exe')
$notifier.Show($toast)"#,
        ps_esc(&esc(title)),
        ps_esc(&esc(body)),
    );

    let _ = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

#[cfg(not(target_os = "windows"))]
fn show_windows_toast(_title: &str, _body: &str) {}
