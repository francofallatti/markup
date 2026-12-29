# markup

Visor rápido de Markdown para Windows, hecho con Rust y [Tauri](https://v2.tauri.app/).

## Estado

- [x] Abrir y ver archivos: tablas, checklists, imágenes, notas al pie y código coloreado
- [ ] Editar y guardar
- [ ] Abrir con doble clic (instalador)
- [ ] Mejorar el tiempo de arranque

## Desarrollo

Hace falta Rust 1.95 o superior, Node y las herramientas de C++ de Visual Studio.

```powershell
npm install
npm run tauri dev
```

Para probar y compilar:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri build -- --no-bundle
```

El ejecutable queda en `src-tauri/target/release/markup.exe`.
