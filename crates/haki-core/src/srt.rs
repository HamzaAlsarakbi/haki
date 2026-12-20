use crate::contract::SubtitleCue;

/// Format milliseconds into `HH:MM:SS,mmm` SRT timestamp notation.
pub fn format_srt_timestamp(ms: u64) -> String {
    let hours = ms / 3_600_000;
    let rem = ms % 3_600_000;
    let minutes = rem / 60_000;
    let rem = rem % 60_000;
    let seconds = rem / 1_000;
    let millis = rem % 1_000;
    format!("{hours:02}:{minutes:02}:{seconds:02},{millis:03}")
}

/// Characters per second for a subtitle cue text over its duration.
pub fn reading_speed_cps(text: &str, start_ms: u64, end_ms: u64) -> f64 {
    let dur_s = (end_ms.saturating_sub(start_ms) as f64 / 1000.0).max(0.3);
    let chars = text.chars().filter(|c| *c != '\n' && *c != '\r').count() as f64;
    (chars / dur_s * 10.0).round() / 10.0
}

/// Render cues to SRT text for either Arabic (`use_english = false`) or English (`true`).
pub fn render_srt(cues: &[SubtitleCue], use_english: bool) -> String {
    let mut out = String::new();
    let mut idx = 1u32;
    for cue in cues {
        let text = if use_english {
            cue.en.as_deref().unwrap_or("").trim()
        } else {
            cue.ar.trim()
        };
        if text.is_empty() {
            continue;
        }
        if idx > 1 {
            out.push('\n');
        }
        out.push_str(&format!(
            "{idx}\n{} --> {}\n{text}\n",
            format_srt_timestamp(cue.start_ms),
            format_srt_timestamp(cue.end_ms)
        ));
        idx += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_timestamps_accurately() {
        assert_eq!(format_srt_timestamp(0), "00:00:00,000");
        assert_eq!(format_srt_timestamp(261_640), "00:04:21,640");
        assert_eq!(format_srt_timestamp(3_661_005), "01:01:01,005");
    }

    #[test]
    fn renders_arabic_and_english_srt() {
        let cues = vec![
            SubtitleCue {
                id: 1,
                start_ms: 1_500,
                end_ms: 4_600,
                speaker: Some("Orwa".into()),
                ar: "هي حكاية يحكمها الندم.".into(),
                en: Some("It is a story ruled by regret.".into()),
                cps: 13.4,
            },
            SubtitleCue {
                id: 2,
                start_ms: 5_000,
                end_ms: 7_000,
                speaker: None,
                ar: "نياله صاحب النصيب!".into(),
                en: Some("Lucky whoever gets it!".into()),
                cps: 12.0,
            },
        ];

        let en = render_srt(&cues, true);
        assert!(en.contains("1\n00:00:01,500 --> 00:00:04,600\nIt is a story ruled by regret.\n"));
        assert!(en.contains("2\n00:00:05,000 --> 00:00:07,000\nLucky whoever gets it!\n"));

        let ar = render_srt(&cues, false);
        assert!(ar.contains("هي حكاية يحكمها الندم."));
    }

    #[test]
    fn computes_cps_with_floor_duration() {
        let cps = reading_speed_cps("Hello world", 1_000, 2_000);
        assert_eq!(cps, 11.0);
    }
}
