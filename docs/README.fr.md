[English](../README.md) | [Русский](README.ru.md) | [Deutsch](README.de.md) | [Français](README.fr.md) | [Español](README.es.md) | [中文](README.zh.md)

# Slovotok (`Словоток`)

<p align="left">
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest"><img src="https://img.shields.io/github/v/release/andrej-gorochko/slovotok?style=flat-square&color=0A815E&logo=github" alt="Latest release" /></a>
  <a href="https://github.com/andrej-gorochko/slovotok/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/andrej-gorochko/slovotok/ci.yml?branch=main&style=flat-square&logo=githubactions&label=CI" alt="CI status" /></a>
  <a href="../LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--or--later-0A815E?style=flat-square" alt="License GPL-3.0-or-later" /></a>
  <img src="https://img.shields.io/badge/Voix-75%20langues-10B981?style=flat-square" alt="75 speech languages" />
  <img src="https://img.shields.io/badge/Interface-7%20langues-3B82F6?style=flat-square" alt="7 UI languages" />
</p>

Application de dictée vocale et de transcription audio hors ligne pour **Windows 10/11 x64** et **Linux x86_64**, écrite en **Rust** pur (`Win32 / Direct2D / WASAPI / WinHTTP` sous Windows ; `GTK 4 / ksni / x11rb / ALSA / PulseAudio / PipeWire` sous Linux), basée sur **[tinyasr v10](https://github.com/dkaraush/tinyasr)** (`commit 39021c5372df3d311c9968583c60331e03ab097b`).

Fork de [sefga/dictor-tinyasr](https://github.com/sefga/dictor-tinyasr) (`v0.3.2`, commit `38d9f6d`), distribué sous licence **GPL-3.0-or-later**.

- Dépôt : https://github.com/andrej-gorochko/slovotok
- Dernière version (`slovotok.exe`, `slovotok-linux-x86_64.tar.gz`, `SHA256SUMS.txt`, licences) : https://github.com/andrej-gorochko/slovotok/releases/latest
- Journal des modifications : [CHANGELOG.md](../CHANGELOG.md)

<p align="center">
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok.exe"><img src="https://img.shields.io/badge/T%C3%A9l%C3%A9charger%20pour%20Windows%20x64-slovotok.exe-0078D4?style=for-the-badge&logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCIgZmlsbD0id2hpdGUiPjxwYXRoIGQ9Ik0wIDMuNDQ5TDkuNzUgMi4xdjkuNDUxSDBtMTAuOTQ5LTkuNjAyTDI0IDB2MTEuNEgxMC45NDlNMCAxMi42aDkuNzV2OS40NTFMMCAyMC42OTlNMTAuOTQ5IDEyLjZIMjRWMjRsLTEyLjktMS44MDEiLz48L3N2Zz4%3D" alt="Télécharger Slovotok pour Windows x64" height="36" /></a>
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok-linux-x86_64.tar.gz"><img src="https://img.shields.io/badge/T%C3%A9l%C3%A9charger%20pour%20Linux%20x86__64-.tar.gz-E95420?style=for-the-badge&logo=linux&logoColor=white" alt="Télécharger Slovotok pour Linux x86_64" height="36" /></a>
  <a href="https://github.com/andrej-gorochko/slovotok/releases/latest"><img src="https://img.shields.io/github/v/release/andrej-gorochko/slovotok?style=for-the-badge&label=Toutes%20les%20versions&color=0A815E&logo=github&logoColor=white" alt="Toutes les versions sur GitHub" height="36" /></a>
</p>

<p align="center">
  <img src="assets/screenshot-en.png" alt="Paramètres Slovotok — onglet Dictée" width="49%" />
  <img src="assets/screenshot-languages.png" alt="Paramètres Slovotok — onglet Langues (75 langues)" width="49%" />
</p>

## Fonctionnalités

1. **Dictée vocale globale dans n'importe quelle fenêtre** — modes **Hybride**, **Push-to-Talk (maintien)** et **Bascule (Toggle / mains libres)**, boutons cliquables **Terminer (`■`) / Annuler (`✕`)** sur l'overlay sans perte de focus et **raccourcis souris (`Mouse3` / `Mouse4` / `Mouse5`)**.
2. **Collage via presse-papiers et frappe en direct + `tinypar`** — collage sécurisé avec restauration automatique du presse-papiers ou **frappe incrémentale en direct (`LiveTyper`)** dans la fenêtre active (avec protection contre le changement de focus et les modificateurs maintenus), plus ponctuation et paragraphes automatiques (`tinypar`).
3. **Détection automatique de la langue parlée (`tinylid`)** — modèle neuronal intégré (~3,9 Mo) couplé à Silero VAD et à des seuils de confiance calibrés. Affiche le badge de langue actif (`RU`, `EN`, `UK`, …) dans la capsule flottante.
4. **75 langues de parole (38 packs Hugging Face)** — le pack de base `en-ru-uk`, `Silero VAD`, `tinylid` et `tinypar` sont intégrés à la compilation. Les 37 autres packs se téléchargent à la demande avec progression, annulation, vérification gzip et chargement en flux `Models::load_file`.
5. **7 langues d'interface** — détection automatique de la locale du système (`Auto`) et changement instantané sans redémarrage entre **russe**, **anglais**, **ukrainien**, **allemand**, **français**, **espagnol** et **chinois simplifié**.
6. **Dictionnaire personnalisé et post-traitement** — **Context Biasing** neuronal (`set_context_phrases`, jusqu'à 32 termes actifs avec intensité réglable) et remplacements déterministes (`source => cible`) respectant les frontières de mots Unicode.
7. **Transcription de fichiers audio et historique** — décodage en flux de WAV / MP3 / M4A / OGG / Opus / FLAC / AAC / MKV via `tinyasr::Transcription` (~2–3 Mio de RAM audio), export en `.txt` et sous-titres `.srt`, et historique jusqu'à **50 dictées**.

> Les vérifications automatiques et l'auto-remplacement depuis le dépôt amont `sefga/dictor-tinyasr` sont désactivés (`auto_check_updates: false`) afin d'éviter que le fork ne soit écrasé par le binaire original `dictor.exe`.

## Plateformes et téléchargements

Téléchargez la dernière version depuis [GitHub Releases](https://github.com/andrej-gorochko/slovotok/releases/latest) :

| Plateforme | Archive / fichier | Contenu |
| --- | --- | --- |
| **Windows 10/11 x64** | [`slovotok.exe`](https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok.exe) | Exécutable portable autonome (CRT statique) |
| **Linux x86_64** | [`slovotok-linux-x86_64.tar.gz`](https://github.com/andrej-gorochko/slovotok/releases/latest/download/slovotok-linux-x86_64.tar.gz) | `slovotok`, `slovotok.desktop`, `LICENSE`, `NOTICE`, `THIRD_PARTY_LICENSES.md` |
| **Sommes de contrôle** | [`SHA256SUMS.txt`](https://github.com/andrej-gorochko/slovotok/releases/latest/download/SHA256SUMS.txt) | Empreintes SHA-256 pour vérifier l'intégrité des fichiers |

## Prérequis Linux et notes Wayland / X11

Bibliothèques d'exécution de base : `libgtk-4-1` et `libasound2` (plus `curl` et `sha256sum` pour télécharger des packs linguistiques, `xdg-open` pour ouvrir dossiers/liens, et `pw-play` / `paplay` / `aplay` pour les signaux sonores).

- **Wayland :** installez `wl-clipboard` (`wl-copy` / `wl-paste`) et `wtype` (ou `ydotool`) pour le collage et la frappe en direct. Wayland limitant les raccourcis clavier globaux, associez dans votre compositeur :
  - `slovotok --toggle` — démarrer/arrêter la dictée
  - `slovotok --cancel` — annuler la dictée en cours
- **X11 :** installez `xclip` (ou `xsel`) et `xdotool`. Le suivi global des raccourcis via `x11rb` fonctionne automatiquement sous X11 (et dans les sessions XWayland).

### Options CLI (Linux / Unix)

| Option | Description |
| --- | --- |
| `--toggle` | Basculer la dictée dans l'instance en cours |
| `--cancel` | Annuler la dictée active dans l'instance en cours |
| `--settings` | Ouvrir la fenêtre des paramètres de l'instance en cours |
| `--help`, `-h` | Afficher l'aide d'utilisation |
| `--version`, `-V` | Afficher la version de l'application |

## Répertoires de données et démarrage automatique

- **Windows :** `%APPDATA%\Slovotok\` (`config.json`, `dictionary.json`, `history.json`, `models\`, `recordings\`, `app.log`)
- **Linux :** `~/.local/share/Slovotok/` (ou `$XDG_DATA_HOME/Slovotok/`)
  - **Entrée de démarrage automatique Linux :** `~/.config/autostart/slovotok.desktop` (ou `$XDG_CONFIG_HOME/autostart/slovotok.desktop`)

## Compiler depuis les sources

Les poids de modèles compressés `.gz` ne sont pas stockés dans git : les scripts de récupération les téléchargent et vérifient l'en-tête gzip avant la compilation.

### Windows (MSVC)

Prérequis : Rust (toolchain MSVC) et Visual Studio Build Tools.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\fetch-models.ps1
cargo test --all-targets --locked
cargo build --release --locked
```

Binaire généré : `target\release\slovotok.exe`.

### Linux (`x86_64`)

Installez d'abord les paquets de développement :

- **Debian / Ubuntu :**
  ```bash
  sudo apt install pkg-config libasound2-dev libgtk-4-dev libglib2.0-dev
  ```
- **Fedora :**
  ```bash
  sudo dnf install pkg-config alsa-lib-devel gtk4-devel glib2-devel
  ```
- **Arch Linux :**
  ```bash
  sudo pacman -S pkgconf alsa-lib gtk4 glib2
  ```

Puis téléchargez les modèles, lancez les tests et compilez :

```bash
bash scripts/fetch-models.sh
cargo test --all-targets --locked
cargo build --release --locked
```

Binaire généré : `target/release/slovotok`.

## Confidentialité et traitement local

- La reconnaissance vocale, le VAD, la détection de langue et la mise en paragraphes s'exécutent **à 100 % localement sur le CPU**.
- L'audio du microphone, l'historique des dictées et le dictionnaire **ne quittent jamais votre appareil** ; **aucune télémétrie**.
- Les requêtes réseau ont lieu **uniquement sur action explicite de l'utilisateur** lors du téléchargement de packs linguistiques supplémentaires depuis `huggingface.co` (`TelegramMessenger/TinyASR`) ou le miroir de secours `raw.githubusercontent.com` (`dkaraush/tinyasr`).
- La vérification automatique des mises à jour amont de `sefga/dictor-tinyasr` est désactivée (`auto_check_updates: false`).

## Licence, attribution et marques déposées

Ce projet est distribué sous licence [GPL-3.0-or-later](../LICENSE). L'inventaire complet des composants et les textes de licences intégraux figurent dans [NOTICE](../NOTICE) et [THIRD_PARTY_LICENSES.md](../THIRD_PARTY_LICENSES.md).

- Moteur et modèles : [dkaraush/tinyasr](https://github.com/dkaraush/tinyasr) / [TelegramMessenger/TinyASR](https://huggingface.co/TelegramMessenger/TinyASR) (`GPL-3.0-or-later`). Les modèles sont principalement entraînés sur [YODAS v3](https://huggingface.co/datasets/espnet/yodas3) (`CC BY 3.0`).
- Base applicative : [sefga/dictor-tinyasr](https://github.com/sefga/dictor-tinyasr) (`GPL-3.0-or-later`).
- Détection d'activité vocale : [Silero VAD](https://github.com/snakers4/silero-vad) (`MIT`).
- Décodeurs audio : `Symphonia` et `symphonia-opus` (`MPL-2.0`, combinés selon la section 3.3 de la MPL-2.0).
- Bibliothèques Linux : `gtk4-rs` (`MIT`) lié dynamiquement à `GTK 4` (`LGPL-2.1+`), `ksni` (`Unlicense`) et `x11rb` (`MIT` / `Apache-2.0`).

**Clause de non-affiliation :** Slovotok (`Словоток`) est un projet open-source indépendant et **n'est pas affilié** à Telegram Messenger Inc. ni à OpenAI, et n'est ni sponsorisé ni approuvé par eux. Toutes les marques déposées appartiennent à leurs propriétaires respectifs.
