# markup

Visor y editor rápido de Markdown para Windows, hecho con Rust y [Tauri](https://v2.tauri.app/).

## Estado

- [x] Abrir y ver archivos: tablas, checklists, imágenes, notas al pie y código coloreado
- [x] Editar y guardar
- [x] Abrir con doble clic (instalador)
- [ ] Mejorar el tiempo de arranque

## Atajos

| Atajo | Acción |
|:--|:--|
| `Ctrl+O` | Abrir otro archivo |
| `Ctrl+E` | Cambiar entre ver y editar |
| `Ctrl+S` | Guardar |
| `Ctrl+F` | Buscar |
| `F5` | Recargar desde el disco |

## Desarrollo

Hace falta Rust 1.95 o superior, Node y las herramientas de C++ de Visual Studio.

```powershell
npm install
npm run tauri dev
```

Para probar y crear el instalador:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri build
```

El instalador queda en `src-tauri/target/release/bundle/nsis/`.

## Abrir los `.md` con doble clic

1. Instalá Markup.
2. Hacé doble clic en un `.md`. Si Windows pregunta con qué abrirlo, elegí **Markup** y **Siempre**.
