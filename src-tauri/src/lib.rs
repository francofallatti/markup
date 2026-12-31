mod document;
mod markdown;

use std::path::{Path, PathBuf};

use document::{Document, DocumentError, Format, LinkTarget};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

/// Lee y convierte un archivo, habilitando en la ventana solo las imágenes que usa.
fn load(app: &AppHandle, path: &Path) -> Result<Document, DocumentError> {
    Document::load(path, allow_image(app))
}

fn allow_image(app: &AppHandle) -> impl Fn(&Path) -> bool + Send + Sync + 'static {
    let scope = app.asset_protocol_scope();
    move |image| scope.allow_file(image).is_ok()
}

/// Convierte lo que hay en el editor, sin guardarlo.
#[tauri::command(async)]
fn render_document(app: AppHandle, path: PathBuf, source: String) -> String {
    document::render(&path, &source, allow_image(&app))
}

/// Devuelve la nueva versión, o `null` si otro programa cambió el archivo.
#[tauri::command(async)]
fn save_document(
    path: PathBuf,
    source: String,
    format: Format,
    expected: Option<String>,
) -> Result<Option<String>, DocumentError> {
    document::save(&path, &source, format, expected.as_deref())
}

/// El archivo con el que Windows abrió la app, si hubo uno.
#[tauri::command(async)]
fn initial_document(app: AppHandle) -> Result<Option<Document>, DocumentError> {
    std::env::args_os()
        .nth(1)
        .map(|path| load(&app, Path::new(&path)))
        .transpose()
}

#[tauri::command(async)]
fn open_document(app: AppHandle, path: PathBuf) -> Result<Document, DocumentError> {
    load(&app, &path)
}

#[tauri::command(async)]
fn pick_document(app: AppHandle) -> Result<Option<Document>, DocumentError> {
    app.dialog()
        .file()
        .add_filter("Markdown", document::EXTENSIONS)
        .blocking_pick_file()
        .and_then(|file| file.into_path().ok())
        .map(|path| load(&app, &path))
        .transpose()
}

/// Abre un link del documento: las webs van al navegador, los Markdown a esta ventana.
#[tauri::command(async)]
fn follow_link(
    app: AppHandle,
    from: PathBuf,
    href: String,
) -> Result<Option<Document>, DocumentError> {
    match document::resolve_link(&from, &href)? {
        LinkTarget::External => {
            app.opener()
                .open_url(&href, None::<&str>)
                .map_err(|_| DocumentError::UnsupportedLink(href))?;
            Ok(None)
        }
        LinkTarget::Markdown(path) => load(&app, &path).map(Some),
    }
}

pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            initial_document,
            open_document,
            pick_document,
            follow_link,
            render_document,
            save_document
        ])
        .run(tauri::generate_context!())
}
