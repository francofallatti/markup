use std::{
    fs, io,
    path::{Component, Path, PathBuf},
    time::UNIX_EPOCH,
};

use percent_encoding::percent_decode_str;
use serde::{Deserialize, Serialize, Serializer};

use crate::markdown;

pub const EXTENSIONS: &[&str] = &["md", "markdown", "mdown", "mkd"];

#[derive(Debug, thiserror::Error)]
pub enum DocumentError {
    #[error("No se pudo abrir {}: {source}", path.display())]
    Read { path: PathBuf, source: io::Error },
    #[error("No se pudo guardar {}: {source}", path.display())]
    Write { path: PathBuf, source: io::Error },
    #[error("{} no está guardado en UTF-8. Volvé a guardarlo con esa codificación.", .0.display())]
    NotUtf8(PathBuf),
    #[error("Este link no se puede abrir desde Markup: {0}")]
    UnsupportedLink(String),
}

impl Serialize for DocumentError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

const BOM: char = '\u{feff}';

/// Lo que el editor no muestra pero hay que conservar al guardar.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Format {
    bom: bool,
    crlf: bool,
}

impl Format {
    fn detect(text: &str) -> Self {
        Self {
            bom: text.starts_with(BOM),
            crlf: text.contains("\r\n"),
        }
    }

    fn apply(self, source: &str) -> String {
        let body = if self.crlf {
            source.replace('\n', "\r\n")
        } else {
            source.to_owned()
        };
        if self.bom {
            format!("{BOM}{body}")
        } else {
            body
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Document {
    path: PathBuf,
    name: String,
    folder: String,
    /// Texto sin BOM y con saltos `\n`; `format` guarda cómo estaba en disco.
    source: String,
    format: Format,
    version: String,
    html: String,
}

impl Document {
    /// `allow_image` recibe cada imagen local y decide si la ventana puede leerla.
    pub fn load(
        path: &Path,
        allow_image: impl Fn(&Path) -> bool + Send + Sync + 'static,
    ) -> Result<Self, DocumentError> {
        let read_error = |source| DocumentError::Read {
            path: path.to_owned(),
            source,
        };
        let path = std::path::absolute(path).map_err(read_error)?;
        // La versión va antes que el contenido: si alguien escribe en el medio,
        // al guardar se detecta el cambio en lugar de pisarlo.
        let version = version(&path).map_err(read_error)?;
        let bytes = fs::read(&path).map_err(read_error)?;
        let text = String::from_utf8(bytes).map_err(|_| DocumentError::NotUtf8(path.clone()))?;
        let format = Format::detect(&text);
        let source = text
            .strip_prefix(BOM)
            .unwrap_or(&text)
            .replace("\r\n", "\n")
            .replace('\r', "\n");

        Ok(Self {
            name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            folder: path.parent().unwrap_or(&path).display().to_string(),
            html: render(&path, &source, allow_image),
            source,
            format,
            version,
            path,
        })
    }
}

/// Convierte el texto de un documento, guardado o no, resolviendo sus imágenes.
pub fn render(
    path: &Path,
    source: &str,
    allow_image: impl Fn(&Path) -> bool + Send + Sync + 'static,
) -> String {
    let folder = path.parent().unwrap_or(path).to_owned();
    markdown::to_html(source, move |src| {
        resolve_relative(&folder, src).filter(|image| is_image(image) && allow_image(image))
    })
}

/// Guarda el texto y devuelve la nueva versión del archivo.
///
/// Devuelve `None`, sin escribir, si el archivo ya no está en la versión `expected`.
/// Con `expected: None` lo pisa siempre. Si el archivo fue borrado, lo vuelve a crear.
pub fn save(
    path: &Path,
    source: &str,
    format: Format,
    expected: Option<&str>,
) -> Result<Option<String>, DocumentError> {
    let write_error = |source| DocumentError::Write {
        path: path.to_owned(),
        source,
    };
    if let Some(expected) = expected {
        match version(path) {
            Ok(current) if current != expected => return Ok(None),
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                return Err(write_error(error));
            }
            _ => {}
        }
    }
    fs::write(path, format.apply(source)).map_err(write_error)?;
    version(path).map(Some).map_err(write_error)
}

/// Identifica el estado del archivo en disco por su fecha de modificación y tamaño.
fn version(path: &Path) -> io::Result<String> {
    let metadata = fs::metadata(path)?;
    let modified = metadata
        .modified()?
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    Ok(format!("{}-{}", modified.as_nanos(), metadata.len()))
}

#[derive(Debug, PartialEq)]
pub enum LinkTarget {
    External,
    Markdown(PathBuf),
}

/// Decide a dónde lleva un link. Nunca devuelve ejecutables ni otros archivos locales.
pub fn resolve_link(from: &Path, href: &str) -> Result<LinkTarget, DocumentError> {
    let scheme = href.split_once(':').map(|(scheme, _)| scheme);
    if scheme.is_some_and(|scheme| {
        ["http", "https", "mailto"]
            .iter()
            .any(|allowed| scheme.eq_ignore_ascii_case(allowed))
    }) {
        return Ok(LinkTarget::External);
    }
    from.parent()
        .and_then(|folder| resolve_relative(folder, href))
        .filter(|path| has_extension(path, EXTENSIONS))
        .map(LinkTarget::Markdown)
        .ok_or_else(|| DocumentError::UnsupportedLink(href.to_owned()))
}

/// Resuelve una URL relativa contra una carpeta.
///
/// Rechaza rutas absolutas y de red: con solo mostrar `\\servidor\foto.png`,
/// Windows le enviaría las credenciales del usuario a ese servidor.
fn resolve_relative(folder: &Path, url: &str) -> Option<PathBuf> {
    let url = url.split(['?', '#']).next()?;
    let decoded = percent_decode_str(url).decode_utf8().ok()?;
    let relative = Path::new(decoded.as_ref());
    let is_relative = relative.components().all(|component| {
        matches!(
            component,
            Component::Normal(_) | Component::CurDir | Component::ParentDir
        )
    });
    // Un ":" delata otro esquema (`file:`) o un flujo alternativo de NTFS.
    if decoded.is_empty() || decoded.contains(':') || !is_relative {
        return None;
    }
    std::path::absolute(folder.join(relative)).ok()
}

fn is_image(path: &Path) -> bool {
    has_extension(
        path,
        &[
            "png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "ico", "avif",
        ],
    )
}

fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extensions
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        })
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "un panic es la falla del test")]
mod tests {
    use super::*;

    fn write(folder: &Path, name: &str, content: &[u8]) -> PathBuf {
        let path = folder.join(name);
        fs::write(&path, content).unwrap();
        path
    }

    #[test]
    fn load_should_strip_bom_and_read_accents() {
        let folder = tempfile::tempdir().unwrap();
        let path = write(folder.path(), "ñandú.md", "\u{feff}# Canción".as_bytes());
        let document = Document::load(&path, |_| true).unwrap();
        assert_eq!(document.name, "ñandú.md");
        assert!(document.html.contains("<h1"), "{}", document.html);
        assert!(document.html.contains("Canción"));
    }

    #[test]
    fn load_should_reject_text_that_is_not_utf8() {
        let folder = tempfile::tempdir().unwrap();
        let path = write(folder.path(), "latin1.md", b"canci\xf3n");
        let error = Document::load(&path, |_| true).unwrap_err();
        assert!(matches!(error, DocumentError::NotUtf8(_)));
    }

    #[test]
    fn save_should_keep_bom_and_windows_line_endings() {
        let folder = tempfile::tempdir().unwrap();
        let path = write(folder.path(), "a.md", "\u{feff}uno\r\ndos\r\n".as_bytes());
        let document = Document::load(&path, |_| true).unwrap();
        assert_eq!(document.source, "uno\ndos\n");
        let edited = format!("{}tres\n", document.source);
        save(&path, &edited, document.format, Some(&document.version)).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "\u{feff}uno\r\ndos\r\ntres\r\n"
        );
    }

    #[test]
    fn save_should_not_overwrite_changes_from_another_program() {
        let folder = tempfile::tempdir().unwrap();
        let path = write(folder.path(), "a.md", b"original");
        let document = Document::load(&path, |_| true).unwrap();
        write(folder.path(), "a.md", b"cambio externo");
        let saved = save(&path, "mio", document.format, Some(&document.version)).unwrap();
        assert_eq!(saved, None);
        assert_eq!(fs::read(&path).unwrap(), b"cambio externo");
    }

    #[test]
    fn save_should_overwrite_when_forced() {
        let folder = tempfile::tempdir().unwrap();
        let path = write(folder.path(), "a.md", b"original");
        let format = Format::detect("");
        assert!(save(&path, "mio", format, None).unwrap().is_some());
        assert_eq!(fs::read(&path).unwrap(), b"mio");
    }

    #[test]
    fn save_should_return_the_version_for_the_next_save() {
        let folder = tempfile::tempdir().unwrap();
        let path = write(folder.path(), "a.md", b"original");
        let document = Document::load(&path, |_| true).unwrap();
        let first = save(&path, "uno", document.format, Some(&document.version)).unwrap();
        let second = save(&path, "dos", document.format, first.as_deref()).unwrap();
        assert!(first.is_some() && second.is_some());
    }

    #[test]
    fn save_should_recreate_a_deleted_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = write(folder.path(), "a.md", b"original");
        let document = Document::load(&path, |_| true).unwrap();
        fs::remove_file(&path).unwrap();
        save(&path, "mio", document.format, Some(&document.version)).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"mio");
    }

    #[test]
    fn load_should_name_the_missing_file() {
        let error = Document::load(Path::new("no-existe.md"), |_| true).unwrap_err();
        assert!(error.to_string().contains("no-existe.md"));
    }

    #[test]
    fn resolve_relative_should_decode_and_normalize() {
        let folder = tempfile::tempdir().unwrap();
        let resolved = resolve_relative(folder.path(), "img/mi%20foto.png?raw=true").unwrap();
        assert_eq!(resolved, folder.path().join("img").join("mi foto.png"));
    }

    #[cfg(windows)]
    #[test]
    fn resolve_relative_should_reject_absolute_and_network_paths() {
        for url in [
            r"\\servidor\foto.png",
            "//servidor/foto.png",
            "%5C%5Cservidor%5Cfoto.png",
            r"C:\foto.png",
            "C:foto.png",
            "/foto.png",
            "",
        ] {
            assert_eq!(resolve_relative(Path::new(r"C:\docs"), url), None, "{url}");
        }
    }

    #[test]
    fn resolve_link_should_send_web_links_to_the_browser() {
        for href in ["https://example.com", "HTTP://example.com", "mailto:a@b.c"] {
            let target = resolve_link(Path::new("a.md"), href).unwrap();
            assert_eq!(target, LinkTarget::External, "{href}");
        }
    }

    #[test]
    fn resolve_link_should_open_sibling_markdown() {
        let folder = tempfile::tempdir().unwrap();
        let target = resolve_link(&folder.path().join("a.md"), "b.md#uso").unwrap();
        assert_eq!(target, LinkTarget::Markdown(folder.path().join("b.md")));
    }

    #[test]
    fn resolve_link_should_reject_programs_and_other_schemes() {
        for href in ["virus.exe", "file:///C:/a.md", "javascript:alert(1)"] {
            assert!(resolve_link(Path::new("a.md"), href).is_err(), "{href}");
        }
    }
}
