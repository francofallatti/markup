mod document;
mod markdown;

use std::path::{Path, PathBuf};

use document::{Document, DocumentError, LinkTarget};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

/// Lee y convierte un archivo, habilitando en la ventana solo las imágenes que usa.
fn load(app: &AppHandle, path: &Path) -> Result<Document, DocumentError> {
    let scope = app.asset_protocol_scope();
    Document::load(path, move |image| scope.allow_file(image).is_ok())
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
            follow_link
        ])
        .run(tauri::generate_context!())
}
