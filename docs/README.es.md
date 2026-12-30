[English](../README.md) | [Русский](README.ru.md) | [Deutsch](README.de.md) | [Français](README.fr.md) | [Español](README.es.md) | [中文](README.zh.md)

# Slovotok (`Словоток`)

<p align="left">
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest"><img src="https://img.shields.io/github/v/release/andrej-gorochko/slovotok?style=flat-square&color=0A815E&logo=github" alt="Latest release" /></a>
  <a href="https://github.com/andrej-gorochko/slovotok/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/andrej-gorochko/slovotok/ci.yml?branch=main&style=flat-square&logo=githubactions&label=CI" alt="CI status" /></a>
  <a href="../LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--or--later-0A815E?style=flat-square" alt="License GPL-3.0-or-later" /></a>
  <img src="https://img.shields.io/badge/Voz-75%20idiomas-10B981?style=flat-square" alt="75 speech languages" />
  <img src="https://img.shields.io/badge/Interfaz-7%20idiomas-3B82F6?style=flat-square" alt="7 UI languages" />
</p>

Aplicación de dictado por voz y transcripción de audio sin conexión para **Windows 10/11 x64** y **Linux x86_64**, escrita en **Rust** puro (`Win32 / Direct2D / WASAPI / WinHTTP` en Windows; `GTK 4 / ksni / x11rb / ALSA / PulseAudio / PipeWire` en Linux), basada en **[tinyasr v10](https://github.com/dkaraush/tinyasr)** (`commit 39021c5372df3d311c9968583c60331e03ab097b`).

Fork de [sefga/dictor-tinyasr](https://github.com/sefga/dictor-tinyasr) (`v0.3.2`, commit `38d9f6d`), distribuido bajo licencia **GPL-3.0-or-later**.

- Repositorio: https://github.com/andrej-gorochko/slovotok
- Última versión (`slovotok.exe`, `slovotok-linux-x86_64.tar.gz`, `SHA256SUMS.txt`, licencias): https://github.com/andrej-gorochko/slovotok/releases/latest
- Registro de cambios: [CHANGELOG.md](../CHANGELOG.md)

<p align="center">
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok.exe"><img src="https://img.shields.io/badge/Descargar%20para%20Windows%20x64-slovotok.exe-0078D4?style=for-the-badge&logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCIgZmlsbD0id2hpdGUiPjxwYXRoIGQ9Ik0wIDMuNDQ5TDkuNzUgMi4xdjkuNDUxSDBtMTAuOTQ5LTkuNjAyTDI0IDB2MTEuNEgxMC45NDlNMCAxMi42aDkuNzV2OS40NTFMMCAyMC42OTlNMTAuOTQ5IDEyLjZIMjRWMjRsLTEyLjktMS44MDEiLz48L3N2Zz4%3D" alt="Descargar Slovotok para Windows x64" height="36" /></a>
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok-linux-x86_64.tar.gz"><img src="https://img.shields.io/badge/Descargar%20para%20Linux%20x86__64-.tar.gz-E95420?style=for-the-badge&logo=linux&logoColor=white" alt="Descargar Slovotok para Linux x86_64" height="36" /></a>
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest"><img src="https://img.shields.io/github/v/release/andrej-gorochko/slovotok?style=for-the-badge&label=Todas%20las%20versiones&color=0A815E&logo=github&logoColor=white" alt="Todas las versiones en GitHub" height="36" /></a>
</p>

<p align="center">
  <img src="assets/screenshot-en.png" alt="Configuración de Slovotok — pestaña Dictado" width="49%" />
  <img src="assets/screenshot-languages.png" alt="Configuración de Slovotok — pestaña Idiomas (75 idiomas)" width="49%" />
</p>

## Características

1. **Dictado por voz global en cualquier ventana** — modos **Híbrido**, **Push-to-Talk (mantener)** y **Alternar (Toggle / manos libres)**, botones clicables **Finalizar (`■`) / Cancelar (`✕`)** en el overlay sin perder el foco y **atajos de ratón (`Mouse3` / `Mouse4` / `Mouse5`)**.
2. **Pegado por portapapeles y escritura en vivo + `tinypar`** — pegado seguro con restauración automática del portapapeles o **escritura incremental en vivo (`LiveTyper`)** directamente en la ventana activa (con protección ante cambios de foco y teclas modificadoras pulsadas), además de puntuación y párrafos automáticos (`tinypar`).
3. **Detección automática del idioma hablado (`tinylid`)** — modelo neuronal integrado (~3,9 MB) combinado con Silero VAD y umbrales de confianza calibrados. Muestra la insignia del idioma activo (`RU`, `EN`, `UK`, …) en la cápsula flotante.
4. **75 idiomas de voz (38 paquetes de Hugging Face)** — el paquete base `en-ru-uk`, `Silero VAD`, `tinylid` y `tinypar` se integran al compilar. Los otros 37 paquetes se descargan bajo demanda con progreso, cancelación, verificación gzip y carga en flujo `Models::load_file`.
5. **7 idiomas de interfaz** — detección automática de la configuración regional del sistema (`Auto`) y cambio instantáneo sin reiniciar entre **ruso**, **inglés**, **ucraniano**, **alemán**, **francés**, **español** y **chino simplificado**.
6. **Diccionario personalizado y posprocesamiento** — **Context Biasing** neuronal (`set_context_phrases`, hasta 32 términos activos con intensidad configurable) y reemplazos deterministas (`origen => destino`) con límites de palabra Unicode.
7. **Transcripción de archivos de audio e historial** — decodificación en flujo de WAV / MP3 / M4A / OGG / Opus / FLAC / AAC / MKV mediante `tinyasr::Transcription` (~2–3 MiB de RAM de audio), exportación a `.txt` y subtítulos `.srt`, e historial de hasta **50 dictados**.

> La comprobación automática y el autorreemplazo desde el repositorio original `sefga/dictor-tinyasr` están desactivados (`auto_check_updates: false`) para evitar que este fork se sobrescriba con el binario original `dictor.exe`.

## Plataformas y descargas

Descarga la última versión desde [GitHub Releases](https://github.com/andrej-gorochko/slovotok/releases/latest):

| Plataforma | Archivo | Contenido |
| --- | --- | --- |
| **Windows 10/11 x64** | [`slovotok.exe`](https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok.exe) | Ejecutable portátil único (CRT estático) |
| **Linux x86_64** | [`slovotok-linux-x86_64.tar.gz`](https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok-linux-x86_64.tar.gz) | `slovotok`, `slovotok.desktop`, `LICENSE`, `NOTICE`, `THIRD_PARTY_LICENSES.md` |
| **Sumas de verificación** | [`SHA256SUMS.txt`](https://github.com/andrej-gorochko/slovotok/releases/latest/download/SHA256SUMS.txt) | Resúmenes SHA-256 para comprobar la integridad de los binarios |

## Requisitos de Linux y notas de Wayland / X11

Bibliotecas básicas en tiempo de ejecución: `libgtk-4-1` y `libasound2` (además de `curl` y `sha256sum` para descargas opcionales de paquetes de idioma, `xdg-open` para abrir carpetas/enlaces y `pw-play` / `paplay` / `aplay` para avisos sonoros).

- **Wayland:** instala `wl-clipboard` (`wl-copy` / `wl-paste`) y `wtype` (o `ydotool`) para el pegado automático y la escritura en vivo. Como Wayland restringe los ganchos globales de teclado, asigna atajos en tu compositor a:
  - `slovotok --toggle` — iniciar/detener dictado
  - `slovotok --cancel` — cancelar el dictado actual
- **X11:** instala `xclip` (o `xsel`) y `xdotool`. El sondeo global de atajos mediante `x11rb` funciona automáticamente en X11 (y en sesiones con XWayland).

### Opciones CLI (Linux / Unix)

| Opción | Descripción |
| --- | --- |
| `--toggle` | Alternar el dictado en la instancia en ejecución |
| `--cancel` | Cancelar el dictado activo en la instancia en ejecución |
| `--settings` | Abrir la ventana de configuración de la instancia en ejecución |
| `--help`, `-h` | Mostrar ayuda de uso |
| `--version`, `-V` | Mostrar información de versión |

## Directorios de datos e inicio automático

- **Windows:** `%APPDATA%\Slovotok\` (`config.json`, `dictionary.json`, `history.json`, `models\`, `recordings\`, `app.log`)
- **Linux:** `~/.local/share/Slovotok/` (o `$XDG_DATA_HOME/Slovotok/`)
  - **Inicio automático en Linux:** `~/.config/autostart/slovotok.desktop` (o `$XDG_CONFIG_HOME/autostart/slovotok.desktop`)

## Compilar desde el código fuente

Los pesos comprimidos `.gz` de los modelos no se guardan en git: los scripts de descarga los obtienen y verifican la cabecera gzip antes de compilar.

### Windows (MSVC)

Requisitos: Rust (toolchain MSVC) y Visual Studio Build Tools.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\fetch-models.ps1
cargo test --all-targets --locked
cargo build --release --locked
```

Binario generado: `target\release\slovotok.exe`.

### Linux (`x86_64`)

Instala primero los paquetes de desarrollo:

- **Debian / Ubuntu:**
  ```bash
  sudo apt install pkg-config libasound2-dev libgtk-4-dev libglib2.0-dev
  ```
- **Fedora:**
  ```bash
  sudo dnf install pkg-config alsa-lib-devel gtk4-devel glib2-devel
  ```
- **Arch Linux:**
  ```bash
  sudo pacman -S pkgconf alsa-lib gtk4 glib2
  ```

Después descarga los modelos, ejecuta las pruebas y compila:

```bash
bash scripts/fetch-models.sh
cargo test --all-targets --locked
cargo build --release --locked
```

Binario generado: `target/release/slovotok`.

## Privacidad y procesamiento local

- El reconocimiento de voz, VAD, identificación de idioma y formato de párrafos se ejecutan **100 % en local en la CPU**.
- El audio del micrófono, el historial de dictados y el diccionario **nunca salen de tu equipo**; **cero telemetría**.
- Las solicitudes de red se realizan **solo por acción explícita del usuario** al descargar paquetes de idiomas adicionales desde `huggingface.co` (`TelegramMessenger/TinyASR`) o el espejo de respaldo `raw.githubusercontent.com` (`dkaraush/tinyasr`).
- La comprobación automática de actualizaciones de `sefga/dictor-tinyasr` está desactivada (`auto_check_updates: false`).

## Licencia, atribución y marcas comerciales

Este proyecto está licenciado bajo [GPL-3.0-or-later](../LICENSE). La lista completa de componentes y los textos íntegros de las licencias están disponibles en [NOTICE](../NOTICE) y [THIRD_PARTY_LICENSES.md](../THIRD_PARTY_LICENSES.md).

- Motor y modelos: [dkaraush/tinyasr](https://github.com/dkaraush/tinyasr) / [TelegramMessenger/TinyASR](https://huggingface.co/TelegramMessenger/TinyASR) (`GPL-3.0-or-later`). Los modelos están entrenados principalmente con [YODAS v3](https://huggingface.co/datasets/espnet/yodas3) (`CC BY 3.0`).
- Base de la aplicación de escritorio: [sefga/dictor-tinyasr](https://github.com/sefga/dictor-tinyasr) (`GPL-3.0-or-later`).
- Detección de actividad de voz: [Silero VAD](https://github.com/snakers4/silero-vad) (`MIT`).
- Decodificadores de audio: `Symphonia` y `symphonia-opus` (`MPL-2.0`, combinados según la sección 3.3 de MPL-2.0).
- Bibliotecas Linux: `gtk4-rs` (`MIT`) enlazado dinámicamente con `GTK 4` (`LGPL-2.1+`), `ksni` (`Unlicense`) y `x11rb` (`MIT` / `Apache-2.0`).

**Aviso de marcas comerciales:** Slovotok (`Словоток`) es un proyecto independiente de código abierto y **NO** está afiliado, respaldado ni patrocinado por Telegram Messenger Inc. ni por OpenAI. Todas las marcas pertenecen a sus respectivos propietarios.
