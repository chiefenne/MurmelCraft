//! The Markdown models write, drawn simply.

use egui::{Frame, Margin, RichText, Ui};

use super::look::Look;

/// The Markdown models write, drawn simply: `#` headings, `-`/`*` and
/// numbered lists, fenced code, and **bold** and `code` spans.
pub fn markdown(ui: &mut Ui, look: &Look, text: &str) {
    let mut code: Option<String> = None;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            match code.take() {
                Some(block) => code_block(ui, look, &block),
                None => code = Some(String::new()),
            }
            continue;
        }
        if let Some(block) = code.as_mut() {
            block.push_str(line);
            block.push('\n');
            continue;
        }
        let t = line.trim_end();
        if t.trim().is_empty() {
            ui.add_space(4.0);
            continue;
        }
        let hashes = t.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&hashes) && t[hashes..].starts_with(' ') {
            // a heading: a little larger than the text around it
            let body = egui::TextStyle::Body.resolve(ui.style()).size;
            ui.label(RichText::new(t[hashes..].trim()).font(super::look::semibold(body * 1.15)));
            continue;
        }
        let body = t.trim_start();
        let indent = (t.len() - body.len()) as f32 * 4.0;
        let (lead, rest) =
            if let Some(r) = body.strip_prefix("- ").or_else(|| body.strip_prefix("* ")) {
                ("•".to_string(), r)
            } else if let Some((n, r)) = numbered(body) {
                (format!("{n}."), r)
            } else {
                (String::new(), body)
            };
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            if !lead.is_empty() {
                ui.add_space(indent);
                ui.label(format!("{lead}  "));
            }
            for (s, kind) in spans(rest) {
                let r = match kind {
                    SpanKind::Plain => RichText::new(s),
                    SpanKind::Bold => RichText::new(s)
                        .family(egui::FontFamily::Name(super::look::SEMIBOLD.into())),
                    SpanKind::Code => RichText::new(s).monospace(),
                };
                ui.label(r);
            }
        });
    }
    if let Some(block) = code {
        code_block(ui, look, &block);
    }
}

/// A fenced block: monospace on a raised ground, as wide as the text.
fn code_block(ui: &mut Ui, look: &Look, block: &str) {
    Frame::new()
        .fill(look.raised)
        .corner_radius(6.0)
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.label(RichText::new(block.trim_end()).monospace().small());
        });
}

/// `12. rest` as (12, rest).
pub(super) fn numbered(s: &str) -> Option<(&str, &str)> {
    let digits = s.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 || digits > 3 {
        return None;
    }
    s[digits..].strip_prefix(". ").map(|r| (&s[..digits], r))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum SpanKind {
    Plain,
    Bold,
    Code,
}

/// A line cut into plain, **bold** and `code` pieces.
pub(super) fn spans(s: &str) -> Vec<(String, SpanKind)> {
    let mut out = Vec::new();
    let mut rest = s;
    while !rest.is_empty() {
        let bold = rest.find("**");
        let code = rest.find('`');
        let (at, mark, kind) = match (bold, code) {
            (Some(b), Some(c)) if c < b => (c, "`", SpanKind::Code),
            (Some(b), _) => (b, "**", SpanKind::Bold),
            (None, Some(c)) => (c, "`", SpanKind::Code),
            (None, None) => break,
        };
        let after = &rest[at + mark.len()..];
        let Some(end) = after.find(mark) else { break };
        if at > 0 {
            out.push((rest[..at].to_string(), SpanKind::Plain));
        }
        out.push((after[..end].to_string(), kind));
        rest = &after[end + mark.len()..];
    }
    if !rest.is_empty() {
        out.push((rest.to_string(), SpanKind::Plain));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_find_bold_and_code() {
        let s = spans("fit **the** view with `view.fit` now");
        assert_eq!(
            s,
            vec![
                ("fit ".into(), SpanKind::Plain),
                ("the".into(), SpanKind::Bold),
                (" view with ".into(), SpanKind::Plain),
                ("view.fit".into(), SpanKind::Code),
                (" now".into(), SpanKind::Plain),
            ]
        );
        // an open mark stays text
        assert_eq!(spans("a ** b"), vec![("a ** b".into(), SpanKind::Plain)]);
    }

    #[test]
    fn numbers_lead_lists() {
        assert_eq!(numbered("3. go"), Some(("3", "go")));
        assert_eq!(numbered("2026 was"), None);
    }
}
