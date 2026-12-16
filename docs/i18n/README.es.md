# CCopy

<p align="center">
  <a href="../../README.md">简体中文</a> |
  <a href="../../README.en.md">English</a> |
  <a href="./README.zh-TW.md">繁體中文</a> |
  <a href="./README.ja.md">日本語</a> |
  <a href="./README.ko.md">한국어</a> |
  <b>Español</b> |
  <a href="./README.fr.md">Français</a> |
  <a href="./README.de.md">Deutsch</a> |
  <a href="./README.ru.md">Русский</a>
</p>

Gestor ligero y rápido de historial del portapapeles desarrollado con Rust + Slint.

- Web: https://cgodx.github.io/CCopy/
- GitHub: https://github.com/CGodX/CCopy
- Gitee: https://gitee.com/ccgod/CCopy

## Funciones

- 📝 **Historial de texto** — Guarda automáticamente todo texto copiado
- 🖼️ **Vista previa de imágenes** — Miniaturas asíncronas para capturas y archivos de imagen
- 📁 **Registro de archivos** — Guarda rutas de archivos copiadas con etiquetas de tipo
- 🔍 **Búsqueda rápida** — Filtra por palabras clave dando prioridad a las notas
- 🏷️ **Categorías** — Filtra por Todo / Con nota / Texto / Imagen / Archivos
- ⌨️ **Navegación por teclado** — Control completo sin ratón
- 📦 **Persistencia SQLite** — Almacenamiento local permanente
- ⚙️ **Ajustes** — Inicio automático, atajo global, idioma, limpieza automática y sincronización
- 📌 **Protección por notas** — Pulsa `F2` para añadir notas; los elementos con nota no se borran automáticamente
- ☁️ **Sincronización WebDAV** — Sincronización multidispositivo con resolución LWW y caché ETag
- 🌐 **Internacionalización** — 9 idiomas integrados, detección automática del sistema y cambio en caliente

## Reglas de sincronización WebDAV

| Tipo | Solo notas=Sí + Img=Sí | Solo notas=Sí + Img=No | Solo notas=No + Img=Sí | Solo notas=No + Img=No |
|---|---|---|---|---|
| Texto / Archivos | Requiere nota | Requiere nota | Sincronizar todo | Sincronizar todo |
| Imágenes | Requiere nota | No sincronizar | Sincronizar todo | No sincronizar |

## Capturas

<img src="../../assets/main.png" alt="Ventana principal de CCopy" width="500" />

<img src="../../assets/settings.png" alt="Ajustes y estadísticas de CCopy" width="575" />

## Atajos

| Atajo | Acción |
|---|---|
| `Alt + V` | Abrir panel de historial (personalizable) |
| `↑` / `↓` | Mover selección arriba / abajo |
| `Alt + ←` / `Alt + →` | Cambiar categoría |
| `Enter` | Pegar elemento seleccionado |
| `F2` | Editar nota |
| `Del` | Borrar elemento |
| `Esc` | Cerrar panel |

## Compilar y ejecutar

```bash
cargo run
cargo build --release
```
