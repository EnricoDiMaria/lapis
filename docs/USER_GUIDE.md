# Lapis User Guide

> Back to the [README](../README.md): installation, keyboard shortcuts, technical overview and roadmap.

This guide explains how to use the main Lapis features, from opening a PDF to building a complete study workflow.

## Contents

1. [Opening a document](#1-opening-a-document)
2. [PDF Viewing Modes](#2-pdf-viewing-modes)
3. [Split View](#3-split-view)
4. [PDF Night Mode](#4-pdf-night-mode)
5. [Page Navigation](#5-page-navigation)
6. [Annotation Tools](#6-annotation-tools)
7. [Custom Study Pages](#7-custom-study-pages)
8. [Markdown Notes](#8-markdown-notes)
9. [Spellchecking and Dictionaries](#9-spellchecking-and-dictionaries)
10. [Lecture Audio Workspace](#10-lecture-audio-workspace)
11. [Offline Lecture Transcription](#11-offline-lecture-transcription)
12. [Voice Memos](#12-voice-memos)
13. [Flashcards & Active Recall](#13-flashcards--active-recall)
14. [Search & Command Palette](#14-search--command-palette)
15. [Settings & Customization](#15-settings--customization)
16. [Importing and Exporting Notes](#16-importing-and-exporting-notes)


## 1. Opening a document

Start by opening a PDF through the **Open PDF** action or by dragging a PDF into the application.

<p align="center">
  <img src="images/01-open-document.png" alt="Opening a PDF document in Lapis" width="85%">
</p>

Invalid, empty, or password-protected PDFs are rejected without closing the current document. Unlock password-protected PDFs before opening them.

Once a document is loaded, Lapis provides a workspace containing the PDF viewer, navigation controls, annotation tools, notes, and study features.

The current document is the context for your work: notes, annotations, bookmarks, and associated audio information are organized around its pages.

### Lapis Tutorial

On the first visit to Home, new users see a **New to Lapis?** popup. Choose **Open tutorial** to open a real PDF with examples, or choose **Skip**. Pick a topic from the contents or the Outline. Each walkthrough links to the relevant section of this guide. The PDF works offline, and the transcription tools themselves require the Parakeet model.

The **Tutorial** button beside Settings starts a fresh practice session every time. You can annotate the PDF and edit its sample notes and sketches. Lapis clears those edits when you close the tutorial. To keep your work, export it to a folder of your choice.

### Saving your work

Use the Save action or its keyboard shortcut to save notes and annotations. PDF commits run on a background worker. The workspace stays visible and editable while saving, with toast-only feedback. Closing or switching waits for all current edits to be committed. Inserting, deleting, reordering or compacting PDF pages is temporarily unavailable during the commit. Page insertion, deletion and reordering also wait until audio recording or transcription has finished. If a PDF commit fails, retry, keep working, or continue with the local backup only when the backup was successfully written.

If another program changes PDF annotations while the document is open, Lapis imports the changes before saving and shows a notice. Untouched native annotations retain their original PDF properties. Compacting the PDF history also imports changes and asks you to compact again.

Page changes require a current local backup. If the PDF changed outside Lapis, save to merge the changes before retrying the page edit. Lapis asks before rewriting a digitally signed PDF because the rewrite invalidates the signature. Deleting a custom page with a sketch or voice memo requires confirmation. If Lapis is interrupted while updating the audio index for a page change, it can recover the page links when you reopen the document.

Lapis stores document data locally and associates it with the PDF. A local backup is also maintained by the document-data storage system.

When moving a PDF to another computer, remember to consider its associated Lapis data as well.

### When another program edits your PDF

Some editors rewrite a PDF and drop the data Lapis stored inside it. Your local backup is still matched to the file:

| What happened to the PDF | What Lapis does |
| :--- | :--- |
| Changed, same name and folder | Restores your notes automatically |
| Renamed or moved, content unchanged | Restores your notes automatically |
| Renamed or moved **and** stripped | On first open, offers backups with the same file name or page count |

If you chose **Not now**, open the file menu and choose **Restore notes from backup…**. It lists every backup whose PDF is gone, and is available while the open PDF has no notes, sketches or bookmarks. The restored backup takes precedence.

Matching needs the local backup, so it works only on the computer where you wrote the notes. If you keep the old file and open an edited, stripped **copy** under another name, the backup still belongs to the old file and is not offered.

### Fast scrolling and large PDFs

While a page is still rendering you see a blurry preview of it, which turns sharp in place. If even the preview is not ready, a blank page with its number appears, so you always know where you are.

Previews are made in the background for the visible pages first, then for nearby ones (up to 48 behind and 112 ahead). Jumping elsewhere moves that window with you. The preview and sidebar thumbnail cache is shared and limited to 64 MB, and the farthest pages are dropped first. Previews are kept in memory only.

### Resizing the side panels

Resizing either panel keeps the line at the top of the view where it is, in continuous, single-page and two-page views, even when the page is resized to fit the new width. Near the end of a document there may not be enough page left to hold that line at the top; it returns there when you resize back.

### Swapping the side panels

Open **Settings → Workspace → Panels** and turn on **Swap side panels** to put **Notes / Sketch** on the left and **Thumbnails / Outline** on the right, for example if you draw with your left hand. Their top bar buttons move with them, and each panel keeps its width. The slideshow notes panel follows the same setting. A Notes panel placed under the page in a tall window stays there.

### Stylus eraser

Turn a pen that has an eraser end upside down and Lapis selects the **Eraser** on the page and in the sketch, with its usual cursor. Flip it back and your previous tool returns with its color and settings. If you pick another tool while the pen is inverted, that choice is kept.

| System | When it switches |
| :--- | :--- |
| Wayland | As the eraser end comes into or leaves the pen's range |
| Windows (Windows Ink) | When the pen is inverted or erasing, and when it leaves range |
| X11 | On the eraser's first movement; back on the next movement of the nib or mouse. The driver must list a device whose name contains "eraser" |

macOS is not supported.

### Thumbnail size

Drag the edge of the left sidebar to resize it. Thumbnails stay compact until their card is twice as wide as the thumbnail. Beyond that they grow with the sidebar, staying at half the card's width and keeping the page's proportions.

### Hiding pages

Hiding or showing any other page leaves you on the page you are reading. If you hide the current page, Lapis moves to the next visible page, or to the previous one when none follows. At least one page always stays visible.

### Read-only PDFs

The top bar shows **Read-only** next to the title when Lapis must not overwrite a PDF:

- the PDF is encrypted, even if its permissions allow some changes;
- the file or its folder is not writable;
- another program has locked it.

You can still write notes and annotate. Everything is kept in the local backup on this computer, so it does **not** travel with the PDF. Closing or switching files does not try to write the PDF, and page changes (insert, delete, reorder) and history compaction are unavailable.

Saving with `Ctrl+S` or **Save Notes** explains why. Choose **Save as copy…** there (or click the badge) to make a new PDF that contains your notes, annotations, sketches and bookmarks. Lapis then continues in the copy. Audio recordings stay with the original.

The copy of an encrypted PDF has no encryption and none of its restrictions. Only make one if you are allowed to. PDFs that need a password to open are still not supported.

### Window size and position

Lapis reopens the way you closed it: maximized, or as a window with the same size. After a maximized session, restoring the window brings back the earlier windowed size. Fullscreen (`F11` or a slideshow) is not restored.

The window position is restored on Windows and X11. **Wayland** (the default on current GNOME and KDE) does not let apps read or set it, so the desktop chooses it. On KDE you can add a window rule for `lapis` with **Position** set to **Remember**.

The window settings are kept in `~/.local/share/lapis/app.ron` on Linux and `%APPDATA%\lapis\data\app.ron` on Windows. Delete that file to return to the default window.

### Per-document layout

Lapis remembers, for each document, the page, zoom, view mode, and the size of the notes panel (side, bottom, or Slideshow + Notes). Reopening a file restores them. Slideshow modes are not restored; the document reopens in the mode you started the slideshow from.

Hidden pages, bookmarks, night mode, the Split View pane and the pen, eraser and spellcheck choices of a document are remembered too. They are kept for every document, not only the recent ones, and clearing the recent files list does not remove them.

**Hidden pages, bookmarks and the document's pen, eraser and spellcheck choices are also saved inside the PDF** when you save or close it, so they come along when you copy or send the file. Anyone who opens that PDF in Lapis sees them. The page you were on, zoom and layout stay on your computer.

Renaming or moving a PDF keeps all of this. For a PDF that has no Lapis data saved inside it, the file must be byte-for-byte unchanged since Lapis last closed it, and no longer exist at the old location. While the original is still there, a copy gets only what is saved inside the PDF.

---

## 2. PDF Viewing Modes

The View Mode menu offers five ways to work with a document.

<p align="center">
  <img src="images/02-view-modes.png" alt="PDF Viewing Modes menu" width="75%">
</p>

### Single Page — `Alt + 1`

Displays one page at a time. Scroll up or down over the PDF to move to previous or next pages. Larger wheel movements or trackpad swipes advance multiple pages, including native scroll momentum. The mouse-wheel speed in Settings → Workspace → Page scrolling also adjusts page-turn sensitivity. If the page is taller than the viewport, scroll within it first, then scroll again at the corresponding edge to turn the page. A new page opens at its top. Ctrl + wheel still zooms, and scrolling over the notes panel does not turn the PDF page.

Use this mode when you want to concentrate on a single page, annotate it, or read its associated notes.

### Continuous Scroll — `Alt + 2`

Displays pages in a vertical sequence.

This is useful for reading longer documents without manually changing pages.

Press `C` (when not typing) to toggle between Continuous Scroll and Single Page. The key can be changed in
**Settings → Keybindings**. Switching keeps your scroll position within the page.

### Two-Page Book View — `Alt + 3`

Displays two pages side by side, simulating an open book.

The Book mode supports two page arrangements:

- **Pair (1,2):** starts with pages 1 and 2 together.
- **Cover (2,3):** treats the first page as a separate cover and pairs pages 2 and 3.

When already in Book mode, selecting the mode again toggles between these arrangements.

### Slideshow — `Alt + 4`

In both slideshow modes the pointer hides after it has rested for 2.5 seconds, and returns as soon as you move it, click or scroll. It stays while a menu or dialog is open, and the laser pointer is never hidden.

Turns the PDF into a presentation view.

The document is displayed as a sequence of pages, making it suitable for presenting lecture material or reviewing pages without the normal reading interface.

Use the available navigation controls or keyboard shortcuts to move between pages. The slideshow interface also provides an Exit control.

In either slideshow mode, move the pointer to the bottom center to reveal the **Laser Pointer** toggle. The cursor becomes a red spot over the page. Drag or hold the drawing shortcut to leave a short trail.

### Slideshow + Notes — `Alt + 5`

Combines the presentation view with the notes workspace.

The notes header identifies which page the notes belong to. Use the pin to hold those notes while moving through the document. Move the pointer to the top to reveal **Exit**, or press `Esc`. The Notes panel opens when you return to a reading view.

### Fit PDF and Notes Layout — `Alt + F`

Double-click the divider between the PDF and the right notes panel, press `Alt + F` (configurable in **Settings → Keybindings**), or select **Fit PDF and Notes Layout** in the Command Palette. This fits the page or book spread to the largest available size while keeping the notes panel usable, then gives the remaining width to the notes panel. You can drag the divider afterwards or repeat the action after resizing or changing pages. The action is available in Slideshow + Notes and in reading modes with the right notes panel open and Split View disabled. The regular **Fit Page** option in the zoom menu, or `F` when you are outside a text editor, fits the PDF without moving the divider.

### Fullscreen — `F11`

Any view mode can be shown fullscreen, not only the slideshow modes. Press `F11` (or use
**Toggle Fullscreen** in the Command Palette) to enter or leave fullscreen. The shortcut can be changed in
**Settings → Keybindings**.

### Auto-hide topbar — `Alt+T`

The topbar can hide itself to give the page the full window height. Turn auto-hide on or off with `Alt+T` (also **Toggle Topbar Auto-hide** in the Command Palette; the shortcut can be changed in **Settings → Keybindings**), or with **Settings → Appearance → Topbar → Auto-hide topbar**. The choice is saved, so Lapis opens the way you left it.

- **Auto-hide off (default):** the topbar is always visible.
- **Auto-hide on:** the topbar is hidden. Move the pointer to the edge of the window where the topbar sits (the top by default, or the bottom) to reveal it. It appears as an overlay (except when space is reserved for a same-edge annotation toolbar), and stays while the pointer is over it, while a menu or popup opened from it is open (the File menu, zoom, page and overflow menus, right-click menus such as the blank-page styles, bookmarks, search), or while you are typing in its page box. It hides again shortly after you move away. Pressing a mouse button elsewhere (drawing, dragging) never reveals it.
- When both horizontal bars share an edge, the revealed topbar stays outermost. The annotation toolbar moves directly inward (below the topbar at the top, above it at the bottom) and the workspace temporarily reserves space for both bars so neither covers the PDF canvas. On opposite edges, the annotation toolbar stays in place.

Fullscreen also works in tiling compositors such as Hyprland. If you leave fullscreen with a compositor
keybinding, Lapis follows that change instead of forcing fullscreen back. In the slideshow modes `F11` has no
effect: press `Esc` to exit them.

---

## 3. Split View

Split View displays two PDF pages side by side.

Enable it using the **Split View** toolbar action.

<p align="center">
  <img src="images/03-split-view.png" alt="Split View side by side" width="85%">
</p>

This is particularly useful when:

- Comparing two pages.
- Reading a diagram alongside its explanation.
- Referring to an earlier page while annotating the current one.

Both displayed pages can be used as part of the annotation workflow.

---

## 4. PDF Night Mode

Use the **PDF Night Mode** toolbar button to toggle the PDF's dark viewing treatment.

<p align="center">
  <img src="images/04-night-mode.png" alt="PDF Night Mode comparison" width="85%">
</p>

This changes the PDF viewing appearance without requiring you to modify the original document.

It is useful for studying in darker environments or when a bright PDF background is distracting.

---

## 5. Page Navigation

Lapis provides several ways to navigate through a document.

### Page thumbnails

Use the thumbnails sidebar to navigate visually.

Selecting a thumbnail takes you to the corresponding page. In Single Page mode, Lapis prefers the destination thumbnail while a full render is pending, or keeps the last page image visible until the destination is ready. The retained image is not an annotation target.

### Document outline

The Outline sidebar shows the PDF's built-in sections and subsections. Use the arrow next to a section to expand or collapse it. Click a section title with a page destination to navigate there.

### Bookmarks

Use the Bookmark action to add or edit a bookmark for the current page.

Bookmarks make it easier to return to important pages, formulas, or sections.

### Keyboard navigation

You can move between pages using:

- Left / Right Arrow when a text field is not focused.
- `K` / `J` when a text field is not focused.
- `PageUp` / `PageDown`.
- The configurable global previous/next page shortcuts.

The configurable Alt-based navigation shortcuts are also available inside the notes editor. Single-letter workspace and annotation shortcuts are disabled while typing.

---

## 6. Annotation Tools

Lapis includes a collection of annotation tools for marking up PDF pages.

<p align="center">
  <img src="images/06-annotation-tools.png" alt="Annotation toolbar and tools" width="85%">
</p>

- Select tools from the annotation toolbar, available as a horizontal bar at the top or bottom, or a vertical rail on the right. Choose its placement in **Settings → Tools & Study → Annotation toolbar**. Closing either bar returns to Cursor / Select by default; change this in **Settings → Tools & Study → Annotation toolbar** if you prefer to keep the active tool.
- The horizontal toolbar gives color swatches priority over shape and stroke-width controls. Open **Annotation options** for colors or stroke width when those controls move into the popup. Select **Shapes** to open its picker when the shape buttons are hidden. Very narrow toolbars place secondary tools under **More annotation tools**. Scroll the vertical rail when the window is short.
- The PDF toolbar's **Undo** and **Redo** buttons act on the current PDF page. The Sketch toolbar's buttons act on the page open in Sketch.
- Right-click an unselected area of the PDF canvas to open the radial tools menu when enabled. Right-click a radial item to apply it **without closing the menu**, or left-click to apply it and close the menu. A small image-paste button appears beside the main radial menu only when a clipboard image is available.
- **Choose its entries** under **Enable Quick Radial Tools Menu on canvas** in Settings: tick the tools and the paste button to show. Tape, Snip and Laser are off by default. The choice applies to all documents, and hidden tools stay available on the annotation bar and by shortcut.
- Right-click selected PDF text to open a **Copy** context menu instead of the radial menu.

> Hold Spacebar and move the pointer to draw without clicking on the PDF canvas. On laptops, you may need to disable your OS’s “Disable touchpad while typing” setting.

### Annotation colors

The pen, highlighter, textboxes, underline, shapes and occlusion tape each remember their last-used color for each file. The default pen color is blue and the default highlighter color is yellow. Choose a swatch in any annotation toolbar or the radial menu before or after choosing a tool. The chosen color stays pending until you create an annotation; only that tool then remembers it. Switching tools without drawing does not change their remembered colors. To recolor an existing textbox, use its own color popup instead of the global palette.

The PDF canvas shows a thin hollow ring for the pen, a small chisel-tip mark for the highlighter, and a thin crosshair with a tool glyph for other drawing tools. Colored cursors reflect the selected annotation color. The topbar annotation tools icon also reflects the active tool. Native text, link and resize cursors remain available.

### Cursor

Use the Cursor tool to interact with existing content and annotations without drawing a new mark. Press `V` when not typing to return to Cursor / Select, even if the annotation toolbar is closed. The other annotation tools also have single-letter defaults; see [Keybindings](#keybindings) for the full list. All these shortcuts can be changed or disabled in **Settings → Keybindings**.

### Pen and eraser sizes

**Screen size or page size.** A size can stay the same on screen (px) or on the page (pt). Choose per family in **Settings > Drawing**:

| Tools | Default | What it means |
|---|---|---|
| Pen | Same on screen | Zoom in to write finer on the page |
| Eraser | Same on screen | Covers the same visible area at any zoom |
| Lines, arrows, rectangles, circles, underlines | Fixed on the page | The same width on paper at any zoom |
| Text | Always fixed on the page | Font size in points, 2 to 144 |

The size is converted when you draw and stored in page units, so zooming later never changes an existing mark. "px" means device pixels: on a display scaled to 200 %, the same number looks half as wide as at 100 %. A click with the Text tool makes a box 240 device pixels wide at the current zoom. Highlights and tape are boxes you drag, so they have no size setting.

The eraser cuts out only the part of a pen stroke that it passes over; other items are removed whole. Turn on **Eraser removes whole strokes** to remove the entire stroke.

**Settings > Drawing** sets the default pen width and eraser size for all documents. Changing either one on the annotation bar (or the eraser size in Sketch) applies to the open document only. The **↺** button on the bar, or **Use the global sizes here** in Settings, returns the document to the defaults.

### Select, move and copy

Choose the **Select** tool on the annotation bar, or press `Q`. The Sketch toolbar has the same tool.

- **Select:** click a drawing, or drag a box over several. `Shift` + click adds or removes one. In a box, a drawing counts when its centre is inside.
- **Move:** drag the selection, or drag any unselected drawing directly. Drawings stay within the page.
- **Resize:** drag a corner or edge handle. The aspect ratio is kept; hold `Shift` to stretch freely. Line width stays the same. The font size of a text box scales with it; with `Shift`, it follows the height, so dragging a side edge only changes the width.
- **Rotate:** drag the round handle. The angle moves in steps of 15°; hold `Shift` to rotate freely. A rectangle turned to any angle other than a quarter turn becomes a pen stroke with the same outline. Text, pictures, highlights, underlines and tape stay upright: in a group they move around the centre, and alone they have no rotate handle. A circle stays round.
- **Scrolling while dragging (sketch):** drag a selection, a handle or a selection box to an edge of the canvas, or past it, and the canvas scrolls with it. The farther out, the faster; move back inside or release to stop.
- **Copy, cut, paste, delete:** `Ctrl + C`, `Ctrl + X`, `Ctrl + V`, `Delete`. Right-click (or long-press) a drawing for the same actions; on empty space this opens the radial menu, which also has a Select entry and, after a copy, a paste button. `Esc` clears the selection.

Paste works between pages, between documents, and between the page and the sketch, keeping the size in points. `Ctrl + V` pastes at the pointer while the Select tool is active and the last thing you copied was a drawing; otherwise it pastes images and text as before. Highlights, underlines and tape cannot go into the sketch, and pasted pictures stay within their own document. `Ctrl + Z` undoes a move, cut, paste or delete.

The selection tool covers pen strokes, shapes, text boxes, highlights, underlines, tape and pictures. It does not move text that belongs to the PDF itself.

### Dragging the page with a pen

With the Cursor tool, dragging the PDF page with a pen or finger shows a grabbing hand. Some systems hide the pointer while the pen touches the screen; Lapis cannot override that.

If fingers on your tablet scroll the opposite way from your laptop touchpad, turn on **Settings > Page scrolling > Reverse finger scrolling**. It applies to finger drags on the PDF page and Split View, not to the pen. Leave it off on a touchscreen, where the page should follow your finger.

### Focus follows the pointer

The first click or pen tap on the page or the sketch acts at once: you never have to click first to "activate" an area. Tool shortcuts act on whichever of the two the pointer was last over. Only the visible part of the page counts, even when a zoomed page continues behind the side panel.

The one exception is an open menu, popup or radial menu: with a drawing tool, the first press on a canvas only closes it.

The **notes editor** takes the keyboard when you click in it, not when you hover over it. Moving the pointer elsewhere does not interrupt you. When the PDF changes page, by scrolling or any page control, the notes follow, even while you are typing: you carry on at the end of the new page’s note, and `Ctrl + Z` there cannot bring back text from the previous page. **Lock** the notes to keep one note open while you move through the PDF.

When you drag a text selection to the top or bottom edge of the notes, or past it, the notes scroll and the selection grows with them. The farther out the pointer is, the faster they move; bring it back inside or release the button to stop.

### Highlight and underline on text

On a page with selectable text, drag over the words with **Highlight** or **Underline**. The mark follows the text, over as many lines as you select on that page, and is saved as standard PDF highlight and underline annotations that other viewers understand. One drag is one undo step; each line is a separate mark, so the eraser and the Select tool work line by line.

The tools draw freely, as a box or a straight line, when the page has no text layer (a scan without OCR), when you start the drag away from any text (more than about a line's height), or when you turn off **Highlighter follows the text** or **Underline follows the text** in **Settings > Drawing**.

### Changing tool while drawing

Choosing the tool you are already using does nothing to the stroke in progress. Choosing another one saves what you have drawn as one undo step; lift the pen or button before using the new tool.

### Hold to snap

While drawing with the pen or mouse, on a page or in the sketch, keep the pointer still for half a second before releasing:

- A nearly straight stroke becomes a **line**. Keep holding and move to aim its end. It settles on horizontal, vertical or 45° when close; hold `Shift` to force those angles.
- A closed or nearly closed stroke becomes a **rectangle or square**, **circle or ellipse**, or **triangle**, fitted to what you drew.

A stroke that is not clearly one of these, or is very small, stays as drawn. A snapped shape is one undo step and can be selected, moved and erased like any other. Turn this off with **Hold still to snap lines and shapes** in **Settings > Drawing**.

### Tool settings per file

Colors, pen and eraser size, shape, text size and style, and the sketch’s color, thickness and paper that you pick while working are remembered for that file only, and saved with it like your hidden pages. A file without its own choices starts from the defaults. Opening another file also puts the Cursor tool in hand on the page and the pen in the sketch.

Only **Settings > Drawing** changes the defaults. **Use the defaults in this document** there drops the open file’s own colors, shape, text style and sketch settings; pen and eraser sizes have their own button.

### Draw / Pen

Create freehand annotations directly over the PDF.

The drawing system supports smoothed strokes, making handwritten annotations easier to read.

### Highlight

Emphasize important portions of a page.

Use it to mark definitions, key sentences, or important regions of a diagram.

### Underline

Draw underlines to emphasize specific text or visual elements.

### Shapes

Create geometric annotations, including:

- Rectangles
- Circles
- Lines
- Arrows

Use these to highlight regions, connect concepts, or explain diagrams.

### Text Box

Place text annotations directly on a PDF page.

This is useful for short explanations, labels, and reminders that should remain visually attached to the page.

In other PDF viewers a text box is fitted to its text and keeps its background, color and size relative to the page. Underline and strikethrough markers are not shown there and a leading `- ` appears as a bullet. If you edit only its text in another viewer, the box keeps its background, bold and italic when you reopen the PDF in Lapis.

### Crop an image

Select a pasted image with the Cursor tool. Click **Crop** to the left of **Delete**, then drag any edge inward and release to crop. Drag more edges if needed, then press `Esc` or click **Crop** again to leave crop mode. Use `Ctrl+Z` to undo a crop.

### Eraser

Remove annotations from the page.

### Occlusion Tape — Active Recall

Occlusion Tapes cover selected regions of a page.

They are designed for self-testing: cover a formula, label, definition, or diagram component, then try to recall the hidden information before revealing it.

- **Reveal:** press the **Peek** button in the middle of the tape (only an eye on small tapes).
- **Cover again:** press the eye button above the tape’s top right corner.
- **Delete:** move the pointer over the tape and press the **✕** above its top left corner, or select it with the Select tool and press `Delete`. `Ctrl + Z` brings it back.

Pressing these buttons never draws, whichever tool you hold. The eraser leaves tapes alone, so you can write and erase underneath them.

The Settings panel also provides actions to:

- Cover all tapes for quiz mode.
- Reveal all tapes.

This makes it possible to turn annotated lecture pages into interactive recall exercises without creating separate flashcards.

### Snip Tool

The Snip tool captures a selected rectangular region of the current page.

To use it:

1. Select the Snip tool.
2. Drag over the region you want to capture.
3. Complete the selection.
4. Lapis saves the crop and inserts a Markdown image reference into the notes associated with that page.

This is useful for copying diagrams, equations, charts, and other visual elements into your study notes.

### Laser Pointer

The Laser tool provides a temporary visual pointer for presentations.

Use it to draw attention to a particular area of the current page without creating a permanent annotation.

### Textbox controls

Select a textbox to show its compact glass toolbar. Use **Edit** / **Done** at the right edge to start or finish typing, drag the grip to move the box, and drag its corner handle to resize it. Click **Aa** for bold, italic, underline, strikethrough, and list controls in a glass popup. Click the color circle to open the same swatch palette as the vertical annotation toolbar. Both popups use the toolbar’s glass style. Choosing a swatch applies the color and closes the palette. Font-size and formatting controls can receive focus while editing. Press `Esc` to close an open color palette, finish editing, or deselect the box.
The copy icon between Delete and Edit/Done copies the whole textbox, including its inline formatting markers but excluding its internal background marker.

While typing in a textbox or the Markdown editor, undo and redo use the focused text editor's history. After you leave a PDF textbox, **Undo PDF Annotation** can undo its text edit as one step.

---

## 7. Custom Study Pages

Lapis can insert additional pages into a PDF document.

Use the **New Page** toolbar button to insert a page after the current page.

<p align="center">
  <img src="images/07-custom-pages.png" alt="Custom study page styles" width="80%">
</p>

A normal click inserts a page using this file’s style. Right-click the button to pick another one: that choice becomes the file’s own default for the pages you add later, including after reopening it. It is saved with the PDF, like hidden pages and bookmarks.

Files where you have not picked a style use the default in **Settings**. There, **Use the global style here** makes the open file follow it again.

The styles are:

| Style | Description |
|---|---|
| Ruled | Traditional horizontal writing lines. |
| Dotted | Subtle dots for flexible handwriting and diagrams. |
| Grid | Regular square grid for diagrams, calculations, and structured notes. |
| Blank | Completely empty page. |

The current default style is marked in the page-style menu.

You can also change the default style in **Settings → Workspace → Pages & presentation**.

Custom pages are useful for adding handwritten-style notes, calculations, diagrams, or additional explanations between existing PDF pages.

---

## 8. Markdown Notes

Each PDF page can have its own Markdown notes. The Notes toolbar button shows a notification dot when the current PDF page contains text notes or a non-empty sketch.

Use the notes panel to write explanations, summaries, formulas, and study material associated with the current page.

### Edit mode

Edit mode provides the Markdown writing area.

You can use Markdown syntax to structure your notes with:

- Headings
- Bold and italic text
- Lists
- Numbered steps
- Links
- Code blocks, with syntax highlighting for many programming languages (use a fenced block such as
  ```` ```python ````, ```` ```cpp ````, ```` ```js ````, ```` ```sql ```` ...)
- Mathematical expressions

### Preview mode

Switch to Preview to see the formatted result rather than the raw Markdown source.

Use the Edit / Preview shortcut to switch between the two modes. In **Edit**, right-click selected text for **Copy**, **Cut**, and **Paste**; without a selection, the menu offers **Paste**. In **Preview**, right-click selected text for **Copy**. Clipboard actions use the system clipboard.

### Sketch

The **Sketch** tab, to the left of Edit and Preview, is a scratchpad attached to the current page, for
diagrams, quick calculations or anything that is easier to draw than to type. Each PDF page has its own
sketch, and it follows the note page shown in the panel header. Only the strokes and the background are saved,
like notes.

<p align="center">
  <img src="images/08-sketch-canvas.png" alt="Sketch canvas in notes panel" width="85%">
</p>

The canvas fills the whole panel below its toolbar and grows as you draw, so there are no page edges and it
works the same in a narrow side panel and in a wide bottom panel (moving the panel never changes what you
drew, it only shows a different part of the canvas). To move around use the **hand** tool, drag with the middle
mouse button, or scroll with the wheel / trackpad. The canvas never scrolls on its own while you are drawing.

**Auto-pan:** end a stroke near the right or bottom edge and pause for a moment, and the canvas glides to make room. Starting another stroke, clicking or scrolling cancels the movement. To turn it off, open **Settings** and switch off **Auto-pan the Sketch canvas**, next to the Sketch tab option.

A thin scroll bar at the edge shows where you are and whether there is more canvas. `Ctrl + wheel` or
pinch zooms around the cursor.

Hold **Spacebar** and move the pointer to draw in the Sketch canvas without clicking. Release Space to finish the stroke. This works with the pen, shape tools, and eraser; the hand and text tools keep their normal interaction.

**Shortcuts and pointers:** shortcuts act on whichever you used last, the sketch or the PDF page. After you click in the Sketch canvas or its toolbar:

- The cursor, select, pen, eraser, text, rectangle, circle, line and arrow shortcuts change the sketch tool (the cursor shortcut selects the hand). Highlighter, underline, snip and tape do not exist in the sketch, and their shortcuts change nothing.
- `Ctrl + Plus`, `Ctrl + Minus` and `Ctrl + 0` zoom the sketch.
- The radial menu and the command palette choose sketch tools too.

Move the pointer over the PDF page, or click a tool on the PDF annotation bar, to send shortcuts back to the page. Drawing tools show the same pointers as on the page. Every drawn pointer has a black and a white rim, so it stays visible on light and dark surfaces.

**Toolbar:**

- **Tools:** hand (moves the canvas), pen, eraser, line, arrow, rectangle, circle and text. The eraser removes
  whole strokes; the text tool creates a box where you click (click it again to edit it).
- **Colors and sizes:** six colors and four sizes, which also set the text size. In a very narrow panel they
  collapse into a single button.
- **Undo / Redo:** the Sketch toolbar uses the sketch page's history, including when the notes panel is locked to a different page. Outside a text editor, `Ctrl + Z` and `Ctrl + Y` use Sketch history after you point at or use that sketch.
- **Menu (`…`):** the background (blank, ruled, grid, dotted) for this page, zoom and *Clear sketch*
  (which can be undone).

Sketches are saved with the document and move with their page when you insert, delete or reorder pages. They are
included in the PDF export together with the notes: to the right of the page if the page has no notes, under the
notes if these are short, otherwise on a page right after the page and its notes.

If you do not need them, turn the tab off in **Settings → Workspace → Notes panel → Enable Sketch**; your sketches are
kept and the tab (and the sketches in exports) come back when you turn it on again.

### Unicode and multilingual text

The interface uses **Inter** and notes use **Bitstream Charter**, with real bold and italic in Preview, with Noto Sans Math and Noto Sans Symbols 2 for math and symbols; code stays in a monospaced font. Edit and Preview use installed system fonts as fallbacks for missing characters, including non-Latin scripts, symbols and emoji. The built-in icons, your selected fonts and the bundled fonts keep priority. Install fonts for any missing script and restart Lapis. Emoji may appear monochrome; complex script shaping, bidirectional layout and combined emoji sequences are limited by the text renderer. This does not change PDF export fonts.

### Mathematical notation

Lapis supports LaTeX-style mathematical notation.

Inline expression:

```markdown
The quadratic formula is $x = \frac{-b \pm \sqrt{b^2-4ac}}{2a}$.
```

Display expression:

```markdown
$$
E = mc^2
$$
```

Use inline mathematics for expressions inside paragraphs and display mathematics for equations that deserve their own line.

### Images in notes

Paste a screenshot or use the browser's **Copy Image** command and paste into the Markdown editor to insert the image at the caret. If the clipboard contains both an image and its URL, Lapis inserts the image once. Copying only the image address pastes the URL as text. Pasting the image over the PDF adds it as an image annotation. The Snip tool can also insert captured page regions into the current page's notes.

---

## 9. Spellchecking and Dictionaries

Lapis includes offline spellchecking in the notes editor.

When spellchecking is enabled, words that are not recognized by the active dictionaries are underlined. Code (fenced blocks and `inline code`) and LaTeX (`$…$`, `$$…$$`) are never checked.

### Correcting a word

1. Locate an underlined word in the notes editor.
2. Right-click the word.
3. Choose one of the suggested corrections.

### Adding a custom word

If a word is correct but not recognized, use **Add to dictionary** in the context menu.

Custom words are stored locally and can be managed through:

**Settings → Dictionaries**

You can also add or remove custom words manually from that section.

### Additional dictionaries

The Dictionaries settings section lets you install full Hunspell dictionaries, including prefixes, suffixes, conjugated forms and inflections. Each language requires **both** a `.dic` word/flag file and its matching `.aff` rules file, with identical filenames before the extension (for example `it_IT.dic` and `it_IT.aff`).

1. Download both files for the language you need. You can get them directly from the LibreOffice dictionary repositories: 
  >    *To prevent the browser from opening the file as raw text, **right-click** on the links below and select **"Save link as..."** (or "Download linked file"):*
   * **Italian:** <a href="https://raw.githubusercontent.com/LibreOffice/dictionaries/master/it_IT/it_IT.dic" download>`.dic`</a> and <a href="https://raw.githubusercontent.com/LibreOffice/dictionaries/master/it_IT/it_IT.aff" download>`.aff`</a>
   * **French:** <a href="https://raw.githubusercontent.com/LibreOffice/dictionaries/master/fr_FR/dictionaries/fr.dic" download>`.dic`</a> and <a href="https://raw.githubusercontent.com/LibreOffice/dictionaries/master/fr_FR/dictionaries/fr.aff" download>`.aff`</a>
   * **German:** <a href="https://raw.githubusercontent.com/LibreOffice/dictionaries/master/de/de_DE_frami.dic" download>`.dic`</a> and <a href="https://raw.githubusercontent.com/LibreOffice/dictionaries/master/de/de_DE_frami.aff" download>`.aff`</a>
   * **Other Languages:** You can find dictionary files for many other languages in the official <a href="https://github.com/LibreOffice/dictionaries" target="_blank">LibreOffice Dictionaries Repository</a>.
   
   Keep each downloaded pair's original matching basenames.

2. Save the pair in the same folder, then open **Settings → Dictionaries → Add dictionary**, selecting both `.dic` and `.aff` files at once (multi-select). You can also select only one file now and add the missing partner later; Lapis warns about incomplete pairs and activates the language only after both files are present.

3. Lapis copies both files into its local dictionary directory and shows the full path to each `.aff` and `.dic` file in the installed dictionaries list. Use the checkbox beside each dictionary, including **English (built-in)**, to enable or disable that language without deleting its files. A word is accepted if any enabled dictionary recognizes it; the five suggestions are ranked across all enabled languages rather than favoring English, with source labels (such as **IT** or **EN**) at the right. Missing accents (for example, `perche` → `perché`) and completions of a cut-off word (`goin` → `going`) come first, then single-letter edits that keep the first letter and your capitalization; inserted spaces or hyphens rank lower, although split suggestions remain available.


A legacy `.txt` word list can still be loaded without affix rules. Dictionaries work offline after installation.

In **Settings > Dictionaries**, spellchecking can be switched off:

- **for all documents**, with **Enable offline spellcheck in Markdown notes (all documents)**;
- **for the open document only**, with **Disable spellcheck for this document**.

Both choices are remembered. The global switch takes priority: while it is off, no document is checked.

---

## 10. Lecture Audio Workspace

Lapis includes an audio workspace for working with lecture recordings.

Open the Audio Lecture Dock using the expandable control at the bottom of the application.

<p align="center">
  <img src="images/10-audio-dock.png" alt="Lecture audio workspace and waveform" width="85%">
</p>

The audio workspace provides access to lecture playback, recording management, waveform navigation, trimming, and transcription.

### Loading audio

Import an existing audio track into the document's lecture workspace.

A successful import replaces the lecture recording and clears its old transcript and page markers. If the operation fails, the previous recording and its study data remain available.

### Recording audio

Use the recording controls to capture a lecture directly from the application.

Once recorded, the audio becomes available for playback and transcription. Closing, switching documents or exiting finalizes an active recording. If conversion fails, the original WAV is retained. Transcription and alignment are cancelled on document changes; partial lecture transcripts already received are kept.

### Playback

Use the audio player to:

- Play and pause the recording.
- Navigate through the recording.
- Follow the current playback position.
- Use transcript timestamps to jump to specific moments.

The Space key can be used for play/pause when the relevant keyboard focus conditions allow it.

### Waveform

Lapis computes a visual waveform from the audio file.

The waveform provides a quick overview of the recording's amplitude and makes it easier to locate relevant portions of the lecture.

### Trimming audio

Use the visual range bar and its drag handles to select a portion of the recording. Lapis saves the new track and associated timestamps before removing the previous track.

This is useful for removing unwanted introductions, pauses, or irrelevant sections.

### Removing silence

The lecture audio tools also include automatic silence removal.

This operation detects sufficiently long silent regions, compacts the recording, and remaps associated page markers and transcript timestamps to the new timeline. A failed update preserves the previous recording and timeline.

Review the operation before using it on an important recording.

---

## 11. Offline Lecture Transcription

Lapis uses Parakeet to transcribe lecture recordings locally.

The transcription process runs in the background and reports its progress.

### Transcribing a lecture

1. Open the Audio Lecture Dock.
2. Load or record a lecture.
3. Make sure the Parakeet model is installed.
4. Start transcription.
5. Wait for the transcription process to complete.

The application processes audio in chunks and builds timestamped transcript segments.

### Page-aware transcript

Lapis can associate transcript segments with individual PDF pages.

The transcript interface can display:

- Segments associated with the current page.
- The transcript for all pages.
- The active segment during playback.

Selecting a timestamped segment moves the audio player to the corresponding moment.

This makes it possible to revisit what was said while a particular page was being discussed.

### Appending transcript to notes

Use the transcript action to append transcript content to the Markdown notes.

This is useful when you want to preserve the spoken explanation alongside your written summary.

### Cancelling transcription

A running transcription can be cancelled.

The application retains the partial transcription produced before cancellation.

---

## 12. Voice Memos

Voice memos provide a way to record additional audio associated with individual PDF pages.

They are useful for:

- Personal explanations.
- Additional comments about a page.
- Questions to revisit later.
- Short spoken summaries.

Voice memos are managed in the audio workspace and remain associated with the page where recording started, even if you navigate before stopping.

### Transcribing a voice memo

Select the memo's transcription action to run Parakeet on that recording.

The resulting text is associated with the memo and its page.

Lecture transcription and voice-memo transcription share the same offline model infrastructure.

---

## 13. Flashcards & Active Recall

Lapis includes a flashcard trainer that extracts supported question-and-answer patterns from Markdown notes.

Open it using the **Flashcards** toolbar button or the corresponding Command Palette action.

<p align="center">
  <img src="images/13-flashcards-trainer.png" alt="A free-recall card in the Flashcards trainer" width="85%">
</p>

The trainer supports free recall and multiple choice. The Flashcards toolbar button can show a notification dot when the document contains flashcards. **Settings → Tools & Study → Active recall** lets you hide the dot while keeping the button visible.

### Creating flashcards from notes

Lapis recognizes supported question-and-answer formats in your notes.

For a free-recall card, write the question and answer on one line.

```markdown
What is the function of mitochondria? :: ATP production through cellular respiration.
```

Use a `Q:` block with one `A:` for a free-recall answer that spans several lines.

```markdown
Q: What is the function of mitochondria?
A: ATP production through cellular respiration.
```

For multiple choice, write each option on its own `A:` line. **The first answer is always correct.** Write the other choices after it, and put a blank line between cards.

```markdown
Q: What is the main role of mitochondria in a cell?
A: Producing ATP
A: Storing most of the cell's DNA
A: Assembling proteins on ribosomes
```

Write cards in any page's Notes. Use **Refresh** in the trainer after editing them. **Help** in the trainer also shows the syntax.

You can use Markdown, fenced code and LaTeX in questions and answers. A marker inside code or math is treated as part of that content. Notes Preview shows multiple-choice cards as callouts with the correct answer and the other choices.

### Reviewing cards

On a free-recall card, think of an answer, then choose **Show Answer** and rate your recall with **Again**, **Good**, or **Easy**.

On a multiple-choice card, the trainer shuffles the choices on each attempt. Click an answer or press its displayed number from `1` to `9` to see whether you got it right. Press `Enter` or click **Next card** to advance. Missed cards return to the end of the queue for another attempt.

### Anki export

Lapis can export supported flashcards to an Anki-compatible TSV file.

Use the **Export Flashcards to Anki (.tsv)** action in the Command Palette.

Import the TSV into Anki for spaced-repetition review. Multiple-choice cards list the shuffled choices on the front and put the correct answer on the back.

### Occlusion-based recall

Flashcards are not the only way to practice active recall.

Occlusion Tapes allow you to hide information directly on the PDF page and test yourself in its original visual context.

---

## 14. Search & Command Palette

Lapis provides two distinct search and command interfaces.

### Global Search — `Ctrl + F`

Global Search searches across multiple types of document content:

- PDF page text.
- Markdown notes.
- Audio transcripts.

Each result shows what it is (Note, Page, Audio with its timestamp, or Memo), its page and the text around the match with your words highlighted. Results update as you type and the first match is shown immediately.

- **Enter** goes to the next result and **Shift + Enter** (or the **↑** / **↓** keys) to the previous one. The previous / next buttons do the same.
- The selected result is highlighted where it lives: on the PDF page, or in the notes editor (selecting a note result switches the notes panel to Edit mode).
- Closing the popup with **Esc**, the close button or `Ctrl + F` resets the search.

This is useful when you remember a concept or phrase but not where it appeared in the lecture.

### Command Palette — `Ctrl + P` / `Ctrl + K`

Open **File → Command Palette** or use the shortcut. Type a command, use the arrow keys to select a result, then press **Enter**. Press **Esc** to close the palette. Type a page number such as `p14` to jump straight to that page.

It includes commands for navigating and launching features, such as:

- Opening Active Recall Flashcards.
- Exporting flashcards to Anki.
- Selecting annotation tools.
- Switching to Book View.
- Opening the Snip tool.
- Opening the Occlusion Tape tool.
- Inserting a new page.

Use the palette when you want to trigger an action without searching through the toolbar or menus.

---

## 15. Settings & Customization

Open Settings to configure the application.

Open **Advanced Settings** to configure the application. It has eight sections, listed in the left column. Every section is laid out the same way: a title with a one-line description, then titled cards that group related options, and a short explanation under each option.

- **Appearance:** theme, interface density and text.
- **Tools & Study:** annotation toolbar, occlusion tape and flashcards.
- **Workspace:** panels, Notes panel, audio, new-page style and Slideshow + Notes.
- **Keybindings:** configurable and fixed shortcuts.
- **Export & PDF:** saving the document and the options of exported PDFs.
- **Storage & Data:** stored documents, PDF history, caches and app state.
- **Dictionaries:** spellcheck, installed dictionaries and custom words.
- **Credits:** application version, license, project links and open-source acknowledgements.

### Tools & Study

- **Annotation toolbar:** show the Annotation Tools button, enable the radial tools menu, switch back to Cursor when closing the bar, choose Horizontal or Vertical Rail, set the horizontal toolbar edge to Top, Bottom, or Follow topbar (default), and set the stroke thickness.
- **Active recall:** cover or reveal all occlusion tapes, show the Flashcards button and its notification dot, open the Flashcards modal and export an Anki deck.

### Workspace

- **Panels:** remember whether the Notes and Outline panels were open when a document is reopened.
- **Notes panel:** allow the panel under the page in a portrait window, and enable the Sketch tab.
- **Audio:** enable Audio notes (voice memos) and Audio Lessons with the audio dock.
- **Page scrolling:** the mouse-wheel speed and the middle-button drag speed. Both work the same in Single Page, Continuous Scroll, the two-page book view and the Split-View pane; Ctrl + wheel still zooms.
- **Pages & presentation:** the default style of new pages and how Slideshow + Notes handles pages without annotations.

### Appearance

On Linux, the title bar is light or dark to match the theme you pick. Desktops such as KDE draw it themselves. GNOME on Wayland does not, so Lapis draws an Adwaita-style bar that follows GNOME's title bar font and window button layout. The bar keeps the standard Adwaita colors, not the palette colors.

If the title bar or taskbar shows a generic Wayland icon, install Lapis with `install.sh` so your desktop can find its icon.

Select one source at the top: **Presets**, **Catppuccin**, or **Custom**. These are alternatives; switching replaces the active palette, and only the selected source’s controls are shown.

Under **Presets**, choose a built-in palette from the **Dark** or **Light** group. Each entry shows its own accent and background colors. Under **Catppuccin**, choose **Latte**, **Frappe**, **Macchiato**, or **Mocha**, then one of its 14 accents. The accent colors match [the official Catppuccin palette](https://catppuccin.com/palette/).

Open **Customize palette** to edit backgrounds, widget states, text, accents, borders, status colors, and corner radius. Editing switches the source to **Custom**. Changes apply immediately and the active theme is restored on restart. Color pickers open above settings; press `Esc` once to close a picker and again to close settings.

To keep a palette while trying other themes:

1. Enter a name in **Custom theme name** and click **Save custom theme**.
2. Select **Custom** and recall it from **Saved custom themes…** whenever you want.
3. To replace that named palette with your current colors, use the same name and click **Update saved theme**.

**Import…** loads a theme JSON file; save it under a name to keep it in the custom-theme menu. **Export…** writes the current theme to a portable JSON file. **Reset default** restores Suite Dark without removing saved custom themes.

Named palettes are stored in `custom_themes.json` alongside the active `theme.json` in the Lapis configuration folder. Selected controls use the full accent with contrasting palette tones throughout the workspace, including Sketch/Edit/Preview, formatting buttons, and toolbars. Catppuccin surfaces retain their official colors; hover and pressed widget text adapts for readability. Custom colors remain editable, so choose text and background colors that work well together.

**Interface density** below the theme section sets how tightly the whole app is packed. **Standard** is the default. **Enlarged**, above it, makes toolbars, panels, menus, icons and interface text about 18 % larger; the PDF zoom and your documents are not affected, and in the fit modes the page fits the space that is left. **Compact** shortens the topbar by about 7 px and the annotation sub-topbar from 36 to 28 px. **Ultra-compact** goes to about 11 px shorter and a 24 px sub-topbar, with smaller icons, swatches and buttons. Both levels also tighten the notes panel header, the sidebar tabs, the split-view header, and the spacing, padding, margins and default text size used by menus, dialogs and settings. The notes text size is not affected; it keeps its own setting. Ultra-compact suits small screens but has smaller click targets. The Notes and Flashcards dots shrink with the bar so they stay uncropped. The choice applies immediately and is remembered.

**Topbar** sets where the topbar sits and when it shows. **Position** moves it to the **Top** (default) or **Bottom** edge of the window; at the bottom its menus, the bookmark popup and the search popup open upwards, and notifications move up to stay clear of it. The annotation toolbar follows by default, but its edge can be set independently under **Tools & Study → Annotation toolbar**. The vertical rail stays on the right edge. **Auto-hide topbar** is described under [Auto-hide topbar](#auto-hide-topbar--altt). The command palette also has **Move Topbar to Bottom / Top**.

Under **Appearance → PDF & notes text**, use **Notes font size** to resize the text in Notes.

**Interface text size** (90 % to 140 %, default 110 %) scales menus, buttons and panels. It does not change your documents, or the notes, which have their own size setting.

Under **Fonts**, the **Interface font** and the **Notes and editor font** are chosen separately: **Load font (.ttf/.otf)…** picks a file and **Reset** returns to Inter or Charter. **Letter spacing** (0 to 1 px, default 0) adds space between the letters of your notes, in the editor, its placeholder and the preview. A file that is not a usable font is refused. A custom font chosen in an earlier version is kept for both. Keep the font file in place so Lapis can load it when you reopen the app.

Use **PDF Dark Mode** in the same section to change how the PDF page is drawn. Change the size of printed notes in **Export & PDF**.

### Keybindings

Lapis supports configurable keyboard shortcuts.

Configurable actions are grouped into **Document & navigation**, **View & zoom**, **Workspace**, and **Annotation tools**. Click a binding and press the new combination (or two keys in sequence for a chord). Use the checkbox beside an action to disable or enable its binding without losing the assigned keys. **Enable all** and **Disable all** apply to the configurable actions; the individual reset button and **Reset All Shortcuts to Default** restore and enable the corresponding defaults. Conflicts between enabled configurable bindings are flagged. The separate **Fixed shortcuts** section lists built-in controls that are not affected by these toggles.

Default single-letter bindings work when you are not typing:

| Annotation tools | Workspace and view |
|---|---|
| `V` Cursor / Select | `N` Toggle notes panel |
| `P` Pen | `X` Switch Edit / Preview |
| `H` Highlighter | `G` Toggle outline |
| `T` Textbox | `D` Toggle annotation toolbar |
| `U` Underline | `Z` Radial tools menu |
| `E` Eraser | `M` PDF night mode |
| `R` Rectangle | `W` Fit Width |
| `O` Circle | `F` Fit Page |
| `L` Line | `C` Toggle Continuous / Single Page |
| `A` Arrow | `Q` Select and move drawings |
| `S` Snip | |
| `B` Occlusion tape | |

**Your place is kept** when you change the fit or zoom with the keyboard or the menu. Fit Page shows the whole page; going back to Fit Width returns to where you were, unless you turned the page in between.

Tooltips and radial-menu labels show the current shortcut rather than the default. Disabled shortcuts have no key hint. The drawing-hold binding (Space by default) applies to both PDF annotations and the Sketch canvas. Existing custom bindings are kept when upgrading; former default Ctrl+N, Ctrl+E and Ctrl+T bindings are migrated to N, X and G respectively if the new key is free.

### Export & PDF

- **Current document:** download the original PDF, or export the PDF with the content selected below.
- **PDF export options** include **Export content**, **Notes layout**, the base font size for printed notes, the page width for the side-by-side layouts, and a button to restore defaults. See [Exporting a PDF](#exporting-a-pdf).

### Storage & Data

- **Stored documents:** notes, audio and original-PDF copies per document, largest first, with cleanup actions and a cleaner for orphaned data.
- **PDF revision history:** compact the current PDF to remove historical Lapis incremental updates.
- **Temporary cache:** the time-stretched audio created for playback speeds other than 1x.
- **App state:** the recent files list, and the folders where notes and audio are kept. Clearing the list keeps each document's saved state.

### Dictionaries

Turn spellcheck on or off (for all documents or only the open one), enable or add dictionaries (**Installed dictionaries**), and manage the words you added (**Custom words**).

### Credits

The Credits button is pinned to the bottom of the left sidebar. Its page displays the installed Lapis version, project license, copyright, links to the source code, releases, issue tracker and User Guide, and acknowledgements of selected dependencies.

---

## 16. Importing and Exporting Notes

Lapis supports importing and exporting notes independently of the original PDF.

### Importing notes

Import a `.txt` or `.md` file through the note-import action.

Lapis recognizes page headers such as:

```markdown
# Page 1

Notes for the first page.

# Page 2

Notes for the second page.
```

It also recognizes legacy `Slide` headings, `PAGINA`, and abbreviated page labels.

Imported sections are mapped to their corresponding PDF pages.

If multiple sections refer to the same page, their content is combined.

### Exporting notes

Use **FILE → Export Raw Notes** to save a Markdown file with notes ordered by page. The Save dialog starts in the PDF's folder for regular documents. When exporting the tutorial, choose a folder outside its disposable session.

### Exporting a PDF

Use **FILE → Export PDF (…)**. The label shows what will be exported; change it in **Settings → Export & PDF → PDF export options → Export content**.

| Export content | Result | File name |
|---|---|---|
| **Annotations only** | The original pages with your annotations drawn on top. No notes. | `<name>_annotated.pdf` |
| **Notes only** | Pages with notes in the selected layout. | `<name>_notes.pdf` |
| **Annotations + notes** | Pages with annotations and notes. | `<name>_annotated_notes.pdf` |

The Save dialog starts in the source PDF's folder for regular documents. When exporting the tutorial, choose a folder outside its disposable session. Set the notes placement under **Settings → Export & PDF → PDF export options → Notes layout**.

| Notes layout | Placement |
|---|---|
| **Side by side** | The default. The original page is on the left and notes are on the right. **Page width (side by side)** sets the percentage (40–80%). Continuation pages repeat the original page. |
| **Side by side, then notes only** | Notes start beside the original page. Any remaining text reflows onto full-width notes pages. |
| **Following page** | Notes start on a separate page immediately after the original page. |
| **Below original page** | The export extends the page downward for notes. Long notes continue on separate pages. |
| **PDF comments** | The original page retains its size. Open notes from the comment icon or from your reader's comments list. Images and sketches go on printable following pages. |

Vector exports preserve selectable text, links, and the PDF outline. The raster fallback retains the same notes layouts and renders each original page on a 16:9 canvas. Textboxes remain editable PDF annotations in either export path. Hidden pages are omitted.

Printed notes support CommonMark, including tables, nested and task lists, footnotes, code blocks, reference links, and local images. Free-recall and multiple-choice flashcards appear as blocks, as in Preview. Relative image paths resolve from the original PDF's folder. Inline and display math use Lapis's LaTeX-to-Unicode formatting and an embedded font for supported glyphs. PDF readers display native comments as plain text, including the original Markdown.

### Original PDF

The **Download Original PDF** action saves a copy of the original PDF document.

This is separate from the annotated export workflow.
