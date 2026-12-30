[English](../README.md) | [Русский](README.ru.md) | [Deutsch](README.de.md) | [Français](README.fr.md) | [Español](README.es.md) | [中文](README.zh.md)

# Slovotok (`Словоток`)

<p align="left">
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest"><img src="https://img.shields.io/github/v/release/andrej-gorochko/slovotok?style=flat-square&color=0A815E&logo=github" alt="Latest release" /></a>
  <a href="https://github.com/andrej-gorochko/slovotok/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/andrej-gorochko/slovotok/ci.yml?branch=main&style=flat-square&logo=githubactions&label=CI" alt="CI status" /></a>
  <a href="../LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--or--later-0A815E?style=flat-square" alt="License GPL-3.0-or-later" /></a>
  <img src="https://img.shields.io/badge/Sprache-75%20Sprachen-10B981?style=flat-square" alt="75 speech languages" />
  <img src="https://img.shields.io/badge/UI-7%20Sprachen-3B82F6?style=flat-square" alt="7 UI languages" />
</p>

Lokale Offline-App für Sprachdiktat und Audiotranskription für **Windows 10/11 x64** und **Linux x86_64** in reinem **Rust** (`Win32 / Direct2D / WASAPI / WinHTTP` unter Windows; `GTK 4 / ksni / x11rb / ALSA / PulseAudio / PipeWire` unter Linux) auf Basis von **[tinyasr v10](https://github.com/dkaraush/tinyasr)** (`commit 39021c5372df3d311c9968583c60331e03ab097b`).

Fork von [sefga/dictor-tinyasr](https://github.com/sefga/dictor-tinyasr) (`v0.3.2`, commit `38d9f6d`), lizenziert unter **GPL-3.0-or-later**.

- Repository: https://github.com/andrej-gorochko/slovotok
- Aktuelles Release (`slovotok.exe`, `slovotok-linux-x86_64.tar.gz`, `SHA256SUMS.txt`, Lizenzen): https://github.com/andrej-gorochko/slovotok/releases/latest
- Änderungsprotokoll: [CHANGELOG.md](../CHANGELOG.md)

<p align="center">
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok.exe"><img src="https://img.shields.io/badge/Download%20f%C3%BCr%20Windows%20x64-slovotok.exe-0078D4?style=for-the-badge&logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCIgZmlsbD0id2hpdGUiPjxwYXRoIGQ9Ik0wIDMuNDQ5TDkuNzUgMi4xdjkuNDUxSDBtMTAuOTQ5LTkuNjAyTDI0IDB2MTEuNEgxMC45NDlNMCAxMi42aDkuNzV2OS40NTFMMCAyMC42OTlNMTAuOTQ5IDEyLjZIMjRWMjRsLTEyLjktMS44MDEiLz48L3N2Zz4%3D" alt="Slovotok für Windows x64 herunterladen" height="36" /></a>
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok-linux-x86_64.tar.gz"><img src="https://img.shields.io/badge/Download%20f%C3%BCr%20Linux%20x86__64-.tar.gz-E95420?style=for-the-badge&logo=linux&logoColor=white" alt="Slovotok für Linux x86_64 herunterladen" height="36" /></a>
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest"><img src="https://img.shields.io/github/v/release/andrej-gorochko/slovotok?style=for-the-badge&label=Alle%20Releases&color=0A815E&logo=github&logoColor=white" alt="Alle GitHub Releases" height="36" /></a>
</p>

<p align="center">
  <img src="assets/screenshot-en.png" alt="Slovotok Einstellungen — Tab Diktat" width="49%" />
  <img src="assets/screenshot-languages.png" alt="Slovotok Einstellungen — Tab Sprachen (75 Sprachen)" width="49%" />
</p>

## Funktionen

1. **Globales Sprachdiktat in jedes Fenster** — Modi **Hybrid**, **Push-to-Talk** und **Umschalten (Toggle / Hands-Free)**, klickbare **Fertig (`■`) / Abbrechen (`✕`)**-Buttons im Overlay ohne Fokusverlust sowie **Maustasten-Hotkeys (`Mouse3` / `Mouse4` / `Mouse5`)**.
2. **Zwischenablage & Live-Eingabe + `tinypar`** — sicheres Einfügen über die Zwischenablage mit Wiederherstellung oder inkrementelle **Live-Eingabe (`LiveTyper`)** direkt ins aktive Fenster (mit Schutz vor Fokuswechsel und gedrückten Zusatztasten) sowie automatische Zeichensetzung und Absatzumbrüche (`tinypar`).
3. **Automatische Spracherkennung (`tinylid`)** — integriertes neuronales Modell zur Spracherkennung (~3,9 MB) mit Silero VAD und kalibrierten Konfidenzschwellen. Zeigt das aktive Sprachkürzel (`RU`, `EN`, `UK`, …) im schwebenden Overlay.
4. **75 Sprachsprachen (38 Hugging-Face-Pakete)** — das Basispaket `en-ru-uk`, `Silero VAD`, `tinylid` und `tinypar` werden beim Build eingebettet. Die übrigen 37 Pakete lassen sich bei Bedarf mit Fortschrittsanzeige, Abbruch, gzip-Prüfung und gestreamtem Laden (`Models::load_file`) herunterladen.
5. **7 Oberflächensprachen** — automatische Erkennung der System-Locale (`Auto`) sowie sofortiger Wechsel ohne Neustart zwischen **Russisch**, **Englisch**, **Ukrainisch**, **Deutsch**, **Französisch**, **Spanisch** und **Vereinfachtem Chinesisch**.
6. **Eigenes Wörterbuch & Nachbearbeitung** — neuronales **Context Biasing** (`set_context_phrases`, bis zu 32 aktive Begriffe mit einstellbarer Verstärkung) sowie deterministische Ersetzungen (`Quelle => Ziel`) mit Unicode-Wortgrenzenprüfung.
7. **Audiotranskription & Verlauf** — Streaming-Dekodierung von WAV / MP3 / M4A / OGG / Opus / FLAC / AAC / MKV über `tinyasr::Transcription` (~2–3 MiB Audio-RAM), Export als `.txt` und `.srt`-Untertitel sowie ein Verlauf mit bis zu **50 Einträgen**.

> Automatische Update-Prüfungen und Selbstüberschreibung aus dem Upstream-Repository `sefga/dictor-tinyasr` sind deaktiviert (`auto_check_updates: false`), damit der Fork sich nicht mit dem originalen `dictor.exe` überschreibt.

## Plattformen & Downloads

Aktuelle Binärdateien findest du in den [GitHub Releases](https://github.com/andrej-gorochko/slovotok/releases/latest):

| Plattform | Datei | Inhalt |
| --- | --- | --- |
| **Windows 10/11 x64** | [`slovotok.exe`](https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok.exe) | Portable Einzeldatei (static CRT) |
| **Linux x86_64** | [`slovotok-linux-x86_64.tar.gz`](https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok-linux-x86_64.tar.gz) | `slovotok`, `slovotok.desktop`, `LICENSE`, `NOTICE`, `THIRD_PARTY_LICENSES.md` |
| **Prüfsummen** | [`SHA256SUMS.txt`](https://github.com/andrej-gorochko/slovotok/releases/latest/download/SHA256SUMS.txt) | SHA-256-Prüfsummen für alle Release-Dateien |

## Linux-Laufzeitanforderungen & Wayland / X11

Grundlegende Laufzeitbibliotheken: `libgtk-4-1` und `libasound2` (zusätzlich `curl` und `sha256sum` für optionale Sprachpaket-Downloads, `xdg-open` zum Öffnen von Ordnern/Links sowie `pw-play` / `paplay` / `aplay` für Signaltöne).

- **Wayland:** installiere `wl-clipboard` (`wl-copy` / `wl-paste`) und `wtype` (oder `ydotool`) für Einfügen und Live-Eingabe. Da Wayland globale Tastatur-Hooks einschränkt, belege Tastenkombinationen im Compositor mit:
  - `slovotok --toggle` — Diktat starten/stoppen
  - `slovotok --cancel` — laufendes Diktat abbrechen
- **X11:** installiere `xclip` (oder `xsel`) und `xdotool`. Globales Hotkey-Polling über `x11rb` funktioniert automatisch unter X11 (und in XWayland-Sitzungen).

### CLI-Parameter (Linux / Unix)

| Parameter | Beschreibung |
| --- | --- |
| `--toggle` | Diktat in der laufenden Instanz umschalten |
| `--cancel` | Aktives Diktat in der laufenden Instanz abbrechen |
| `--settings` | Einstellungsfenster der laufenden Instanz öffnen |
| `--help`, `-h` | Hilfe anzeigen |
| `--version`, `-V` | Version anzeigen |

## Datenverzeichnisse & Autostart

- **Windows:** `%APPDATA%\Slovotok\` (`config.json`, `dictionary.json`, `history.json`, `models\`, `recordings\`, `app.log`)
- **Linux:** `~/.local/share/Slovotok/` (bzw. `$XDG_DATA_HOME/Slovotok/`)
  - **Linux-Autostart-Datei:** `~/.config/autostart/slovotok.desktop` (bzw. `$XDG_CONFIG_HOME/autostart/slovotok.desktop`)

## Aus dem Quellcode kompilieren

Komprimierte `.gz`-Modellgewichte liegen nicht im Git-Repository — die Fetch-Skripte laden sie herunter und prüfen vor dem Build den gzip-Header.

### Windows (MSVC)

Voraussetzungen: Rust (MSVC-Toolchain) und Visual Studio Build Tools.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\fetch-models.ps1
cargo test --all-targets --locked
cargo build --release --locked
```

Ausgabedatei: `target\release\slovotok.exe`.

### Linux (`x86_64`)

Installiere zuerst die Entwicklungspakete:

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

Anschließend Modelle abrufen, testen und bauen:

```bash
bash scripts/fetch-models.sh
cargo test --all-targets --locked
cargo build --release --locked
```

Ausgabedatei: `target/release/slovotok`.

## Datenschutz & lokale Verarbeitung

- Spracherkennung, VAD, Sprachidentifikation und Absatzformatierung laufen **zu 100 % lokal auf der CPU**.
- Mikrofon-Audio, Diktatverlauf und Wörterbuch **verlassen dein Gerät niemals**; es gibt **keinerlei Telemetrie**.
- Netzwerkverbindungen entstehen **nur nach ausdrücklicher Benutzeraktion** beim Herunterladen zusätzlicher Sprachpakete von `huggingface.co` (`TelegramMessenger/TinyASR`) oder dem Backup-Mirror `raw.githubusercontent.com` (`dkaraush/tinyasr`).
- Automatische Update-Prüfungen gegen das Upstream-Repository `sefga/dictor-tinyasr` sind deaktiviert (`auto_check_updates: false`).

## Lizenz, Danksagungen & Markenhinweis

Dieses Projekt steht unter der Lizenz [GPL-3.0-or-later](../LICENSE). Vollständige Hinweise zu Drittkomponenten, Modellen und Lizenztexten finden sich in [NOTICE](../NOTICE) und [THIRD_PARTY_LICENSES.md](../THIRD_PARTY_LICENSES.md).

- Engine & Modelle: [dkaraush/tinyasr](https://github.com/dkaraush/tinyasr) / [TelegramMessenger/TinyASR](https://huggingface.co/TelegramMessenger/TinyASR) (`GPL-3.0-or-later`). Die Modelle wurden vorwiegend auf [YODAS v3](https://huggingface.co/datasets/espnet/yodas3) (`CC BY 3.0`) trainiert.
- Desktop-Grundlage: [sefga/dictor-tinyasr](https://github.com/sefga/dictor-tinyasr) (`GPL-3.0-or-later`).
- Spracherkennung/VAD: [Silero VAD](https://github.com/snakers4/silero-vad) (`MIT`).
- Audiodekoder: `Symphonia` und `symphonia-opus` (`MPL-2.0`, kombiniert gemäß Abschnitt 3.3 der MPL-2.0).
- Linux-Bibliotheken: `gtk4-rs` (`MIT`), dynamisch gelinkt mit `GTK 4` (`LGPL-2.1+`), `ksni` (`Unlicense`) und `x11rb` (`MIT` / `Apache-2.0`).

**Markenhinweis:** Slovotok (`Словоток`) ist ein unabhängiges Open-Source-Projekt und steht in **keiner** Verbindung zu Telegram Messenger Inc. oder OpenAI; es wird von diesen weder gesponsert noch unterstützt. Alle Marken gehören ihren jeweiligen Eigentümern.
