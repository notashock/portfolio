//! Turns the assistant's Markdown into HTML that is safe to put on the page.
//! The text comes from a language model, so none of its own HTML is trusted.

use pulldown_cmark::{CowStr, Event, Parser, Tag, TagEnd, html};

pub fn to_html(markdown: &str) -> String {
    let events = Parser::new(markdown).filter_map(|event| match event {
        // Show raw HTML as text instead of running it.
        Event::Html(s) | Event::InlineHtml(s) => Some(Event::Text(s)),
        // Images would load from any address the text names. The alt text stays.
        Event::Start(Tag::Image { .. }) | Event::End(TagEnd::Image) => None,
        Event::Start(Tag::Link { dest_url, .. }) => Some(Event::InlineHtml(open_link(&dest_url))),
        Event::End(TagEnd::Link) => Some(Event::InlineHtml("</a>".into())),
        other => Some(other),
    });
    let mut out = String::new();
    html::push_html(&mut out, events);
    out
}

fn open_link(url: &str) -> CowStr<'static> {
    let lower = url.trim().to_ascii_lowercase();
    if !["https://", "http://", "mailto:"].iter().any(|s| lower.starts_with(s)) {
        return "<a>".into();
    }
    let url = url.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;").replace('>', "&gt;");
    format!(r#"<a href="{url}" target="_blank" rel="noopener noreferrer">"#).into()
}

#[cfg(test)]
mod tests {
    use super::to_html;

    #[test]
    fn renders_markdown() {
        assert_eq!(to_html("**hi**"), "<p><strong>hi</strong></p>\n");
        assert!(to_html("[a](https://a.dev?x=1&y=2)").contains(r#"<a href="https://a.dev?x=1&amp;y=2""#));
    }

    #[test]
    fn never_lets_html_or_scripts_through() {
        for bad in [
            "<script>alert(1)</script>",
            "x <img src=x onerror=alert(1)>",
            "[x](javascript:alert(1))",
            "[x](JaVaScRiPt:alert(1))",
            "![x](https://evil.test/p.png)",
            "[x](<https://a.dev/\"onclick=\"alert(1)>)",
        ] {
            let html = to_html(bad);
            for tag in ["<script", "<img", "href=\"java", "\"onclick"] {
                assert!(!html.to_lowercase().contains(tag), "{bad} gave {html}");
            }
        }
    }
}
