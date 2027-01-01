# Changelog
All notable changes to Lapis are documented in this file.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## Unreleased

### Added

- **Swap side panels:** a setting puts Notes / Sketch on the left and Thumbnails / Outline on the right. The top bar buttons move with them.
- **Stylus eraser end:** flipping the pen over selects the Eraser on pages and in the sketch, and flipping back restores your tool. Supported on Wayland, Windows and X11.
- **Resizable thumbnails:** once a thumbnail card is twice as wide as its thumbnail, widening the sidebar enlarges the thumbnails, keeping their proportions and rendering them sharper.
- **Page previews while scrolling:** a low-resolution draft of each page is prepared in the background around where you are, and shown until the sharp render is ready. Memory use is bounded for large PDFs.
- **Default tool settings** in Settings > Drawing: colors per tool, shape, text style, and sketch color, thickness and paper.
- **Read-only PDFs:** encrypted, write-protected and locked files are detected on open and marked **Read-only** in the top bar. Lapis leaves them unchanged and keeps your work in the local backup. **Save as copy** makes an editable, unencrypted copy.
- **The window is remembered:** Lapis reopens maximized, or windowed with its previous size and position. Fullscreen is not restored. On Wayland the position is chosen by the desktop.
- The sketch scrolls while you move, resize, rotate or box-select at or past an edge of the canvas, like a text selection in the notes.
- **Hold to snap:** rest at the end of a pen stroke, on the page or in the sketch, to turn it into a straight line, rectangle, circle, ellipse or triangle. A snapped line can still be aimed before you release. Can be turned off in Settings.
- **Letter spacing** setting for the notes, from 0 to 1 px.
- Dragging a text selection past the top or bottom of the notes editor scrolls it, faster the farther out you go.
- **Blank page style per file:** the style you pick for a new page becomes that file's default, saved with the PDF.
- Slideshow and Slideshow with Notes hide the pointer after 1.5 seconds without use, and show it again on movement.
- **Enlarged** interface density, above Standard, for larger toolbars, panels, icons, menus and text.
- **Interface text size** setting, 90 % to 140 %.
- **Choose what the radial menu shows** in Settings. Tape, Snip and Laser are now hidden from it by default.
- **Highlight and underline follow the page's text**, across lines, and are saved as standard PDF markup annotations. Pages without text are drawn freely, and Settings > Drawing can restore freehand drawing for either tool.
- **Screen or page sizing** for the pen, eraser and line tools. The pen and eraser now keep their size on screen at any zoom by default; marks are stored in page units.
- The eraser cuts out only the part of a pen stroke it passes over, with an option to remove whole strokes.
- Text sizes are shown in points, from 2 to 144, with a smaller default.
- **Resize and rotate selections** with on-screen handles: the ratio is locked and rotation snaps to 15° unless `Shift` is held. The radial menu gains **Select**, and the tool has its own pointer, in the style of the other tools, with resize and rotate pointers over the handles. The frame and handles look like those of pictures.
- **Reverse finger scrolling** in Settings > Page scrolling, for the touch pad of a drawing tablet such as a Wacom Bamboo: fingers then scroll the other way, while the pen keeps dragging the page. Off by default.
- **Select tool** (`Q`) on the PDF page and in Sketch: select by click or box, move, copy, cut, paste and delete existing drawings and annotations, with undo and a right-click menu. Drawings can be pasted between pages, documents and the sketch.
- **Global defaults with per-document overrides:** pen and eraser sizes set in Settings apply to every document; sizes changed on the annotation bar apply to the open document only.
- **Hidden pages, bookmarks and per-document pen, eraser and spellcheck choices are saved inside the PDF**, so they travel with the file.
- **Disable spellcheck for this document** in Settings > Dictionaries, next to the switch for all documents.
- Initial native Wayland support for Wacom tablets and stylus input on Linux.
- Choose the **Eraser size** (2-40 px) in Settings > Drawing, or with the slider on the annotation bar while the eraser is selected. The sketch eraser has the same slider. The size is shared by the PDF pages and the sketch.
- Choose the **Stroke smoothing** (0-100 %) in Settings > Drawing. At 0 % a stroke stays exactly as drawn.
- **Pressure-sensitive strokes** with a pen tablet: the stroke gets wider the harder you press, on PDF pages and in the sketch. Switch it off, or choose how strongly the width follows the pressure, in Settings > Drawing; switched off, every stroke has the same width as before. A mouse draws the same width everywhere. A tap with the pen leaves a dot as large as it was pressed, and the width is kept when the notes are exported to PDF (a PDF ink annotation, which has a single width, gets the average).
- **Drag the page with the pen** (or a finger): with the Cursor tool, dragging the page moves it like a hand, in the single-page and continuous views, following the pen exactly. In the single-page view, pulling past the top or bottom of the page turns it, like the wheel (one page per drag). A mouse still selects text. You can turn this off, to select text with the pen too, in Settings > Page scrolling.
- **The split-view pane is remembered.** Whether it is open, its page and its zoom are saved with the document and come back when it is reopened. Closing the pane and opening it again also brings back the page you left it on, instead of the page after the current one.
- **Pasted images travel with the PDF.** Screenshots and snips pasted on a page are saved in the PDF as standard stamp annotations, so they show in any PDF viewer and load on other devices. Images in notes are saved as hidden file attachments on the page of the note, and the note refers to them by name instead of by the path on your computer. When a document is opened on a device that does not have an image yet, it is restored from the PDF. Notes and PDFs saved by earlier versions keep working, and their images are embedded the next time the document is saved. Versions of Lapis without this feature show the images of such notes as missing.

### Changed

- Occlusion tapes are revealed with their **Peek** button, covered again with a corner button and removed with a delete button that appears on hover. The eraser no longer removes them, so you can write and erase underneath.
- The interface text is 10 % larger by default.
- **New fonts:** Inter for the interface, Charter for notes and Phosphor icons, with Noto Sans Math and Noto Sans Symbols 2 as fallbacks. They replace the JetBrains Mono Nerd Font. Code uses Hack, and PDF export embeds Hack for characters outside the standard set.
- The interface font and the notes font are set separately.
- Focus follows the pointer: the first click or pen tap on the page or sketch acts at once, and tool shortcuts go to the one last pointed at. A press that closes an open menu still draws nothing.
- The split-view pane now behaves like the main page view: its page is rendered for the size it is shown at (so zooming the pane stays sharp), the previous page stays on screen while the next one loads, you can only draw or select on a page that is fully rendered, and the pen drags the page and turns it, like the wheel, at its edges.
- New text boxes are placed with the middle of their left edge where you click (on PDF pages and in the sketch), so the line you type starts at the pointer. A dragged rectangle starts exactly where you pressed.
- The stroke thickness sliders are logarithmic and go from 0.5 to 18, so the default (2.5) sits a little below the middle instead of at the thin end.
- Strokes now use every reading the pen sends between two screen refreshes instead of one per refresh, which follows the hand more closely.
- The eraser on PDF pages now reaches exactly the circle it shows (7 px by default) instead of about 2.5 % of the page, which could erase three or more lines of handwriting at once. It follows the shape of the strokes rather than only their points, and a fast sweep can no longer skip a stroke between two frames. Outlined shapes are erased by their outline, not from anywhere inside their bounding box.
- Stroke smoothing is gentler by default and works in screen pixels, so it no longer depends on the page size or shape. PDF pages and the sketch now share the same smoothing, tap and eraser behavior.

### Fixed

- Resizing a side panel no longer scrolls the page: the line at the top of the view stays there in continuous, single-page and two-page views.
- Hiding or showing another page no longer moves you off the current page in continuous view.
- Jumping or scrolling fast no longer leaves the previous page on screen while the new one renders.
- Tool pointers, including the eraser circle, have black and white rims and stay visible on light and dark pages.
- Peeking under one occlusion tape no longer makes the others flash, and removing a revealed tape no longer reveals the next one.
- Colors, shapes, text style and sketch settings picked while working belong to that file only. They no longer change the global defaults or carry over to other files.
- **PDFs stripped by another editor:** notes are reattached after `docs.json` is lost, and Lapis offers to restore them if the file was also renamed or moved (**Restore notes from backup** in the file menu). Annotations the other editor kept are no longer duplicated.
- Encrypted or write-protected PDFs no longer produce a save error on every attempt.
- **KDE (Wayland) window icon:** the title bar shows the Lapis icon instead of the generic Wayland logo. Needs the `lapis.desktop` entry that `install.sh` creates.
- **GNOME (Wayland) title bar:** the bare fallback bar is replaced by an Adwaita-style one with a title, window buttons, shadow and resize borders. It is light or dark to match the Lapis theme. Desktops that draw their own decorations, such as KDE, are unchanged.
- Choosing the pen again while drawing in the sketch no longer erases the stroke. Switching to another tool mid-stroke saves what is drawn, in the sketch and on the page.
- Shortcuts no longer stop working along the left side of the sketch. A zoomed PDF page reaching under the right panel counted as being under the pointer, so keys, and clicks, went to the hidden part of the page.
- Inline code and other text in the notes no longer overlap the lines above and below. The notes preview uses real bold and italic faces, and list bullets sit level with their text.
- The notes follow the PDF page even while you are typing, unless locked. The editor keeps the keyboard, and the caret and undo history start fresh for each page.
- The placeholders of page text boxes and of the notes editor use the same font size as the text you type.
- Icons are centred in their buttons: the bundled icon font recorded wrong side bearings.
- Icons in buttons and labels are centred again: the fractional spaces that compensated for the old icon font are gone.
- A file that is not a valid font can no longer be loaded as a custom font and stop the app from starting.
- Fit Width (`W`) and Fit Page (`F`) no longer jump to the top of the page. The reading position is kept, also after switching to Fit Page and back.
- Resizing a text box with the Select tool scales its font size with it.
- Dragging a text box by its move handle no longer highlights the handle's icon.
- The pointer stays a grabbing hand while a pen or finger drags the PDF page, instead of turning back into the arrow or text cursor over the page.
- Tool shortcuts, Ctrl zoom, the radial menu and the command palette now act on the Sketch canvas when it was used last, instead of changing the PDF tool.
- The Sketch canvas no longer scrolls on its own while a stroke is in progress. It now pans smoothly after a stroke that ends near the right or bottom edge, following a short pause, and **Auto-pan the Sketch canvas** in Settings turns this off.
- Sketch drawing tools use the same pointers as the PDF page.
- **Per-document state is no longer lost.** Hidden pages, bookmarks, reading position and layout were kept only for the 15 most recent files, and were lost when the recent list was cleared. Each document now has its own record.
- **Renaming or moving a PDF keeps its state**, including a PDF with no saved Lapis data, as long as its content is unchanged.
- With several windows open, one window no longer overwrites the settings and recent files saved by another.
- The pen width, shape, text box style, book cover mode, sidebar tab and flashcard auto-sync are remembered between sessions.
- View changes such as zoom, night mode and panel visibility are saved as they happen, not only when the document is closed.
- Existing pen strokes, shapes, arrowheads and dots keep their size relative to the page when it is resized or zoomed. Stroke widths are measured in points of the page, as in the exported PDF, so the screen and the export agree. How a new mark gets its size is set in Settings > Drawing.
- Text on small pages (PDF text boxes and sketch text) is no longer held at a minimum of 6 px, which made it grow relative to the page, and sketch text boxes wrap the same at any zoom.
- Dots and very short strokes (shorter than a click) are now drawn on PDF pages, as in the sketch. Taps used to leave nothing.
- The first few pixels of every stroke, which were dropped before a drag was detected, are kept on PDF pages and in the sketch.

## [1.5.1] - 2026/11/29

### Added

- Open the offline **Tutorial** using the book button beside Settings on Home. New users see a one-time popup. The tutorial has topic-based walkthroughs, editable examples, and links to the User Guide. Each session starts fresh and is cleared on close.
- Crop a pasted image by dragging its borders with the Crop button next to Delete. Each crop can be undone.
- Export notes beside the original page, below it, on following pages, or as PDF comments. **Side by side, then notes only** continues long notes on full-width pages. In the comments layout, images and sketches remain printable on following pages.
- Reveal the laser pointer toggle at the bottom center of either slideshow mode. The pointer appears as a red laser spot over the PDF.
- Expand and collapse nested sections in the PDF outline.

### Changed

- Use repeated `A:` lines for multiple-choice flashcards. Lapis treats the first answer as correct, shuffles the choices on each attempt, and requeues missed cards.
- Center the Notes header and keep the hover Exit control in Slideshow + Notes. Double-click the divider to fit the page and notes together. Returning to a reading view opens Notes.
- Choose export content from a dropdown and the destination from a Save dialog. For regular documents, PDF and Markdown export dialogs start in the source PDF's folder.
- Use CommonMark for printable notes, including tables, nested lists, task lists, footnotes, and reference links. Embed available Unicode glyphs for the same math notation used in the notes preview. Use “page” in labels and export headings.
- Use shared styling for notes and annotation controls. Center their icons using the visible glyph bounds.
- Share annotation controls across the horizontal toolbar and vertical rail. Keep color swatches visible on the horizontal bar when they fit, with popups for controls that need more room.
- Add Command Palette to the File menu and make Book View searchable from the palette.

### Fixed

- Release PDF rendering and search handles before replacing an open PDF on Windows so saves and page changes can finish.
- Keep the tutorial's section names distinct from the first lesson in each outline group.
- Wrap long outline and bookmark titles within the sidebar so switching tabs preserves its width.
- Read the clipboard in the background on Ctrl+V key-down so fast taps paste browser images once. On Linux, the clipboard fallback also reads JPEG and WebP.
- Render free-recall and multiple-choice flashcards as blocks in printed notes, matching the notes preview.
- Preserve the topbar and image control cursors over PDF content. Export textboxes once as native PDF annotations. Give note comments a valid PDF timestamp and omit the generic author label.
- Keep navigation and the File and Notes menus reachable in narrow windows by moving controls into overflow as space runs out.
- Detect same-size external PDF edits using a content checksum. Keep untouched native annotations and acknowledge an external revision after its annotations have been imported and backed up. Validate page rewrites and check for competing changes before publication.
- Discard pending image pastes after a document or page change. Preserve the previous export if the source changes during export.
- Keep the previous recording, transcript, and index until a replacement audio import, trim, or silence removal is ready to publish. Save deletions to the index before removing the associated audio file.
- Require confirmation before deleting a custom page with sketch or memo content. Clear PDF undo history when page numbering changes and recover interrupted audio-index remaps when reopening a PDF.
- Use the latest query when confirming a Command Palette result. Keep PDF, Sketch, and text editor undo on their own pages and histories.

### Performance

- Skip local checkpoint work on idle frames. Keep completed study edits backed up and batch rapid reading-position updates before writing session state.
- Reuse render requests for an unchanged viewport. Count cached texture bytes as entries change and limit the thumbnail cache to 32 MiB.
- Build the PDF search index in the background so notes and audio results can appear while pages are indexed.

### Development

- Recorded release benchmark results and extended the manual checklist to cover tutorial disposal, flashcard keyboard review, and image clipboard and crop workflows.
- Isolated disk-backed tests from installed app data and other tests on Linux and Windows.
- Added regression coverage for document switching, audio-index retry, raw recording recovery, and native PDF annotations. Extended qpdf validation to page changes and both PDF export paths.
- Added a repeatable persistence benchmark and manual release checklist.
- Set the minimum Rust version for source builds to 1.95, matching the locked GUI dependencies.
- Moved PDF workers, viewport requests, and texture caching into a per-document viewer module. Added coverage for worker retirement, request order, cache eviction, and thumbnail fallback.
- Split the app into workspace, viewer, annotations, Markdown, flashcards, and UI modules. Moved shortcut handling and save decisions into dedicated files.

## [1.5.0] - 2026/11/27

### Added

- **Single Page wheel navigation:** Scroll over the PDF to turn pages when fitted or at the corresponding vertical edge of a zoomed page. Accumulated wheel and trackpad distance supports multi-page jumps without a cooldown.

- **Credits:** A dedicated page pinned to the bottom of the Advanced Settings sidebar shows the application version, license, project links and open-source acknowledgements.
- **Annotation cursors:** Tool-specific PDF cursors with a thin pen ring, chisel-tip highlighter cursor and stable, unframed tool glyphs; the topbar tools button shows the active tool.
- **PDF and workspace shortcuts:** Configurable single-key shortcuts for annotation tools, Fit Page (`F`), Fit Width (`W`), night mode (`M`), the annotation toolbar (`D`), notes (`N`), Edit / Preview (`X`) and outline (`G`). `Alt+F` still fits both the PDF and notes panel. Each configurable shortcut can be disabled without losing its binding. Keybindings are grouped by function, with bulk enable/disable controls and current shortcut hints in toolbars, the radial menu and the Command Palette. Former default panel bindings migrate to the new layout without replacing custom bindings.

- **Unicode font fallback:** Use installed system fonts for missing characters in Markdown notes and other interface text, while preserving custom fonts and Nerd Font icons.

- **Independent annotation toolbar placement:** Choose Top, Bottom, or Follow topbar under **Settings → Tools & Study → Annotation toolbar**. The vertical rail remains available.

- **Fit PDF and notes layout:** Double-clicking the notes divider, the configurable **Alt+F** shortcut and Command Palette action maximize the PDF page or book spread, then give the remaining width to the right notes panel. The panel can expand beyond its former width limit and remains manually resizable.

- **Catppuccin:** Choose Latte, Frappe, Macchiato, or Mocha, then select one of the 14 accent colors.
- **Saved custom themes:** Save a named palette, recall it from the custom-theme menu, or explicitly update an existing name. JSON import/export remains available.
- **Topbar position:** The topbar can sit at the bottom of the window instead of the top, under **Settings → Appearance → Topbar → Position** (or **Move Topbar to Bottom / Top** in the Command Palette). Its menus, the bookmark popup and the search popup open upwards, auto-hide reveals it from the bottom edge, and notifications stay above it.
- **Auto-hide topbar:** An optional mode hides the topbar and reveals it as an overlay when the pointer reaches the edge the topbar sits on. It stays visible while a menu or popup opened from it (File menu, zoom, page and overflow menus, right-click menus, bookmarks, search) is open. **Alt+T** (also **Toggle Topbar Auto-hide** in the Command Palette) turns auto-hide on or off, and the setting is under **Settings → Appearance → Topbar**. The choice is saved.
- **Per-file view memory:** Each document remembers its view mode and the size of its notes panel (side, bottom, and Slideshow + Notes). The view mode is saved as soon as it changes; slideshows reopen in the mode they were started from.
- **Interface density:** Choose Standard, Compact, or Ultra-compact under **Settings → Appearance → Interface density**. The whole app follows it: the topbar (about 7 px / 11 px shorter), annotation toolbars, notes panel header, sidebar tabs, split-view header, and the global spacing, padding, menu/window margins, and default text size used by menus, dialogs, and settings. Notes text keeps its own font-size setting. Standard remains the default, and an earlier compact setting is kept as Compact.
- **Sketch indicator:** The Sketch tab of the notes panel shows the same dot as Notes and Flashcards when the page has a sketch.
- **Exclusive theme sources:** Select Presets, Catppuccin, or Custom; only the active source’s controls are shown. Preset entries retain their original accent colors and background previews. Palette editing switches to Custom.

### Changed

- **Much faster PDF saving and opening on large documents:** Updated the PDF library (lopdf 0.40 → 0.45). Parsing a 48 MiB, 100-page PDF with thousands of objects took seconds before and now takes milliseconds, so a save that changes the file went from about 8 s to about 0.3 s in testing, and the first open of a PDF from about 5 s to about 0.5 s. Saved files are unchanged in layout and pass `qpdf --check`.
- **Faster metadata search in large PDFs:** Finding Lapis data inside a large PDF now uses a vectorized byte search instead of a naive scan, cutting the remaining save time on a 48 MiB file by about a quarter.
- **Faster local checkpoints on large documents:** Autosaves reuse the last backup in memory, write compact JSON, and no longer reserialize the whole PDF three times after a page change. Heavily annotated documents checkpoint several times faster (unchanged checkpoints in about a tenth of the time).

- **Annotation colors:** Pen, highlighter, textboxes, underline, shapes and occlusion tape remember their own last-used colors. The pen defaults to blue and the highlighter to yellow. Palette selections apply to the next annotation, even when selected before switching tools.

- **Radial annotation menu:** Reduced shadow spread and opacity, refined translucent surfaces, subtle accent-colored ring borders, tool selection, color swatches and hover labels.

- **Consistent page scrolling:** The mouse wheel and middle-button drag now move the page the same way in every view mode. Before, Continuous Scroll used a faster wheel and drag than Single Page, and the two-page book view and the Split-View pane ignored middle-button dragging. Both speeds are adjustable under **Settings → Workspace → Page scrolling** (defaults: wheel 2.2×, drag 4.0×).
- **Advanced Settings layout:** The navigation sidebar blends into the dialog background, with frameless inactive categories, including the bottom-pinned Credits button. Every page now uses the same structure: a title with a description, titled cards for related options, and a short explanation under each option. Options are regrouped into seven sections (Appearance, Tools & Study, Workspace, Keybindings, Export & PDF, Storage & Data, Dictionaries); no option was removed. The Study & Canvas options are split into Tools & Study and Workspace, choices such as toolbar position, density and page style use the same button style, and the audio option label now reads "recording" instead of "registation".
- **Textbox controls:** Compact translucent toolbar with glass formatting and color popups, a fixed-width Edit/Done action at the right edge, reliable formatting-control focus, and consistent text positioning while editing and viewing. An icon toolbar action copies the whole textbox.

- **Readable theme controls:** Selected controls throughout the workspace, including Sketch/Edit/Preview, formatting buttons, and toolbars, use contrasting palette tones even with emphasized labels. Active radial tools use the same palette-based contrast; hover/pressed widget text adapts without altering Catppuccin’s surface colors.

- **Code and math in notes:** Spellchecking no longer underlines words inside code (fenced blocks and inline code) or LaTeX (`$…$`, `$$…$$`), and flashcards are no longer extracted from them (for example `std::vector` is not a `::` card). Code blocks inside a flashcard answer are kept intact.
- **Spelling suggestions:** Every valid single-letter edit (missing, extra, swapped or wrong letter, using only the letters of each dictionary) is now offered even when Hunspell does not return it, and a cut-off word ranks its completion first (`goin` → `going`). Ranking now treats a missing or wrong accent as a minor error, favors candidates that keep the first letter and the typed capitalization, and uses Hunspell's own order to break ties instead of alphabetical order. Suggestions identical to the typed word are dropped.

### Fixed

- **Audio recording and transcription:** Recordings use unique filenames and voice memos stay on their original page. Closing, switching or exiting finalizes recordings and saves their index; failed conversion retains the raw WAV. Isolate background transcription/alignment jobs by document session, and apply memo results by recording filename rather than list position. Stop old playback and cancel obsolete work on document transitions.

- **PDF opening and navigation:** Reject unreadable, non-PDF, password-protected and empty documents without replacing the open document. Prefer the destination thumbnail or keep the last rendered page visible while rendering, without permitting annotation interactions on the fallback image.
- **Notes and presentation:** Import notes into the correct editor page when the notes panel is locked; treat pages with sketches or voice memos as study content in Slideshow + Notes. Show the Notes toolbar dot for sketch-only pages and respect the locked note page when checking the current page.

- **Flashcard preview:** Use the same parser as the trainer, including inline code and LaTeX in titles, and preserve fenced code and display math in answers.
- **Slideshow HUD:** Center the floating Exit control in both slideshow modes.

- **External annotations are no longer dropped on save:** If another program adds annotations to a PDF while it is open in Lapis, the next save now merges them into the document first (with a notice) instead of silently removing them from the page. Compacting the PDF history applies the same check.
- **Safer page insert, delete and reorder:** The rewritten PDF now embeds the latest local data, so an interruption right after a page change can no longer attach notes and annotations to the wrong pages. The change is cancelled if the local backup cannot be written, and Lapis now asks before a page change on a digitally signed PDF, because the rewrite invalidates the signature (empty signature fields are ignored, and compacting history is only blocked by real signatures).
- **Durable PDF and backup writes:** The new PDF is flushed to disk before it replaces the original. On Windows, a briefly locked file (antivirus, indexer) is retried before a save is reported as failed.
- **Settings and index files can no longer be left half-written:** The settings file, recording index, document index, custom themes, user dictionary and the pre-compaction copy of the PDF are now written to a temporary file, flushed, and swapped in atomically. If the settings file ever turns out to be unreadable, Lapis keeps it as `state.json.corrupt` instead of silently resetting your settings and overwriting it.
- **Local backup failures are visible:** A failing local checkpoint now shows a notice and retries every few seconds instead of every frame.

- **Large PDF saves:** Skip unchanged commits and redundant local backup writes. Reuse the PDF revision parse and serialize incremental updates once, retaining final validation and atomic replacement. Explicit saves and document transitions run on a worker; the workspace stays visible and editable with toast-only save feedback. Closing or switching commits any newer edits before releasing the document; structural PDF changes wait until the current save ends. Added an isolated save regression suite with a generated 180-page PDF and timing output.

- **Audio shutdown:** Open output devices only when playback starts and fade active audio before closing the application to reduce audible pops.

- **Drawing responsiveness:** Avoid duplicate local backup writes when finishing an annotation stroke.

- **Sketch tests:** Use the configured drawing-hold binding in the test harness and replace deprecated egui IDs.

- **Keybindings layout:** Enlarge Advanced Settings to fit the window and display configurable and fixed shortcuts on one line when space permits, falling back to stacked rows to prevent overlap.

- **Auto-hide toolbar layout:** When both horizontal bars share an edge, the revealed topbar stays outermost and the annotation toolbar docks directly inward without leaving a gap or covering the PDF canvas, including the last page in Continuous Scroll. Notifications account for both bars at the bottom. Notes and Flashcards notification dots retain their corner overlap without clipping in auto-hide mode.

- **Notes panel resizing:** Reuse cached PDF textures during a resize and defer automatic Continuous Scroll page changes until release, reducing rendering work and session writes while keeping the layout responsive.

- **Slideshow:** Keep the notes panel width stable when interacting with code blocks, and refresh PDF rendering at the fullscreen viewport resolution.
- **Markdown preview:** Preserve shell arguments such as `$@` and dollar signs inside inline and fenced code instead of interpreting them as LaTeX.

- **Textboxes after an external edit:** Saving a PDF in another viewer no longer resets the background, bold and italic of Lapis textboxes. The textbox signature now ignores the box height (grown on export) and the Lapis-only markers; older signatures are still recognized.
- **Textbox size in other viewers:** Text boxes are exported and imported relative to the page height (800-unit convention, like the slides export), so they look the same in Lapis and in other viewers on 16:9 slides and other non-800 pt pages. Older files keep their size.
- **Textbox height in other viewers:** The exported box is fitted to its text instead of keeping a taller stored height, so no empty band (or extra background) appears below the text.
- **Textbox appearance:** The background fill (dark or light) is exported, so light text stays readable elsewhere; typographic characters (’ “ ” – • …) no longer turn into `?`; `__`/`~~` delimiters are hidden and `- ` shows as a bullet, as in Lapis.
- **Imported annotation text:** Text without a byte-order mark is decoded as UTF-8 or PDFDocEncoding, so accented characters from other editors are no longer corrupted.
- **Circle export:** A circle is exported inscribed in its box, as drawn in Lapis, instead of as a stretched ellipse.
- **Page edits:** Deleting, moving or inserting a page now rewrites the embedded Lapis data with the new page numbers immediately, not only at the next save.
- **Eraser cursor:** The circle now scales with the page zoom and sits halfway between the old fixed size and the real erase radius, instead of being much smaller than the area it erases.
- **Sidebar tab sync:** Switching between Thumbnails and Outline/Bookmarks now scrolls the new tab to the current page, even if the page changed while the other tab was open.
- **View switching:** Switching between Single Page and Continuous Scroll keeps your vertical (and horizontal) position instead of jumping to the top of the page.
- **Notes Preview scroll arrow:** The "more below" arrow now disappears at the bottom of the Preview, as in Edit, including when the floating audio buttons are enabled.
- **Zoomed page edges:** The shadow-like fade along the canvas borders is much weaker and narrower when the page is zoomed beyond the window.
- **Settings color picker:** Color popups now appear above Advanced Settings and accept input. Escape dismisses an open popup before closing settings, and document shortcuts remain inactive while settings are open.
- **Textbox export:** Automatically wrapped text is included in the saved PDF appearance, with enough height to display every line. Internal background markers no longer appear as visible characters in external PDF viewers.
- **Textbox outline:** The editing outline and resize handle follow wrapped text immediately while typing or deleting.
- **Textbox layout:** Editing and Done mode use consistent word wrapping. Textboxes automatically fit their text height, growing and shrinking without unused vertical space.

## [1.4.0] - 2026/11/10

### Added

- **Standard PDF annotation interoperability:**
  - **External export & immediate rendering:** On save or exit, freehand strokes, shapes, highlights, and text boxes export as standard PDF annotations (`/Ink`, `/Highlight`, `/FreeText`) in a single incremental update for native visibility in external viewers. Text boxes include a `WinAnsiEncoding` Form XObject appearance stream (`/AP`) supporting Latin-1 accents for immediate visibility.
  - **External import & two-way sync:** External annotations (`/Ink`, `/Highlight`, `/FreeText`, `/Text`) import into Lapis's vector layer on open, handling page rotations and coordinate conversions. Exported items embed `/LapisSig` and `/LapisKind` signatures so external moves, resizes, or edits are detected and synced locally on reopen.

- **Redesigned Global Search (`Ctrl + F`):**
  - **Cleaner layout & readable snippets:** Rebuilt with a rounded search box, clear button, live "n of m" counter, and scrollable results. Replacing the old tri-modal indicator, entries now badge their content type (Note, Slide, Audio with timestamp, or Memo), page number, and surrounding context with matched words highlighted.
  - **Live search & navigation:** Results update as you type (including live edits in the active note) and immediately jump to the first match. Cycle results with wrap-around via `Enter`, `Shift + Enter`, `↑` / `↓`, or UI buttons without leaving the input box.
  - **In-place highlighting & reset on close:** PDF pages highlight all matches (stronger color for the active hit, fainter for others), while note matches scroll into view and open in Edit mode (as Preview cannot display highlights). Closing via `Esc`, the close button, or `Ctrl + F` clears the query, results, and all highlights.

- **Multilingual Hunspell:**
  - **Dictionary management:** Load matching `.aff`/`.dic` pairs with affix rules. Select `.dic` and `.aff` together, or import either file now and complete its pair later (incomplete dictionaries show a warning and remain inactive). Shows both file paths and retains disabled dictionaries, including bundled English.
  - **Simultaneous checking & smart suggestions:** Check across all enabled languages simultaneously, tag suggestions by source language, and display up to five closest merged matches regardless of dictionary load order. Simple letter edits are prioritized over word splits or hyphenation, while retaining split suggestions.

- **Sketch Spacebar drawing:** Hold `Space` and move the pointer to sketch with the pen, shapes, or eraser without holding down a mouse button.
- **Context menus & radial tools:**
  - **PDF & Notes context menus:** PDF text selection now offers Copy; Notes Edit offers Copy/Cut/Paste (Paste is available even without an active selection); Notes Preview offers Copy.
  - **Radial menu enhancements:** Added an image-paste satellite button (visible only when an image is available in the clipboard) and right-click selection support without closing the menu.

- **Flashcard notification preference:** Added an Advanced setting to hide the toolbar flashcard notification dot while keeping the Flashcards button visible.

### Changed

* **Zero-bloat hybrid persistence:** Background autosaves write exclusively to the local backup (`~/.local/share/lapis` / `%LOCALAPPDATA%\lapis`) for instant editing without file bloat. The PDF updates in a single incremental commit on explicit Save (`Ctrl + S`), document switch, or exit, replacing Lapis's own prior trailing incremental update rather than stacking revisions.
* **Stream-based metadata & fast ID lookup:** Portable metadata (`%LAPIS_CUSTOM_START` ... `%LAPIS_CUSTOM_END`) is now stored inside an uncompressed PDF stream object instead of raw bytes after `%%EOF`, keeping `startxref` and `%%EOF` at the physical end of the file. Document ID lookup scans the last 16 MiB before falling back to a full read.
* **Unified glass UI:** The FILE, zoom, view-mode, overflow (`⋯`), bookmark, and right-click menus (page style, spelling, voice memos) now replace the default `egui` frame with a rounded, translucent glass style controlled by `MENU_GLASS_ALPHA`.
* **Study & Canvas settings:** Organized annotation, panel, audio, recall, and presentation controls into clearly labeled groups without removing options.
* **Slideshow + Notes header:** Redesigned the note header with compact, frameless topbar-style spacing and a smaller pin control.
* **Annotation bar close behavior:** Closing the top or vertical annotation bar now restores the Cursor / Select tool by default (an Advanced checkbox lets users retain the active tool).
* **Topbar navigation:** Removed the rarely used topbar back/forward buttons.

### Fixed

* **Preserved external PDF annotations:** Lapis no longer truncates bytes after the first `%%EOF`, preserving incremental updates appended by external viewers like Microsoft Edge.
* **Context menu selection & clipboard handling:** Preserved the editor selection range before right-click handling in Notes Edit so Copy/Cut work reliably, and cached Preview label selections to write directly to the system clipboard on Copy.
* **Accurate search snippets & matching:** Snippets now center around the matched text rather than the start of the line. Searches are case-insensitive, whitespace-agnostic, match across wrapped PDF lines, list every occurrence separately, and recompute only when the query or content changes (rather than on every frame).
* **Textless PDF indexing:** Fixed an issue where PDFs without extractable text rebuilt their text index on every frame while search was open.
* **Eraser icon:** Fixed display issues with the eraser icon in the main PDF area.

### Compatibility and Upgrade Notes

* **Automatic backward migration:** Documents from Lapis 1.3.0 and earlier (using the legacy `---Lapis_NOTES_V1---` trailer after `%%EOF`) migrate automatically on their first open and save in 1.4.0.
* **Forward compatibility:** Lapis 1.3.0 and earlier cannot read 1.4.0's stream-based `%LAPIS_CUSTOM_START` metadata block (though standard rendered PDF annotations remain visible). Update all machines to 1.4.0.
* **Deletion safety net:** Deleting a Lapis annotation in an external viewer will not remove it from Lapis's local backup on reopen, protecting study-specific items like Occlusion Tapes and custom shapes. Permanent deletion must be done inside Lapis.

## [1.3.0] - 2026/11/08 

### Added

- **UI/UX redesign and visual polish:** Reworked the application’s visual language to create a more consistent, compact and polished experience. Refined the topbar, spacing, surfaces, borders, hover feedback and toast notifications, while preserving existing functionality.
  - **Topbar and file menu:** Removed the enclosing topbar frame, improved button spacing and interaction feedback, and reorganized the File dropdown into clearer sections. Made the central File button and menu actions more obviously clickable, with improved hover states and a clearer Settings entry.
  - **Right panel layout:** Reorganized the notes panel controls into a compact inline toolbar spanning the available width. Positioned **Sketch** to the left of **Edit**, keeping it compact while allowing Edit and Preview to expand and receive greater visual prominence.
  - **Responsive notes panel:** Improved the panel's resizing behavior, introducing earlier responsive collapsing to prevent controls and content from becoming squeezed or cropped. Restored slightly reduced horizontal padding and ensured the toolbar remains stable when switching between modes.
  - **Edit and Preview alignment:** Standardized text positioning, insets and available width between Edit and Preview to minimize visual movement when switching modes. Improved text wrapping during resizing and removed the unwanted Preview outline, restoring its background to match the surrounding panel.
  - **Sketch mode consistency:** Prevented the right panel from shifting vertically when selecting Sketch and corrected the horizontal alignment of the bottom audio controls so they remain in the same position across modes.
  - **Button styling:** Refined the button appearance to balance the frameless look with clear interactive affordances. Added subtle resting-state boundaries and distinct hover feedback without changing button dimensions.
  - **Toast notifications:** Updated toast backgrounds, borders, shadows and corner radii to better integrate with the application's overall theme.

- **Note Editor**: Added dynamic scrolloff behavior to the notes editor, automatically keeping a 2.5-line visual margin
  around the cursor during typing and keyboard navigation.Added adaptive bottom padding to the TextEdit to maintain proper
  scrolling clearance on the final line and fixed a 1-frame flash artifact on the scroll indicator pill.
- **Sketch: a scratchpad for every page.** A new **Sketch** tab in the notes panel, to the left of Edit
  and Preview, gives each PDF page its own drawing surface (`Alt  S`, configurable, also in the Command
  Palette). It is just a background (blank, ruled, grid or dotted, chosen page by page) plus strokes on a
  canvas that fills the whole panel below its toolbar and grows as you draw, so it works the same in a
  narrow side panel and in a wide bottom panel. It has its own toolbar (hand, pen, eraser, line, arrow,
  rectangle, circle, text, colors, sizes, undo / redo and a menu for the background and zoom). You move
  around with the hand tool, the middle mouse button or the wheel, and the canvas also scrolls by itself
  when you draw near the edge of the panel; a thin scroll bar shows where you are and whether there is
  more canvas. `Ctrl + wheel` or pinch zooms around the cursor. Sketches are saved with the document (notes data, backup and PDF trailer),  follow their page when pages are inserted, deleted or reordered, and can be turned off in
  *Advanced Settings*.
- **Sketches in the PDF export.** They are exported together with the notes, cropped to the drawing: to
  the right of the slide when the page has no notes, under the notes when these are short enough to leave
  room, otherwise on a page of their own right after the slide and its notes.
- The Notes panel header collapses more gracefully in narrow panels: the Sketch tab shrinks to an icon
  first, then Edit and Preview, and the page navigation (lock, arrows) is more compact.
- **Complete Home Screen Redesign.** Redesigned *Open PDF* and *Blank Notebook* cards with stable borders, dedicated Nerd Font icons (`󰝰` and `󰎔`), and optimized click targets. **Grid & List Views:** Introduced toggle views for *Recent documents* (grid view with flush thumbnails, progress bars; and list view with full-row click targets).


- **Active Recall & Flashcards Trainer ()**:
  - **Slide Sync & Peek Workflow**: Added a `󰈙 Go to Slide` action that jumps the PDF view to the card's source page and hides the modal so you can inspect the slide without losing your review progress.
  - **Persistent Session State**: Closing the flashcards modal (`Esc` or backdrop click) mid-review now preserves your current card position, queue order, and session stats, resuming right where you left off when re-opened.
  - **Document-Wide Flashcard Indicator**: Added an accent notification dot on the toolbar's Flashcards button whenever flashcards are detected anywhere in the open document.
  - **Fixed Flashcard Re-queuing Count (`Again [1]`)**: Re-queuing a missed card now rotates it to the back of the remaining queue in-place instead of appending duplicate clones, keeping total deck counts accurate and preventing duplicate entries in Anki exports.
  - **Fixed Flashcards Modal Header Layout**: Resolved an issue where the `Refresh`, `Export Anki`, and `Close` buttons could overlap the modal title, and added dedicated scroll containers for long Markdown questions and answers.

### Fixed
- Textboxes are now rendered on top of screenshots added in the PDF page.
- Screenshots and snips are now correctly exported
- Overall code improvement

## [1.2.1] - 2026/11/06 

### Added

- **Fullscreen outside slideshow.** `F11` (configurable in Settings → Keybindings, also available in
  the Command Palette) toggles fullscreen in every view mode. The window command is now sent only when
  the wanted state changes, and changes made from outside (e.g. a Hyprland keybinding) are followed,
  so fullscreen works in tiling compositors.
- Key `C` toggles between Continuous and Single Page view (configurable, also in the Command Palette).
- **Syntax highlighting for many more languages** in fenced code blocks (C/C++, Java, Go, JavaScript,
  Python, Ruby, PHP, SQL, shell, Haskell, Lua, Scala, ... through syntect). Common aliases such as
  `ts`, `tsx`, `jsx`, `kotlin`, `zsh` or `postgres` map to the closest available syntax.

### Fixed

- Closing a PDF to go back to the home screen left the document marked as open: the per-document
  lock was never released, so the file still counted as open (other Lapis windows refused to open
  it and its storage cleanup actions stayed disabled). The lock is now released on close.
- Zoom with the mouse wheel / trackpad is anchored to the cursor position again in Single Page mode.
- Switching from continuous to single page now correctly update the texture of the page.

## [1.2.0] - 2026/11/05

### Added

- **Windows support (x86_64).** Lapis now builds and runs natively on Windows 10/11.
  - Windows installer (Inno Setup): per-user install without UAC, Start menu entry,
    "Open with" integration, optional default-PDF association, and optional downloads of
    the Parakeet transcription model and of ffmpeg. The Microsoft Visual C++ runtime is
    fetched from Microsoft when missing. No third-party binaries are bundled.
  - `install.ps1`, the Windows counterpart of `install.sh`
    (`install`, `local`, `update`, `model`, `ffmpeg`, `uninstall`).
  - Application icon embedded in `lapis.exe` and used for the window; no console window
    is shown, and crashes are written to `crash.log` in the data folder.
  - GitHub Actions workflow that builds the Windows installer and a portable zip.
- **Stable document identity.** Every PDF with saved notes now carries a unique ID inside
  the note block appended to the file. Local data (notes backup, audio/media folder,
  original-PDF copy) follows the document when it is moved or renamed, or opened on another
  machine. A copy of a PDF made on the same machine gets its own identity.
- **Revision tracking for notes.** Each save records a revision, so the most recent version
  of the notes is always the one that is loaded.
- **Conflict safety net.** When two versions of the notes differ, the one that is not used is
  kept as `notes/<id>.conflict-<timestamp>.bak` (the latest five are retained).
- **Choose what to export.** The PDF export can now contain annotations only, notes only, or
  both (Settings → System & Export → PDF Export → Export content). The FILE menu button shows the
  current mode and the output file is named accordingly (`_annotated`, `_notes`, `_annotated_notes`).
- `ffmpeg` is looked up next to the Lapis executable (or via `LAPIS_FFMPEG`) before falling
  back to `PATH`.

### Changed

- **Single data folder.** Everything now lives under `lapis/`; notes backups moved from
  `lapispdf/notes` to `lapis/notes`. The old folder is migrated automatically on first run.
- **Per-platform locations.** Linux is unchanged (`~/.config/lapis`, `~/.local/share/lapis`).
  On Windows, settings live in `%APPDATA%\lapis` and large data (transcription models, audio,
  caches) in `%LOCALAPPDATA%\lapis`.
- Local data is no longer keyed by a hash of the file path. Existing data is migrated to the
  new document ID the first time each PDF is opened.
- On launch, a file path passed on the command line may now contain non-UTF-8 characters.
- **PDF export keeps the original pages.** Pages without notes are now the original pages (same
  size, resolution, selectable text, links and bookmarks, no borders), with the annotations drawn on
  top. Pages with notes show the slide on the left at its original size, without margins, and the
  notes on the right, using the slide width set in the settings. Files that cannot be processed this
  way (encrypted or damaged) fall back to the previous rasterised export.
- The user guide moved to `docs/USER_GUIDE.md`; the README gained Windows instructions, a technical
  overview and an updated roadmap.
- Minimum supported Rust version is now 1.89.

### Fixed

- Notes edited on another machine (or by another copy of the app) could be silently ignored
  in favour of an older local backup, and notes deleted elsewhere could reappear. The newest
  revision now wins, and the PDF is brought back in sync when it was behind the local backup.
- Local data could become orphaned after a Rust toolchain upgrade, because the path hash it
  was keyed on is not guaranteed to be stable across compiler versions.
- Image paths with backslashes (Windows) no longer break Markdown image links, and screenshots load
  on Windows.
- PDF export used fixed stroke widths: pen, line, shape and underline widths now match the width
  used in the app.
- PDF export drew highlights and occlusion tapes as outlines: highlights are now translucent fills
  and tapes are opaque boxes, as on screen.
- PDF export lowered the resolution of every page; pages are now kept as vector content.

### Compatibility and upgrade notes

- Files and data created by previous versions keep working: they are migrated automatically
  and nothing needs to be done manually.
- Migration moves files instead of copying them. To be able to return to 1.1.x, back up
  `~/.local/share/lapis` (and `~/.local/share/lapispdf`) before the first launch of 1.2.0.
- Versions before 1.2.0 ignore revision and document ID information. If a PDF is edited with
  an older version on another machine, its changes to pages that already have notes in the
  local backup may be ignored by 1.2.0. Update all your machines.
- A PDF without saved notes does not carry an ID: moving it before saving any note
  disconnects its audio and original-PDF copy.
- Deleting *all* notes of a document is not propagated to other machines.
