use std::{borrow::Cow, path::PathBuf};

use ammonia::Builder;
use comrak::{Options, markdown_to_html};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

/// Convierte Markdown (sabor GitHub) a HTML sanitizado.
///
/// `resolve_image` traduce el `src` de una imagen local a su ruta, o la descarta con `None`.
pub fn to_html(
    source: &str,
    resolve_image: impl Fn(&str) -> Option<PathBuf> + Send + Sync + 'static,
) -> String {
    sanitize(&markdown_to_html(source, &options()), resolve_image)
}

fn options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.strikethrough = true;
    options.extension.table = true;
    options.extension.autolink = true;
    options.extension.tasklist = true;
    options.extension.footnotes = true;
    options.extension.alerts = true;
    options.extension.header_id_prefix = Some(String::new());
    options.extension.front_matter_delimiter = Some("---".to_owned());
    // Los README usan HTML crudo. Es seguro porque `sanitize` corre siempre después.
    options.render.r#unsafe = true;
    options
}

fn sanitize(
    html: &str,
    resolve_image: impl Fn(&str) -> Option<PathBuf> + Send + Sync + 'static,
) -> String {
    Builder::default()
        .add_generic_attributes(["align", "class", "id"])
        .add_tags(["input", "section"])
        .add_tag_attributes("input", ["checked"])
        .set_tag_attribute_value("input", "type", "checkbox")
        .set_tag_attribute_value("input", "disabled", "")
        .add_url_schemes(["data"])
        .attribute_filter(move |tag, attribute, value| match (tag, attribute) {
            ("img", "src") if is_remote_or_embedded(value) => Some(Cow::Borrowed(value)),
            ("img", "src") => resolve_image(value).map(|path| Cow::Owned(asset_url(&path))),
            _ => Some(Cow::Borrowed(value)),
        })
        .clean(html)
        .to_string()
}

fn is_remote_or_embedded(src: &str) -> bool {
    ["https://", "http://", "data:image/"].iter().any(|prefix| {
        src.get(..prefix.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
    })
}

/// Equivale a `convertFileSrc` de `@tauri-apps/api`.
fn asset_url(path: &std::path::Path) -> String {
    let path = path.to_string_lossy();
    let encoded = utf8_percent_encode(&path, NON_ALPHANUMERIC);
    if cfg!(windows) {
        format!("http://asset.localhost/{encoded}")
    } else {
        format!("asset://localhost/{encoded}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(source: &str) -> String {
        to_html(source, |src| Some(PathBuf::from(src)))
    }

    #[test]
    fn to_html_should_render_tables_with_alignment() {
        let html = render("| a | b |\n|---|--:|\n| 1 | 2 |");
        assert!(html.contains("<table>"), "{html}");
        assert!(html.contains(r#"align="right""#), "{html}");
    }

    #[test]
    fn to_html_should_render_disabled_checkboxes() {
        let html = render("- [x] listo\n- [ ] falta");
        assert_eq!(html.matches(r#"type="checkbox""#).count(), 2, "{html}");
        assert_eq!(html.matches("disabled").count(), 2, "{html}");
        assert_eq!(html.matches("checked").count(), 1, "{html}");
    }

    #[test]
    fn to_html_should_keep_code_language_and_heading_id() {
        let html = render("## Cómo usar\n\n```rust\nfn main() {}\n```");
        assert!(html.contains("language-rust"), "{html}");
        assert!(html.contains(r#"id="cómo-usar""#), "{html}");
    }

    #[test]
    fn to_html_should_hide_front_matter() {
        assert!(!render("---\ntitle: secreto\n---\n\n# Hola").contains("secreto"));
    }

    #[test]
    fn to_html_should_remove_active_content() {
        let html = render(concat!(
            "<script>alert(1)</script>\n\n",
            "<img src=x onerror=alert(2)>\n\n",
            "<iframe src=\"https://example.com\"></iframe>\n\n",
            "[link](javascript:alert(3))\n\n",
            "<p style=\"position:fixed\">texto</p>",
        ));
        for forbidden in ["script", "onerror", "iframe", "alert", "style"] {
            assert!(!html.contains(forbidden), "{forbidden}: {html}");
        }
    }

    #[test]
    fn to_html_should_point_local_images_to_the_asset_protocol() {
        let html = render("![foto](foto.png)");
        assert!(
            html.contains("asset.localhost/foto%2Epng") || html.contains("asset://"),
            "{html}"
        );
    }

    #[test]
    fn to_html_should_drop_images_the_resolver_rejects() {
        let html = to_html(r"<img src='\\servidor\a.png' alt='foto'>", |_| None);
        assert!(!html.contains("servidor"), "{html}");
    }

    #[test]
    fn to_html_should_keep_remote_images() {
        let html = render("![insignia](https://example.com/a.svg)");
        assert!(html.contains("https://example.com/a.svg"), "{html}");
    }
}
