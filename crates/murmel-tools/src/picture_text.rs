//! The texts of an exported picture (the maintainer's cards of
//! 2026-12-13, "Title + text with fields" and "Export time, formats"):
//! the title, your own lines and the timestamp, with their placeholders
//! filled in, as [`TextBlock`]s for the overlay. The time is the export's
//! in the computer's time zone, read with jiff (Unlicense OR MIT).

use jiff::ZonedDateTime;
use jiff::fmt::strtime;
use murmel_engine::Session;
use murmel_engine::export_look::{ExportLook, TEXT_PT};
use murmel_engine::i18n::I18n;
use murmel_engine::legend::Legend;
use murmel_render::overlay::TextBlock;

use crate::Diagnostic;

/// The placeholders a title or text takes, as the export window and the
/// docs list them.
pub const PLACEHOLDERS: [&str; 7] = [
    "{date}",
    "{time}",
    "{datetime}",
    "{file}",
    "{field}",
    "{step}",
    "{sim_time}",
];

/// What the placeholders stand for in one picture.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fields {
    pub date: String,
    pub time: String,
    pub datetime: String,
    /// The mesh file's name.
    pub file: String,
    /// The legend's title: the field (or quality metric) shown.
    pub field: String,
    /// The step of the open series.
    pub step: String,
    /// The simulated time of the step shown.
    pub sim_time: String,
}

impl Fields {
    /// The fields of `s` as shown, at `now`.
    pub fn of(s: &Session, i18n: &I18n, now: &ZonedDateTime) -> Fields {
        let at = |p: &str| strtime::format(p, now).unwrap_or_default();
        Fields {
            date: at("%Y-%m-%d"),
            time: at("%H:%M"),
            datetime: at("%Y-%m-%d %H:%M"),
            file: s
                .mesh
                .as_ref()
                .and_then(|m| m.path.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            field: Legend::of(s)
                .map(|l| l.title.text(i18n))
                .unwrap_or_default(),
            step: s
                .series
                .as_ref()
                .map(|r| r.entry().step.to_string())
                .unwrap_or_default(),
            sim_time: crate::series::shown_time(s)
                .map(crate::series::time_text)
                .unwrap_or_default(),
        }
    }
}

/// `text` with each placeholder replaced; other braces stay as written.
pub fn fill(text: &str, f: &Fields) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let tail = &rest[open..];
        let value = tail.find('}').and_then(|close| {
            let v = match &tail[1..close] {
                "date" => &f.date,
                "time" => &f.time,
                "datetime" => &f.datetime,
                "file" => &f.file,
                "field" => &f.field,
                "step" => &f.step,
                "sim_time" => &f.sim_time,
                _ => return None,
            };
            Some((v, close))
        });
        match value {
            Some((v, close)) => {
                out.push_str(v);
                rest = &tail[close + 1..];
            }
            None => {
                out.push('{');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// `now` written with the strftime `pattern` (EXPORT001 for a pattern
/// jiff cannot write).
pub fn stamp(pattern: &str, now: &ZonedDateTime) -> Result<String, Diagnostic> {
    strtime::format(pattern, now)
        .map_err(|e| Diagnostic::new("EXPORT001", format!("timestamp_pattern {pattern:?}: {e}")))
}

/// The watermark's text of `look` with its placeholders filled in;
/// empty for none.
pub fn watermark(look: &ExportLook, s: &Session, i18n: &I18n, now: &ZonedDateTime) -> String {
    if look.watermark.trim().is_empty() {
        return String::new();
    }
    fill(&look.watermark, &Fields::of(s, i18n, now))
}

/// The time now written with `pattern` (the export window's preview).
pub fn stamp_now(pattern: &str) -> Result<String, Diagnostic> {
    stamp(pattern, &ZonedDateTime::now())
}

/// One line in a panel, in the theme's colour at the usual size.
pub fn note(text: String, at: murmel_engine::export_look::Anchor) -> TextBlock {
    TextBlock {
        text,
        at,
        pt: TEXT_PT as f32,
        color: None,
        opacity: 1.0,
        panel: true,
    }
}

/// The texts `look` puts over a picture of `s` at `now`: the title, your
/// lines, then the timestamp, in the order they stack at one anchor.
pub fn blocks(
    look: &ExportLook,
    s: &Session,
    i18n: &I18n,
    now: &ZonedDateTime,
) -> Result<Vec<TextBlock>, Diagnostic> {
    if look.title.trim().is_empty() && look.texts.is_empty() && !look.timestamp {
        return Ok(Vec::new());
    }
    let f = Fields::of(s, i18n, now);
    let mut out = Vec::new();
    let title = fill(&look.title, &f);
    if !title.trim().is_empty() {
        out.push(TextBlock {
            text: title,
            at: look.title_at,
            pt: look.title_size as f32,
            color: None,
            opacity: 1.0,
            panel: false,
        });
    }
    for t in &look.texts {
        let text = fill(&t.text, &f);
        if text.trim().is_empty() {
            continue;
        }
        out.push(TextBlock {
            text,
            at: t.at,
            pt: t.size as f32,
            color: t.color,
            opacity: t.opacity as f32,
            panel: t.panel,
        });
    }
    if look.timestamp {
        let pattern = look.timestamp_format.pattern(&look.timestamp_pattern);
        out.push(note(stamp(&pattern, now)?, look.timestamp_at));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn noon() -> ZonedDateTime {
        date(2026, 12, 13)
            .at(14, 5, 0, 0)
            .in_tz("Europe/Vienna")
            .unwrap()
    }

    /// Keep: placeholders are filled from the picture and unknown braces
    /// stay as written. Breaks: a title saying "{file}" verbatim, or a
    /// text with a literal "{x}" losing it. No other test reads `fill`'s
    /// handling of unknown and unclosed braces.
    #[test]
    fn placeholders_fill_and_others_stay() {
        let f = Fields {
            date: "2026-12-13".into(),
            time: "14:05".into(),
            datetime: "2026-12-13 14:05".into(),
            file: "duct.vtkhdf".into(),
            field: "|velocity|".into(),
            step: "50".into(),
            sim_time: "0.25".into(),
        };
        assert_eq!(
            fill("{file}: {field} at t = {sim_time} s (step {step})", &f),
            "duct.vtkhdf: |velocity| at t = 0.25 s (step 50)"
        );
        assert_eq!(
            fill("{date} {time} / {datetime}", &f),
            "2026-12-13 14:05 / 2026-12-13 14:05"
        );
        assert_eq!(fill("{x} {file", &f), "{x} {file");
        assert_eq!(fill("{{file}}", &f), "{duct.vtkhdf}");
    }

    /// Keep: the four timestamp formats write the export time as the
    /// card chose (ISO default, long, date, your own). Breaks: a changed
    /// pattern or a jiff update changing month names. The window's
    /// preview and the export use this one function.
    #[test]
    fn timestamp_formats() {
        use murmel_engine::export_look::StampFormat;
        let now = noon();
        let w = |f: StampFormat, own: &str| stamp(&f.pattern(own), &now).unwrap();
        assert_eq!(w(StampFormat::Iso, ""), "2026-12-13 14:05");
        assert_eq!(w(StampFormat::Long, ""), "13 December 2026, 14:05");
        assert_eq!(w(StampFormat::Date, ""), "2026-12-13");
        assert_eq!(w(StampFormat::Custom, "%d.%m.%Y %Hh%M"), "13.12.2026 14h05");
        assert!(stamp("%Y-%", &now).is_err());
    }
}
