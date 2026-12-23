//! The Markdown models write, drawn simply.

use egui::{Frame, Margin, RichText, Ui};

use super::look::Look;

/// The Markdown models write, drawn simply: `#` headings, `-`/`*` and
/// numbered lists, fenced code, **bold** and `code` spans, and links to
/// web pages (`[words](https://…)` or the address alone), which open in
/// the browser.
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
                    SpanKind::Link(url) => {
                        ui.add(egui::Hyperlink::from_label_and_url(s, url).open_in_new_tab(true));
                        continue;
                    }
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
pub(super) fn code_block(ui: &mut Ui, look: &Look, block: &str) {
    Frame::new()
        .fill(look.raised)
        .corner_radius(6.0)
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.label(RichText::new(block.trim_end()).small().monospace());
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

#[derive(Clone, Debug, PartialEq)]
pub(super) enum SpanKind {
    Plain,
    Bold,
    Code,
    /// A link and the address it opens.
    Link(String),
}

/// A line cut into plain, **bold**, `code` and link pieces. Links inside
/// bold text or code stay text.
pub(super) fn spans(s: &str) -> Vec<(String, SpanKind)> {
    let mut out = Vec::new();
    for (t, kind) in marks(s) {
        if kind == SpanKind::Plain {
            links(&t, &mut out);
        } else {
            out.push((t, kind));
        }
    }
    out
}

/// Cut plain text at its links to web pages: `[words](address)` and
/// addresses written out. Only http and https addresses are links.
fn links(s: &str, out: &mut Vec<(String, SpanKind)>) {
    let mut plain = String::new();
    let mut rest = s;
    while let Some(at) = rest.find("http") {
        let (before, from) = rest.split_at(at);
        // the address ends at a space, or at the bracket that opened it
        let named = before.strip_suffix("](").and_then(|b| {
            b.rfind('[')
                .map(|i| (i, b.get(i + 1..).unwrap_or_default()))
        });
        let len = from
            .find(|c: char| {
                c.is_whitespace() || matches!(c, '<' | '>' | '"') || (named.is_some() && c == ')')
            })
            .unwrap_or(from.len());
        let mut url = &from[..len];
        if named.is_none() {
            // what closes the sentence is not part of the address
            url = url.trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '*', '\'']);
        }
        if !crate::web::is_address(url) || url.len() < 11 {
            plain.push_str(before);
            plain.push_str("http");
            rest = &from[4..];
            continue;
        }
        let closed = from[len..].starts_with(')');
        let (words, end) = match named {
            Some((i, w)) if closed && !w.is_empty() => {
                plain.push_str(&before[..i]);
                (w.to_string(), len + 1)
            }
            _ => {
                plain.push_str(before);
                (url.to_string(), url.len())
            }
        };
        if !plain.is_empty() {
            out.push((std::mem::take(&mut plain), SpanKind::Plain));
        }
        out.push((words, SpanKind::Link(url.to_string())));
        rest = &from[end..];
    }
    plain.push_str(rest);
    if !plain.is_empty() {
        out.push((plain, SpanKind::Plain));
    }
}

/// A line cut into plain, **bold** and `code` pieces.
fn marks(s: &str) -> Vec<(String, SpanKind)> {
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

    /// Invariant: a named link and a bare address open the address
    /// written, the sentence around them stays, and nothing but a web
    /// address becomes a link. Breaks when a full stop joins an address
    /// or a `file:` link becomes clickable.
    #[test]
    fn web_addresses_are_links() {
        let link = |w: &str, u: &str| (w.to_string(), SpanKind::Link(u.to_string()));
        let plain = |w: &str| (w.to_string(), SpanKind::Plain);
        assert_eq!(
            spans("See [the paper](https://a.org/p?x=1), or (https://b.org/q)."),
            vec![
                plain("See "),
                link("the paper", "https://a.org/p?x=1"),
                plain(", or ("),
                link("https://b.org/q", "https://b.org/q"),
                plain(")."),
            ]
        );
        for text in [
            "[x](file:///etc/passwd)",
            "[x](javascript:alert)",
            "http or https",
            "https://",
            "[](",
        ] {
            assert_eq!(spans(text), vec![plain(text)], "{text}");
        }
        assert_eq!(spans("ü https://ü.at/ä ü").len(), 3);
    }

    #[test]
    fn numbers_lead_lists() {
        assert_eq!(numbered("3. go"), Some(("3", "go")));
        assert_eq!(numbered("2026 was"), None);
    }
}
