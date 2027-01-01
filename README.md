<h1>
  <img src="assets/icon.png" alt="Lapis icon" width="52" align="absmiddle">
  Lapis
</h1>

**Advanced PDF Study & Lecture Workspace**

*PDF annotation • Markdown & LaTeX notes • Lecture audio synchronization • Offline transcription • Active Recall*

<div align="center">

[![Rust](https://img.shields.io/badge/Built_with-Rust-dca282.svg)](https://www.rust-lang.org/)
[![GUI](https://img.shields.io/badge/GUI-egui-blue.svg)](https://github.com/emilk/egui)
[![Platform](https://img.shields.io/badge/Platform-Linux_%7C_Windows-lightgrey.svg)](../../releases/latest)
[![License](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)

</div>

---

<p align="center">
  <img src="assets/lapis_overview.png" alt="Lapis PDF Reader Overview" width="100%">
</p>

<details>
  <summary><b>If you want a closer look watch the 1-minute showcase below — and check the <a href="docs/USER_GUIDE.md">User Guide</a> to discover even more features!</b></summary>
  <video src="https://github.com/user-attachments/assets/2a0df59c-1059-4a95-8c4d-a5d285a32271" width="100%" controls muted autoplay loop></video>
</details>



## Overview

**Lapis** is a native, feature-rich study environment built in Rust. It brings PDFs, handwritten-style annotations, structured Markdown notes, mathematical notation, audio recordings, automatic transcription, and active-recall tools together in a single workspace.

Instead of switching between a PDF reader, a note-taking application, an audio player, and a flashcard program, Lapis lets you work with all these materials in the context of the same document.

Each PDF page can have its own notes, annotations, audio references, transcript segments, and study material. Your work is saved locally and associated with the document.

## Features at a Glance

- **Advanced PDF Viewer** — Single Page, Continuous Scroll, Two-Page Book, Slideshow, and Slideshow with Notes modes.
- **Unicode Notes**: Installed system fonts provide fallback glyphs for multilingual Markdown text, symbols and emoji without replacing the selected font.
- **Customizable Workspace**: Choose which features to enable, which buttons to display, and tailor the app to your liking. Switch between Presets, Catppuccin, and Custom: choose from 18 color-previewed presets or four Catppuccin flavors with 14 official accents each, save named custom themes, choose a standard, compact, or ultra-compact interface density, set separate fonts for the interface and the notes, personalize keyboard shortcuts, and much more — all from advanced settings.
- **Split View** — Display and annotate two PDF pages side by side.
- **PDF Night Mode** — Toggle a dark viewing treatment for PDFs.
- **Annotation tools always at hand**: Place the horizontal annotation toolbar at the top or bottom independently of the topbar, or use the vertical rail. The PDF cursor and topbar tools icon reflect the selected annotation tool. Each drawing tool remembers its last-used color; choose a swatch before or after selecting a tool. Right-click the PDF canvas to open the radial menu when no PDF text is selected; right-click selected PDF text to copy it.
- **Full Drawing & Markup Kit** — Freehand drawing, highlighting, underlining, shapes, text boxes, eraser, occlusion tape, region snipping, and laser pointer.
- **Select and Move** — Pick drawings by click or box on the page or the sketch, then move, resize, rotate, copy, cut, paste or delete them, also between the two.
- **Grab to pan** — A grabbing hand shows while a pen or finger drags the page. Finger scrolling can be reversed to match a touchpad.
- **Zoom-aware tool sizes** — Write at one size on screen and get finer ink as you zoom in; marks are stored in page units. The eraser cuts just what it touches.
- **Text-aware highlighting** — Highlights and underlines snap to the PDF’s text and are saved as standard markup, with freehand drawing on scans.
- **Your radial menu** — Pick which tools the right-click menu shows.
- **Page templates per file** — Each PDF remembers the blank page style you last picked for it.
- **Hold to snap** — Rest at the end of a stroke to get a clean line, rectangle, ellipse or triangle.
- **Hides pages without losing your place** — Hiding another page keeps the current one in view.
- **Steady while you resize** — The line at the top of the page stays put when a side panel changes width.
- **Swappable side panels** — Keep your notes on whichever side suits you.
- **Stylus eraser** — Flip the pen to erase, flip back to keep writing.
- **Resizable thumbnails** — Widen the sidebar to see larger page thumbnails.
- **Keeps up with fast scrolling** — Low-resolution previews fill in until each page is sharp, even in very long PDFs.
- **Recovers your notes** — If another editor removes Lapis data from a PDF, notes come back from the local backup; after a rename, Lapis asks first.
- **Read-only PDFs** — Encrypted, write-protected or locked files are marked and never overwritten; save an editable copy when you need one.
- **Remembers its window** — Reopens maximized or at its last size, and at its last position on Windows and X11.
- **Keeps your place** — Switching between Fit Width and Fit Page does not jump back to the top.
- **No extra clicks** — The first press on a page or sketch acts at once, and the notes follow the page while you type, unless you lock them.
- **Ergonomic Drawing** — Hold Spacebar and move the pointer to draw on the PDF or Sketch canvas without clicking. The Sketch canvas makes room after you pause near its edge (optional). On laptops, you may need to turn off your OS’s “Disable touchpad while typing” setting.
- **Custom Study Pages** — Insert ruled, dotted, grid, or blank pages into your document.
- **Markdown & LaTeX Notes** — Edit and preview formatted notes, including mathematical expressions.
- **Spellchecking & Dictionaries** — Offline multi-language Hunspell checking, ranked suggestions with language tags, custom words, and enable/disable controls for each dictionary.
- **Lecture Audio Workspace** — Import or record lecture audio, inspect its waveform, trim recordings, and navigate through playback.
- **Offline Speech Recognition** — Transcribe lectures and individual voice memos with Parakeet.
- **Page-Aware Transcripts** — Associate transcript segments with PDF pages and navigate between the recording and the corresponding page.
- **Voice Memos** — Record and transcribe additional audio notes associated with individual pages.
- **Active Recall** — Use occlusion tapes, free-recall flashcards, and multiple-choice cards with shuffled answers to test your knowledge.
- **Anki Export** — Export supported question-and-answer notes as TSV decks.
- **Global Search & Command Palette** — Search across PDF content, notes, and audio transcripts, or quickly access application commands.
- **Bookmarks, Thumbnails & Outline** — Navigate large documents more efficiently.
- **Import & Export** — Import Markdown/text notes, export notes, and export a PDF with your annotations, your notes, or both, keeping the original pages untouched.
- **Standard PDF Annotation Interoperability** — Highlights, freehand drawings, shapes, and text boxes are saved as standard PDF annotations (ISO 32000-1), making them immediately visible and editable in external viewers like Microsoft Edge, Acrobat, or tablet PDF apps, while seamlessly importing annotations created outside Lapis.

> ### 📖 [Read the complete User Guide →](docs/USER_GUIDE.md)
> Viewing modes, annotation tools, Markdown & LaTeX notes, the audio workspace, offline transcription, flashcards, search, settings and export, all explained step by step.

---

# Download & Installation

Lapis is distributed as a native application. Pre-built packages are available from the [Releases](../../releases/latest) page.

## Linux

### 1. Remote installation

The installation script can download and install the latest release into `~/.local/bin`, install the application icon, register a `.desktop` entry, and optionally download the Parakeet transcription model.

```bash
curl -fsSL https://raw.githubusercontent.com/EnricoDiMaria/lapis/main/install.sh | bash
```

If Lapis is already installed, the script provides an interactive management menu for updating the application, installing or repairing the transcription model, reinstalling desktop integration, and uninstalling Lapis.

You can also invoke individual actions:

```bash
# Update Lapis
curl -fsSL https://raw.githubusercontent.com/EnricoDiMaria/lapis/main/install.sh | bash -s -- update

# Download or repair the Parakeet model
curl -fsSL https://raw.githubusercontent.com/EnricoDiMaria/lapis/main/install.sh | bash -s -- model

# Uninstall Lapis
curl -fsSL https://raw.githubusercontent.com/EnricoDiMaria/lapis/main/install.sh | bash -s -- uninstall
```

### 2. Local / offline installation

If you have already downloaded the Linux archive from [Releases](../../releases/latest), or compiled the application yourself, you can install it locally:

```bash
chmod +x install.sh

# Automatically detect a local archive or release binary
./install.sh local

# Or specify an archive explicitly
./install.sh /path/to/lapis-linux-x86_64.tar.gz
```

### Window decorations

On Wayland desktops without server-side decorations, such as GNOME, Lapis draws an Adwaita-style title bar. It reads your GNOME settings through `dbus-send`, `gsettings` and `fc-match`, and uses defaults if they are unavailable.

Wayland desktops take the window icon from `lapis.desktop`, which `install.sh` creates. A binary run without it, for example right after `cargo build`, may show a generic icon.

## Windows

Lapis runs natively on **Windows 10 and 11 (x86_64)**.

### 1. Installer (recommended)

Download `lapis-<version>-windows-x86_64-setup.exe` from [Releases](../../releases/latest) and run it.

- It installs for the current user (no administrator rights needed), adds a Start menu entry and an **Open with → Lapis** entry for PDFs.
- Optional steps: a desktop icon, setting Lapis as the default PDF reader, downloading the offline **Parakeet** model (~650 MB), and downloading **ffmpeg**.
- The *Microsoft Visual C++ Runtime* is downloaded from Microsoft if it is missing (Windows asks for administrator approval).
- **Updating:** run the newer installer over the existing installation. It closes a running Lapis, keeps your data, and asks before replacing a newer version with an older one.
- **Uninstalling:** *Settings → Apps*. You can choose whether to also remove the data Lapis keeps on the computer (models, audio recordings, note backups, dictionaries and settings). Notes saved inside your PDF files are not affected.

> The installer is not code-signed yet, so Windows SmartScreen may show "Windows protected your PC": choose **More info → Run anyway**. Each release includes `SHA256SUMS-windows.txt` to verify the download:
> `Get-FileHash -Algorithm SHA256 .\lapis-<version>-windows-x86_64-setup.exe`

### 2. PowerShell script

`install.ps1` is the Windows counterpart of `install.sh`. Download it from the repository (`packaging/windows/install.ps1`) and run:

```powershell
powershell -ExecutionPolicy Bypass -File install.ps1            # install (interactive)
powershell -ExecutionPolicy Bypass -File install.ps1 update     # update
powershell -ExecutionPolicy Bypass -File install.ps1 model      # download or repair the Parakeet model
powershell -ExecutionPolicy Bypass -File install.ps1 ffmpeg     # install ffmpeg (winget)
powershell -ExecutionPolicy Bypass -File install.ps1 local      # install from a local archive or build
powershell -ExecutionPolicy Bypass -File install.ps1 uninstall
```

### ffmpeg

Lapis uses [ffmpeg](https://ffmpeg.org/) to import audio and video, change the playback speed and convert recordings. On Windows it is **not bundled**: let the installer download it, run `winget install Gyan.FFmpeg`, put `ffmpeg.exe` next to `lapis.exe`, or set `LAPIS_FFMPEG` to its path. Lapis looks for it in that order: `LAPIS_FFMPEG`, the Lapis folder, then `PATH`.

### Where Lapis keeps its files on Windows

| What | Location |
|---|---|
| Application | `%LOCALAPPDATA%\Programs\Lapis` |
| Settings and theme | `%APPDATA%\lapis` |
| Note backups, audio, models, dictionaries, caches | `%LOCALAPPDATA%\lapis` |
| Crash log | `%LOCALAPPDATA%\lapis\crash.log` |

---

## Build from source

Install the [Rust toolchain](https://rustup.rs/), including `cargo` and `rustc`. The locked GUI dependencies require Rust 1.95 or newer.

### Linux

Install the system dependencies required by the PDF and audio backends.

**Arch Linux / EndeavourOS**

```bash
sudo pacman -S base-devel cmake clang pkgconf alsa-lib xcb-util-cursor libxkbcommon
```

**Ubuntu / Debian**

```bash
sudo apt install build-essential cmake libclang-dev pkg-config libasound2-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libfontconfig1-dev
```

Clone and compile:

```bash
git clone https://github.com/EnricoDiMaria/lapis.git
cd lapis
cargo build --release
```

To install the locally compiled binary on Linux:

```bash
./install.sh local
```

### Windows

Native builds must be made on Windows (the PDF backend is compiled with MSBuild).

1. Install stable Rust with the **MSVC** toolchain using `rustup default stable-x86_64-pc-windows-msvc`.
2. Install **Visual Studio 2022 Build Tools** with the *Desktop development with C++* workload (MSVC v143 and the Windows SDK).
3. Install **LLVM** (`winget install LLVM.LLVM`) and set `LIBCLANG_PATH` to `C:\Program Files\LLVM\bin`.
4. Enable long paths: `git config --system core.longpaths true`.

```powershell
git clone https://github.com/EnricoDiMaria/lapis.git
cd lapis
$env:CARGO_TARGET_DIR = "C:\t"      # short path: the PDF backend has a deep build tree
cargo build --release
```

The executable is `C:\t\release\lapis.exe`. To build the installer, install [Inno Setup](https://jrsoftware.org/isinfo.php) and run `iscc packaging\windows\lapis.iss /DAppVersion=<version>` (the GitHub Actions workflow `release-windows.yml` does all of this on tag push).

See [Development checks](#development-checks) for platform-specific test commands.

---

# Parakeet Setup — Offline Transcription

Lapis supports offline speech recognition through **Parakeet TDT 0.6B v3**, using native ONNX inference.

No Python environment or external transcription service is required.

The model is needed for automatic lecture and voice-memo transcription. PDF viewing, annotation, and note-taking do not depend on it.

## Automatic installation

On Linux, run:

```bash
./install.sh model
```

On Windows, select the model download in the installer, or run `powershell -ExecutionPolicy Bypass -File install.ps1 model`.

The installer downloads the model files into the application model directory.

## Manual installation

The model directory must contain:

- `vocab.txt`
- An encoder ONNX model, such as `encoder-model.int8.onnx`
- A decoder/joint ONNX model, such as `decoder_joint-model.int8.onnx`

### Linux

```bash
MODEL_DIR="$HOME/.local/share/lapis/models/parakeet-tdt-0.6b-v3-int8"

mkdir -p "$MODEL_DIR"

BASE_URL="https://huggingface.co/istupakov/parakeet-tdt-0.6b-v3-onnx/resolve/main"

curl -fL "$BASE_URL/vocab.txt" -o "$MODEL_DIR/vocab.txt"
curl -fL "$BASE_URL/encoder-model.int8.onnx" -o "$MODEL_DIR/encoder-model.int8.onnx"
curl -fL "$BASE_URL/decoder_joint-model.int8.onnx" -o "$MODEL_DIR/decoder_joint-model.int8.onnx"
```

### Windows

```powershell
$ModelDir = "$env:LOCALAPPDATA\lapis\models\parakeet-tdt-0.6b-v3-int8"
New-Item -ItemType Directory -Force $ModelDir | Out-Null

$BaseUrl = "https://huggingface.co/istupakov/parakeet-tdt-0.6b-v3-onnx/resolve/main"

curl.exe -fL "$BaseUrl/vocab.txt" -o "$ModelDir\vocab.txt"
curl.exe -fL "$BaseUrl/encoder-model.int8.onnx" -o "$ModelDir\encoder-model.int8.onnx"
curl.exe -fL "$BaseUrl/decoder_joint-model.int8.onnx" -o "$ModelDir\decoder_joint-model.int8.onnx"
```

## Optional environment variables

| Variable | Description |
|---|---|
| `LAPIS_ASR_MODEL` | Path to a custom Parakeet model directory. |
| `LAPIS_ASR_THREADS` | Number of CPU threads allocated to transcription inference. |

---

# How Lapis Works

A short tour of the technology and the design decisions behind Lapis, for contributors and curious users.

## Stack

| Area | Technology |
|---|---|
| Language | Rust (2024 edition) |
| UI | [egui](https://github.com/emilk/egui) / eframe with the `wgpu` renderer; X11 and Wayland on Linux, native window on Windows |
| PDF rendering and text | [MuPDF](https://mupdf.com/) through the `mupdf` crate |
| PDF editing and export | `lopdf` (page tree, content streams, Form XObjects) |
| Markdown preview | `egui_commonmark`; LaTeX expressions are pre-processed for display and export |
| Audio | `cpal` (capture), `rodio` (playback), `hound` (WAV); `ffmpeg` as an external helper for import and conversion |
| Speech recognition | `parakeet-rs` (ONNX Runtime), Parakeet TDT 0.6B v3 running offline |
| Spellchecking | `spellbook` with Hunspell dictionaries |
| Dialogs, clipboard | `rfd` (non-blocking, so tiling compositors such as Hyprland do not flag the app as unresponsive), `arboard` |

## Source layout

| File | Responsibility |
|---|---|
| `src/main.rs` | Desktop entry point, window configuration, and crash logging |
| `src/workspace/` | Application state, frame coordination, document lifecycle, navigation, search, and save execution |
| `src/viewer/` | PDF inspection, render workers, viewport requests, texture caches, selectable text, and links |
| `src/annotations/` | Annotation data, drawing and editing tools, and undo history |
| `src/markdown/` | Shared code and math scanning, Markdown preprocessing, and preview rendering |
| `src/flashcards/` | Card parsing, note preview formatting, trainer, and Anki export |
| `src/ui/` | Settings, storage controls, toolbars, notes panels, and shared widgets |
| `src/shortcuts.rs` | Shortcut defaults, keybinding migration, chord capture, and input tracking |
| `src/persistence.rs` | Save request ordering and decisions about when to repeat a PDF commit |
| `src/notes.rs` | Study data stored in PDFs, native annotation import and export, local backups, and page operations |
| `src/export.rs`, `src/export/` | PDF export (vector pipeline and rasterised fallback) and note layouts |
| `src/docid.rs` | Stable document identity, rename detection and migration of legacy data |
| `src/doc_store.rs` | Per-document state records |
| `src/audio.rs` | Audio recording, playback, media files, and transcription |
| `src/state.rs`, `src/theme.rs` | Persistent settings, recent files, themes |
| `src/paths.rs`, `src/sysproc.rs` | Per-OS data locations and helper processes (ffmpeg) |
| `src/screenshots.rs`, `src/clipboard.rs`, `src/dialogs.rs`, `src/spellcheck.rs`, `src/doc_lock.rs` | Snipping and clipboard, file dialogs, spellchecking, one-process-per-document lock |

## Where your work is stored

- **Hybrid PDF & standard annotation storage:** While you work, periodic autosaves update a fast **local backup** without bloating the PDF file. When you explicitly save (`Ctrl + S`), switch documents, or close the app, Lapis commits a single **PDF Incremental Update** containing both standard PDF annotations (`/Ink`, `/Highlight`, `/FreeText` with appearance streams for external viewers) and Lapis's own metadata stream (notes, sketches, flashcards, and custom properties).
- **Two-way external viewer compatibility:** Annotations added or edited in external PDF readers (such as Microsoft Edge) are preserved and imported into Lapis's vector canvas on open (or merged before the next save if they appear while the document is open), without truncating external PDF revisions.
- **Portable Lapis metadata is stored inside a PDF stream object**, delimited by `%LAPIS_CUSTOM_START` and `%LAPIS_CUSTOM_END`, rather than appended after `%%EOF`. Standard PDF annotations are stored separately as native annotation objects. Both travel with the PDF.
- **Per-document state** (page, zoom, view mode, panels, bookmarks, hidden pages, pen/eraser size and spellcheck overrides) is kept in `documents/<id>.json` in the data folder. Rapid updates share a 250 ms write window. Pending state is flushed when switching documents or closing.
- **Hidden pages, bookmarks and the document's pen, eraser and spellcheck choices are also embedded in the PDF**, with Lapis's other metadata, at the next save or close. The embedded copy follows the same revision rule as notes. Reading position and layout stay on the computer.
- **Global settings and the recent files list** are kept in `state.json` in the settings folder. Windows merge their changes on save instead of overwriting each other's.
- **Autosaves update the local backup** without modifying the PDF. Explicit Save (`Ctrl + S`), document switches and exit commit document changes to the PDF on a background worker; the workspace remains editable and save feedback appears as a toast. Closing or switching waits for any newer edits to be committed. The local backup also protects against an interrupted or unavailable PDF write.
- Every saved document has a random **document ID** stored in its metadata. Local data (note backup, audio folder, original-PDF copy) is keyed by the ID rather than by the file path, so moving or renaming a PDF keeps everything connected, and so does opening it on another computer that has the data. A PDF without stored metadata is recognised after a rename by its unchanged content. A copy of a file made on the same computer gets its own ID.
- Each save records a **revision**. When the PDF and the local backup disagree, the newest revision wins as a whole (so deletions propagate too) and the discarded version is kept as `notes/<id>.conflict-<timestamp>.bak` (the latest five).
- Annotations are stored in coordinates normalised to the page (0–1), so they follow the page at any zoom and in the export.
- Audio recordings, transcripts, voice memos, screenshots and dictionaries are stored only in the local data folder.

| Data | Linux | Windows |
|---|---|---|
| Settings, theme | `~/.config/lapis` | `%APPDATA%\lapis` |
| Per-document state, notes backups, audio, models, dictionaries | `~/.local/share/lapis` | `%LOCALAPPDATA%\lapis` |

## PDF export

The vector export preserves the original page content, selectable text, links and outline. Choose **Side by side** (the default), **Side by side, then notes only**, **Following page**, **Below original page**, or **PDF comments** under **Settings → Export & PDF**. Printed notes support CommonMark, flashcard blocks, and the math notation used in Lapis. With **PDF comments**, text goes into a native PDF comment and images and sketches go on printable following pages. The raster fallback uses the same notes layouts. The Save dialog starts in the original PDF's folder.

## Cross-platform notes

- Per-OS paths are centralised in `paths.rs`; on Linux the layout is unchanged from earlier versions.
- On Linux, clipboard images can also be read through `wl-paste` / `xclip` as a fallback; on Windows the clipboard goes through `arboard`.
- Helper processes (ffmpeg) are started without a console window on Windows.
- A per-document OS lock prevents two Lapis processes from opening the same PDF at once.

### Hybrid PDF annotation persistence

Lapis separates its editable document state from the PDF's native annotation objects. While a document is open, periodic autosaves write the current notes, custom annotations, sketches, and related page data to Lapis's local backup. These background autosaves do **not** append revisions to the PDF. The PDF is committed on an explicit Save action, when switching documents, and when the application exits.

At commit time, Lapis writes a PDF incremental update rather than rewriting the original file. Supported Lapis annotations are exported as standard PDF annotations; imported and exported annotation geometry is converted between PDF page coordinates and Lapis page coordinates. The import path supports PDF `/Ink`, `/Highlight`, `/FreeText`, and `/Text` annotations. Exported Lapis annotations carry `/LapisExported`, `/LapisKind`, and `/LapisSig` entries so they can be recognized and, where their signature changes, synchronized after edits in another PDF viewer.

Exported FreeText annotations include a normal appearance (`/AP`) Form XObject so viewers that rely on annotation appearances can display their text immediately. The appearance uses Helvetica with `WinAnsiEncoding`, including octal escapes for Latin-1 accents and typographic characters such as curly quotes, dashes and bullets, and it includes the box's translucent background when one is set. Text sizes are scaled by the page height (the same 800-unit convention used on screen and in the pages export), and the signature ignores the box height and Lapis-only markers so an unedited box is never mistaken for an external edit. MuPDF page rasterization does not paint PDF annotations into the page image; Lapis renders its own annotation layer to avoid duplicate appearances.

Lapis metadata is delimited by `%LAPIS_CUSTOM_START` and `%LAPIS_CUSTOM_END` and stored as uncompressed bytes in a PDF stream object added to the incremental document. This keeps the metadata searchable by Lapis without placing a large block between `startxref` and `%%EOF`. A short `%LAPIS_INC_EOF` marker identifies the base length for a Lapis-created revision. Cleanup only rolls back a revision when that marker identifies the immediately trailing Lapis update; later external PDF revisions are intended to remain intact. Existing legacy trailing metadata markers remain readable for migration.

New revisions include a SHA-256 checksum of the PDF with the checksum field zeroed. The local backup records the revision Lapis observed, so it can detect same-size edits after opening the file. Lapis retains untouched native annotations with their original PDF properties. When it recognizes independent local and external edits to a native annotation, it keeps both versions. A legacy file acquires a content checksum the first time its revision is successfully loaded.

Page changes with linked audio stage a replacement index before publishing the PDF. On reopening, Lapis uses the PDF revision to decide whether to publish or discard the staged index. Audio replacement and deletion also publish the index before removing any previously referenced recording.

For document-ID lookup, Lapis scans the final 16 MiB first and falls back to a full-file read if the metadata is not found there.

## Additional spelling languages

Lapis supports simultaneous full Hunspell `.dic` + `.aff` dictionary pairs in **Settings → Dictionaries**. Download matching files and select both at once in **Add dictionary**, or add either file first and its missing partner later. Incomplete pairs are warned about and remain inactive. You can disable any installed language, including built-in English, without deleting it; the dictionary list shows both file paths. Suggestions are ranked across all enabled languages (accent fixes first, then closest letter edits) with source labels such as **IT** and **EN**. See the [user guide](docs/USER_GUIDE.md#9-spellchecking-and-dictionaries) for direct download links and instructions.

## Development

### Development checks

Linux uses `cargo test --locked`. Install `qpdf` to independently validate the saved, structurally edited, and exported PDFs in the test suite. Windows uses the release test profile to match the MSVC runtimes in MuPDF and the prebuilt ONNX Runtime. CI keeps the target directory short and uses the installed LLVM tools.

```powershell
$env:CARGO_TARGET_DIR = "C:\t"
$env:LIBCLANG_PATH = "C:\Program Files\LLVM\bin"
cargo test --release --locked
cargo build --release --locked
```

Disk-backed tests run in child processes with temporary Lapis data and settings directories. They exercise standard application paths without interfering with each other or with the local installation. See the [CI workflow](.github/workflows/ci.yml) and [Windows packaging workflow](.github/workflows/release-windows.yml) for their build configuration.

### Persistence benchmark

Run the opt-in benchmark in the release profile. Repeat the command five times and compare medians on the same machine and filesystem.

```bash
cargo test --release --locked notes::tests::persistence_benchmark_fixtures -- --ignored --exact --nocapture
```

The benchmark generates 12-, 180-, and 420-page PDFs. The medium and dense fixtures mix page sizes and rotations. The dense fixture includes notes on every page, 8,400 pen strokes, and 60 sketches. It emits milliseconds for PDF inspection and study-data load, the first CPU raster, changed and unchanged local checkpoints and PDF commits, and reopening with study data. PDF generation and independent validation are outside the timed operations. The files use the system temporary directory. Choose a temporary directory on the target filesystem to measure its write behavior.

The initial baseline below uses the v1.5.0 persistence code, Linux x86-64, a Ryzen 7 3700X, Rust 1.100.0, and qpdf 12.4.2. Values are release-profile medians in milliseconds across five runs on Btrfs. The PDF bytes may already be in the page cache from fixture generation. The CPU raster measurements use the first page at scale 1.0 in fixture order. GUI startup, GPU upload, navigation and idle resource use need separate measurements.

| Operation | 12 pages, 6 KiB | 180 pages, 2.6 MiB | 420 pages, 27.7 MiB |
|---|---:|---:|---:|
| Inspect and load study data | 16.09 | 16.98 | 52.04 |
| First CPU raster | 4.89 | 2.06 | 2.65 |
| Changed local checkpoint | 7.61 | 8.05 | 28.80 |
| Unchanged local checkpoint | 0.02 | 0.08 | 2.10 |
| Changed PDF commit | 15.58 | 31.46 | 372.32 |
| Unchanged PDF commit | 0.03 | 0.18 | 3.82 |
| Reopen with study data | 7.57 | 10.83 | 70.26 |

With revision verification in the open and save paths, five runs of the dense fixture on the same system measured medians of 62.31 ms to open, 93.04 ms to reopen, 27.81 ms for a changed checkpoint, 405.56 ms for a changed PDF commit, and 4.50 ms for an unchanged commit.

### Workspace benchmark

```bash
cargo test --release --locked workspace::tests::workspace_performance_fixture -- --ignored --exact --nocapture
```

The headless workspace fixture loads a 420-page PDF with 8,400 strokes and 60 sketches. It times 120 unchanged checkpoint checks, 30 reading-position updates followed by a flush, and the first PDF search index request and completion. It uses the normal workspace save and search paths. Its timings cover those operations only.

Five paired release runs compared Milestone 4 with commit `443d177` on the Linux and Btrfs setup above. The session benchmark flushes immediately after the update burst. The search request returns after launching the worker, and the index-ready measurement includes the worker's extraction time.

| Operation | Before (ms) | After (ms) |
|---|---:|---:|
| 120 idle checkpoint checks | 2,070.92 | 0.00455 |
| 30 reading-position updates and flush | 237.79 | 7.87 |
| First PDF search index request | 79.55 | 0.049 |
| First PDF search index ready | 79.55 | 79.56 |

In the paired persistence runs, the dense fixture's median open time went from 65.32 to 64.72 ms, the first CPU raster from 2.66 to 2.60 ms, and a changed PDF commit from 406.50 to 401.56 ms.

### 1.5.1 stabilization benchmarks

Five alternating release runs on the same Linux desktop and Btrfs volume compared the current branch with the archived pre-Milestone 4 benchmark build. All results are medians in milliseconds.

| Operation | Archived build | 1.5.1 branch |
|---|---:|---:|
| Open dense PDF and load study data | 87.46 | 87.22 |
| Reopen dense PDF with study data | 115.48 | 110.47 |
| Changed PDF commit, dense fixture | 433.29 | 416.03 |
| Unchanged PDF commit, dense fixture | 5.01 | 4.42 |
| 120 idle checkpoint checks | 2,103.59 | 0.00421 |
| 30 reading-position updates and flush | 232.03 | 7.44 |
| First PDF search index request | 79.67 | 0.054 |
| First PDF search index ready | 79.67 | 79.35 |

Dense PDF open and reopen times were higher than the historical measurements on both builds. The alternating runs showed similar open times and a modest improvement on reopen. These fixtures do not cover application startup, GPU upload or memory use.

### Manual release checks

Use disposable copies of PDFs and media. Record the platform, display backend, scaling, window size, and whether each workflow passed.

1. **Document handling and recovery.** Open from Home, the file picker, a recent entry and a file drop. Edit notes, annotations and a sketch during Save, then switch, close and reopen. Try an invalid candidate and a PDF locked by another window. Force a write failure and exercise Retry and local-backup continuation. Terminate the app after a completed edit and verify recovery on reopen.
2. **PDF exchange and page changes.** Save standard annotations, edit them in another viewer and reopen. Include an external edit that leaves the byte length unchanged. Insert, move and delete pages with notes, bookmarks, sketches, memos and transcript markers. Check recovery, signature prompts, compaction, and the PDF export variants using an independent reader.
3. **Worker and audio state.** Switch documents and reorder a page while an image paste is pending. Record a memo, change pages before stopping, and verify the original page association. Exercise import, trim, transcription cancellation, missing FFmpeg or model files, and a denied audio-index write. Check that an unsuccessful replacement leaves the previous recording and index usable.
4. **Workspace and input.** Check Wayland, X11 and Windows. Include the 560 × 400 minimum window, wide and portrait layouts, 100% and fractional scaling, all three densities, both topbar positions and auto-hide, horizontal and vertical tools, side and bottom notes, Book, Split and both presentation modes. Check text selection, wheel and trackpad movement, focus, Escape, and undo and redo in PDF, Sketch and Markdown. Paste a screenshot and a browser image into the PDF and into Notes, then crop a PDF image and undo the crop.
5. **Tutorial and flashcards.** Start with a temporary configuration, dismiss the first-launch offer, and restart. Open Tutorial from Home, follow a contents link, and edit a sample note. Close the tutorial and verify that it stays out of Recent Documents and starts fresh next time. Review a free-recall card and a multiple-choice card. Try the displayed number keys and Enter, check that a missed card comes back, and check the panel at the minimum window size.
6. **Windows distribution.** Build on the Windows MSVC toolchain and test a clean install and an upgrade with existing data. Include Unicode and long paths, clipboard, file dialogs, an already-open PDF, and an external viewer holding the PDF open during save.

The stabilization pass covered native Wayland startup with a PDF and XWayland smoke checks for first launch, tutorial reopening and disposal, keyboard flashcard review at the minimum window size, and the Slideshow + Notes transition. The full platform and device matrix remains to be run.

Releases are built by GitHub Actions: pushing a `v*` tag builds the Windows installer and portable archive and creates a **draft** release to complete and publish by hand.

---

# Keyboard Shortcuts

Configurable shortcuts are grouped in **Settings → Keybindings**. Uncheck individual actions or use the bulk enable/disable controls; disabled bindings are retained. The following table lists fixed controls and the main default bindings.

| Shortcut | Action |
|---|---|
| `Ctrl + O` | Open PDF |
| `Ctrl + S` | Save notes and annotations |
| `Ctrl + P` / `Ctrl + K` | Open Command Palette |
| `Ctrl + F` | Open Global Search |
| `Ctrl + Z` | Undo annotation |
| `Ctrl + Y` | Redo annotation |
| `Alt + 1` | Single Page |
| `Alt + 2` | Continuous Scroll |
| `Alt + 3` | Two-Page Book |
| `Alt + 4` | Slideshow |
| `Alt + 5` | Slideshow + Notes |
| `C` | Toggle Continuous / Single Page when not typing |
| `Alt + S` | Open / close the Sketch tab of the notes panel |
| `F11` | Toggle fullscreen (also outside slideshow) |
| `Alt + T` | Turn topbar auto-hide on / off |
| `PageUp` | Previous page |
| `PageDown` | Next page |
| Wheel up / down over PDF | Previous / next pages in Single Page; larger scrolls jump multiple pages (at vertical edges when zoomed) |
| `Left / Right` | Previous / Next page when not typing |
| `K / J` | Previous / Next page when not typing |
| `Space` | Draw without pressing the mouse button on PDF / Sketch with a drawing tool; otherwise audio play / pause when applicable |
| `Ctrl + Plus` | Zoom in |
| `Ctrl + Minus` | Zoom out |
| `Ctrl + 0` | Reset zoom to 100% |
| `V` | Cursor / Select PDF Text |
| `Q` | Select, move and copy drawings |
| `P` / `H` / `T` / `U` | Pen / Highlighter / Textbox / Underline |
| `E` | Eraser |
| `R` / `O` / `L` / `A` | Rectangle / Circle / Line / Arrow |
| `S` / `B` | Snip / Occlusion tape |
| `N` / `X` / `G` | Toggle notes / Edit–Preview / Outline |
| `D` / `Z` | Toggle annotation toolbar / Radial tools menu |
| `M` | Toggle PDF night mode |
| `W` | Fit Width |
| `F` | Fit Page without resizing the notes panel when not typing |
| `Alt + F` | Fit PDF and right notes panel to the available workspace |
| Double-click notes divider | Fit PDF and right notes panel |

Single-letter shortcuts operate outside text fields. Toolbar and radial-menu hints reflect the active binding; disabled shortcuts do not appear in those hints. The configurable shortcut system also provides global previous/next page navigation and other application actions.

For the complete and current shortcut assignments, open **Settings → Keybindings**.

# Typical Study Workflow

Open **Tutorial** next to Settings on Home and pick a topic from the contents. The PDF includes editable examples and covers reading, notes, audio, export, and how to customize Lapis. Each session starts fresh and is cleared when you close it. [Tutorial guide](docs/USER_GUIDE.md#lapis-tutorial)

A typical Lapis workflow might look like this:

1. **Open your lecture PDF.**
2. **Navigate through the pages** using thumbnails, the outline, bookmarks, or keyboard navigation.
3. **Annotate important content** with the drawing, highlighting, shape, and text tools.
4. **Write structured notes** in Markdown alongside each page.
5. **Capture diagrams and equations** using the Snip tool.
6. **Import or record the lecture audio** in the Audio Dock.
7. **Transcribe the recording offline** using Parakeet.
8. **Review page-associated transcript segments** while listening to the lecture.
9. **Create active-recall exercises** with Occlusion Tapes and Markdown flashcards.
10. **Export your flashcards to Anki** and your notes to Markdown when needed.

The result is a single study document combining the original lecture material, your annotations, your own explanations, and the corresponding audio context.

> ### 📖 [Read the complete User Guide →](docs/USER_GUIDE.md)
> Every feature explained step by step: viewing modes, annotation tools, notes, audio, transcription, flashcards, search, settings and export.

---

# Roadmap

### Planned in next releases

- [ ] Add SHA256 verification to model downloads (installer, `install.sh` and `install.ps1`).


---

# Data & Privacy

Lapis is designed around local document workflows.

Lecture transcription uses the locally installed Parakeet model rather than requiring an external transcription service.

Notes and annotations are stored with the PDF itself and in a local backup; audio recordings, transcripts, voice memos and screenshots are stored in the local Lapis data folder (see [Where your work is stored](#where-your-work-is-stored)). Nothing is uploaded anywhere.

The application does not require a cloud account to use its core PDF annotation and note-taking features. The only network access is the optional download of the transcription model, ffmpeg and the Microsoft Visual C++ Runtime (on Windows), and the update scripts.

---

# License

Lapis is distributed under the **MIT License**.

See [LICENSE](LICENSE) for details. The **Advanced Settings → Credits** page displays the installed version, license, project links and selected dependency acknowledgements.
