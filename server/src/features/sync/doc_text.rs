//! Fetches readable body text for a document so AI summaries are based on the document itself,
//! not just its title. Riksdagen documents come as HTML from `data.riksdagen.se/dokument/<id>.html`;
//! g0v/regeringen documents use their regeringen.se page. Failures return `None` (the caller falls
//! back to the stored excerpt), so a slow or missing source never blocks enrichment.

use std::sync::LazyLock;
use std::time::Duration;

use regex::Regex;
use reqwest::Client;

use crate::db::DocumentSourceSystem;

use super::enrichment::MAX_FULL_TEXT_CHARS;

/// Headings that start the plain summary section in Swedish government documents.
const SUMMARY_MARKERS: &[&str] = &[
    "Propositionens huvudsakliga innehåll",
    "Lagrådsremissens huvudsakliga innehåll",
    "Utskottets förslag i korthet",
    "Promemorians huvudsakliga innehåll",
    "Sammanfattning",
];

static SCRIPT_STYLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)<(script|style|nav|header|footer)\b.*?</(script|style|nav|header|footer)>")
        .unwrap()
});
static BLOCK_TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)</?(p|div|br|li|h[1-6]|tr|td)\b[^>]*>").unwrap());
static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<[^>]+>").unwrap());
static NUM_ENTITY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"&#(x?)([0-9a-fA-F]+);").unwrap());
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ \t\u{a0}]+").unwrap());
static BLANK_LINES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n\s*\n+").unwrap());
static DOT_LEADERS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.{4,}").unwrap());

pub fn http_client() -> Client {
    Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent("Regeringskollen/1.0 (open data reader)")
        .build()
        .unwrap_or_default()
}

/// Where to fetch readable text for a document.
pub fn text_url(
    source_system: DocumentSourceSystem,
    external_id: &str,
    source_url: &str,
) -> Option<String> {
    match source_system {
        DocumentSourceSystem::Riksdagen
            if !external_id.is_empty() && !external_id.contains(':') =>
        {
            Some(format!(
                "https://data.riksdagen.se/dokument/{external_id}.html"
            ))
        }
        _ if source_url.starts_with("https://") => Some(source_url.to_string()),
        _ => None,
    }
}

pub async fn fetch_document_text(
    http: &Client,
    source_system: DocumentSourceSystem,
    external_id: &str,
    source_url: &str,
) -> Option<String> {
    let url = text_url(source_system, external_id, source_url)?;
    let resp = http.get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let html = resp.text().await.ok()?;
    let text = focus_on_summary(&html_to_text(&html));
    if text.chars().count() < 80 {
        None
    } else {
        Some(text)
    }
}

/// Strip markup into readable plain text with paragraph breaks.
pub fn html_to_text(html: &str) -> String {
    // regeringen.se: keep the main content area only.
    let body = html.find("<main").map_or(html, |i| &html[i..]);
    let without_blocks = SCRIPT_STYLE.replace_all(body, " ");
    let with_breaks = BLOCK_TAG.replace_all(&without_blocks, "\n");
    let stripped = TAG.replace_all(&with_breaks, " ");
    let decoded = decode_entities(&stripped);
    let no_leaders = DOT_LEADERS.replace_all(&decoded, " ");
    let spaced = SPACES.replace_all(&no_leaders, " ");
    let lines: Vec<&str> = spaced.lines().map(str::trim).collect();
    BLANK_LINES
        .replace_all(&lines.join("\n"), "\n\n")
        .trim()
        .to_string()
}

fn decode_entities(text: &str) -> String {
    let numeric = NUM_ENTITY.replace_all(text, |c: &regex::Captures| {
        let radix = if c[1].is_empty() { 10 } else { 16 };
        u32::from_str_radix(&c[2], radix)
            .ok()
            .and_then(char::from_u32)
            .map(String::from)
            .unwrap_or_default()
    });
    numeric
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&ndash;", "–")
        .replace("&mdash;", "—")
        .replace("&shy;", "")
}

/// Long reports open with a title page and a table of contents. Keep a short opening for context,
/// then jump to the first summary heading that is followed by real prose (not a ToC line).
pub fn focus_on_summary(text: &str) -> String {
    let opening: String = text.chars().take(1_200).collect();
    for marker in SUMMARY_MARKERS {
        let mut from = 0;
        while let Some(rel) = text[from..].find(marker) {
            let at = from + rel;
            let after: String = text[at..].chars().take(700).collect();
            if after.matches(". ").count() >= 3 {
                let rest: String = text[at..]
                    .chars()
                    .take(MAX_FULL_TEXT_CHARS.saturating_sub(1_300))
                    .collect();
                return if at <= opening.len() {
                    rest
                } else {
                    format!("{opening}\n…\n{rest}")
                };
            }
            from = at + marker.len();
        }
    }
    text.chars().take(MAX_FULL_TEXT_CHARS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_html_and_decodes_entities() {
        let html = "<html><script>x()</script><main><h1>R&#xE4;tt till ers&auml;ttning</h1><p>F&ouml;rsta&nbsp;stycket.</p></main>";
        let text = html_to_text(html);
        assert!(text.starts_with("Rätt till ers"));
        assert!(text.contains("stycket."));
        assert!(!text.contains("x()"));
    }

    #[test]
    fn skips_table_of_contents_and_finds_real_summary() {
        let toc = "Innehåll\nSammanfattning 13\nFörfattningsförslag 19\n";
        let prose = "Sammanfattning\nUtredningen föreslår en ny lag. Den gäller kärnkraft. Ägare får ersättning. Staten betalar.";
        let text = format!(
            "SOU 2026:67 Titelblad\n{toc}\n{}\n{prose}",
            "x ".repeat(1_000)
        );
        let focused = focus_on_summary(&text);
        assert!(focused.contains("Utredningen föreslår en ny lag."));
        assert!(focused.starts_with("SOU 2026:67"));
    }

    #[test]
    fn picks_riksdagen_html_or_source_page() {
        assert_eq!(
            text_url(
                DocumentSourceSystem::Riksdagen,
                "HEB367",
                "https://data.riksdagen.se/dokument/HEB367.html"
            )
            .as_deref(),
            Some("https://data.riksdagen.se/dokument/HEB367.html")
        );
        assert_eq!(
            text_url(
                DocumentSourceSystem::G0v,
                "g0v:/x",
                "https://www.regeringen.se/x/"
            )
            .as_deref(),
            Some("https://www.regeringen.se/x/")
        );
    }
}
