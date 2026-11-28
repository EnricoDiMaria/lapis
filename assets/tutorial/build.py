"""Build the bundled practice PDF with python assets/tutorial/build.py (requires ReportLab)."""
from pathlib import Path

from reportlab.lib.colors import HexColor
from reportlab.pdfbase.pdfmetrics import stringWidth
from reportlab.pdfgen.canvas import Canvas

OUTPUT = Path(__file__).with_name("Lapis Tutorial.pdf")
GUIDE_URL = "https://github.com/EnricoDiMaria/lapis/blob/HEAD/docs/USER_GUIDE.md"
W, H = 760, 540
LEFT, RIGHT = 44, 716
PAPER = "#FBFCFE"
WHITE = "#FFFFFF"
INK = "#18283F"
MUTED = "#4C5B71"
BLUE = "#214CA6"
NAVY = "#122744"
LINE = "#D6DFEC"
PALE = "#EDF3FF"
SUN = "#D0A34C"
BODY = "Helvetica"
BOLD = "Helvetica-Bold"
DISPLAY = "Times-Bold"
MONO = "Courier"
MORE_TOPICS = 10

LESSONS = (
    "Contents",
    "Read and navigate",
    "Write notes in Markdown",
    "Mark up the field note",
    "Images and Sketch",
    "Review with flashcards",
    "Record a voice memo",
    "Export a PDF with notes",
    "Fonts, themes and layout",
    "Add and organize pages",
    "Tables, math and spelling",
    "Search and present",
    "Lecture audio and transcripts",
    "Import and keep your work",
)

c = Canvas(str(OUTPUT), pagesize=(W, H), pageCompression=1, invariant=1)
c.setTitle("Lapis Tutorial")
c.setSubject("A practical guide to reading and studying PDFs in Lapis")
c.setCreator("Lapis")
c.setAuthor("Lapis")


def text(x, y, value, size=14, font=BODY, color=INK, *, right=False):
    c.setFillColor(HexColor(color))
    c.setFont(font, size)
    draw = c.drawRightString if right else c.drawString
    draw(x, y, value)


def rule(x, y, end):
    c.setStrokeColor(HexColor(LINE))
    c.setLineWidth(0.8)
    c.line(x, y, end, y)


def panel(x, y, width, height, *, color=PALE, radius=8):
    c.setFillColor(HexColor(color))
    c.roundRect(x, y, width, height, radius, stroke=0, fill=1)


def paragraph(x, y, value, width, size=15, color=INK, font=BODY):
    line = ""
    for word in value.split():
        trial = f"{line} {word}" if line else word
        if line and stringWidth(trial, font, size) > width:
            text(x, y, line, size, font, color)
            y -= size * 1.37
            trial = word
        line = trial
    if line:
        text(x, y, line, size, font, color)
        y -= size * 1.37
    return y


def label(x, y, value, color=BLUE):
    text(x, y, value, 10, BOLD, color)


def section(x, y, width, title, directions):
    text(x, y, title, 17, BOLD)
    return paragraph(x, y - 24, directions, width, 14) - 18


def note(x, y, width, title, directions):
    label(x, y, title)
    return paragraph(x, y - 23, directions, width, 13, MUTED)


def page_link(x1, y1, x2, y2, number):
    c.linkRect("", f"lesson-{number}", (x1, y1, x2, y2), relative=0, thickness=0)


def linked_text(x, y, title, color=BLUE):
    text(x, y, title, 11, BOLD, color)
    width = stringWidth(title, BOLD, 11)
    c.setStrokeColor(HexColor(color))
    c.setLineWidth(0.65)
    c.line(x, y - 2, x + width, y - 2)
    return (x - 4, y - 5, x + width + 4, y + 13)


def guide_link(x, y, title, section="", color=BLUE):
    c.linkURL(GUIDE_URL + section, linked_text(x, y, title, color), thickness=0)


def lesson_link(x, y, title, number):
    page_link(*linked_text(x, y, title), number)


def page(number, topic=None, intro=None, guide_section=""):
    key = f"lesson-{number}"
    c.bookmarkPage(key)
    group = {2: "Reading and study", MORE_TOPICS: "More tools"}.get(number)
    if group:
        group_key = f"group-{number}"
        c.bookmarkPage(group_key)
        c.addOutlineEntry(group, group_key)
    c.addOutlineEntry(LESSONS[number - 1], key, level=int(number > 1))
    panel(0, 0, W, H, color=PAPER, radius=0)
    if topic:
        text(LEFT, 499, "Lapis tutorial", 13, BOLD, BLUE)
        text(RIGHT, 499, topic, 12, BODY, MUTED, right=True)
        rule(LEFT, 482, RIGHT)
        text(LEFT, 427, LESSONS[number - 1], 42, DISPLAY)
        paragraph(LEFT, 389, intro, RIGHT - LEFT, 16, MUTED)
        text(LEFT, 26, "‹  Contents", 11, BOLD, BLUE)
        page_link(LEFT - 5, 17, LEFT + 72, 42, 1)
        guide_link(350, 26, "User Guide", guide_section)
    rule(LEFT, 48, RIGHT)
    text(RIGHT, 26, f"{number} / {len(LESSONS)}", 11, BODY, MUTED, right=True)



page(1)
panel(32, 67, 381, 439, color=NAVY, radius=12)
text(57, 395, "Lapis", 72, DISPLAY, WHITE)
text(57, 324, "tutorial", 72, DISPLAY, WHITE)
paragraph(61, 262, "Read a PDF with your notes beside it. Mark up a passage, pull out a figure, or set up the workspace the way you like it.", 303, 18, WHITE)
paragraph(61, 158, "Pick a topic from the contents. The sample notes, sketch, and flashcards are ready to open in Lapis.", 294, 15, "#DDE7FC")
guide_link(61, 86, "Read the User Guide online", color="#DDE7FC")
text(445, 476, "Contents", 22, BOLD)
label(446, 453, "READING AND STUDY")
for number, title in enumerate(LESSONS[1:], 2):
    if number < MORE_TOPICS:
        y = 429 - (number - 2) * 27
    else:
        y = 177 - (number - MORE_TOPICS) * 27
    if number == MORE_TOPICS:
        label(446, 205, "MORE TOOLS")
    text(446, y, f"{number:02}", 11, MONO, BLUE)
    text(477, y, title, 14)
    if number not in (MORE_TOPICS - 1, len(LESSONS)):
        rule(445, y - 9, RIGHT)
    page_link(432, y - 9, RIGHT, y + 17, number)
c.showPage()

page(2, "Reading", "Choose how to display the PDF and keep useful pages within reach.", "#5-page-navigation")
y = section(LEFT, 342, 351, "Find your place",
            "Open the left sidebar for Thumbnails and Outline. Click a thumbnail to jump to that page. In Outline, expand a section to see its subsections.")
y = section(LEFT, y, 351, "Keep an important page handy",
            "Use Bookmark in the top bar to name the current page. Your bookmarks appear above the document outline.")
section(LEFT, y, 351, "Fit the PDF beside Notes",
        "Open Notes and double-click its divider to fit the PDF alongside it. Use the zoom menu for Fit Page or Fit Width when you only want to change the PDF zoom.")
text(LEFT, 72, "Use PDF Night Mode in the top bar for a darker page.", 13, BODY, MUTED)
panel(443, 116, 273, 242)
label(460, 333, "READING VIEWS")
for name, purpose, y in (
    ("Single Page", "Read one sheet at a time.", 304),
    ("Continuous", "Scroll through the document.", 258),
    ("Book", "See two facing pages.", 212),
    ("Split View", "Compare pages using the toolbar button.", 166),
):
    text(460, y, name, 14, BOLD)
    text(460, y - 18, purpose, 12, BODY, MUTED)
guide_link(443, 87, "User Guide: viewing modes", "#2-pdf-viewing-modes")
c.showPage()

page(3, "Notes", "Notes stay with their page. Open Notes here to see a real example.", "#8-markdown-notes")
panel(44, 177, 326, 178)
panel(390, 177, 326, 178, color="#F0F3F8")
label(59, 332, "EDIT")
for y, line in (
    (304, "## Shade and temperature"),
    (276, "**Observation:** Shade was cooler."),
    (248, r"$\Delta T = 32 - 24 = 8$"),
    (220, "- Was the wind the same?"),
):
    text(59, y, line, 13, MONO)
label(406, 332, "PREVIEW")
text(406, 301, "Shade and temperature", 20, BOLD)
text(406, 276, "Observation:", 14, BOLD)
text(499, 276, "Shade was cooler.", 14)
text(406, 248, "Δ", 15, "Symbol", MUTED)
text(418, 248, "T = 32 − 24 = 8", 14, BODY, MUTED)
text(406, 220, "•  Was the wind the same?", 15)
section(LEFT, 144, 326, "Write in Edit",
        "Use a heading for the topic and a bullet for each detail you want to remember. Preview shows the formatting, including Markdown and LaTeX.")
section(390, 144, 326, "Keep a note open",
        "The lock in the Notes header keeps this note visible while you read other pages. Click it again to follow the PDF.")
lesson_link(390, 58, "Change the font or text size", 9)
c.showPage()

page(4, "Annotations", "Use the text below to see how Lapis marks up a PDF.", "#6-annotation-tools")
label(LEFT, 358, "FIELD NOTE  /  COURTYARD  /  14:10")
rule(LEFT, 343, RIGHT)
text(LEFT, 323, "The courtyard thermometer read 32 degrees in direct sun.", 19, "Times-Roman")
text(LEFT, 288, "In the shade, the reading was 24 degrees.", 19, "Times-Roman")
text(LEFT, 253, "Wind and surface temperature were not recorded.", 19, "Times-Roman")
rule(LEFT, 230, RIGHT)
section(LEFT, 200, 324, "Mark or label a passage",
        "Open the annotation toolbar for Pen, Highlight, Underline, Shapes and Textbox. Pick a swatch for the active tool. Select a textbox to change its size, color or formatting.")
section(389, 200, 327, "Cover something you want to recall",
        "Drag Occlusion Tape over a word or number. Switch to Cursor and click the tape to peek. Cursor also lets you select and copy text.")
text(LEFT, 70, "Right-click an unselected part of the PDF for radial tools. The PDF toolbar has Undo and Redo.", 13, BODY, MUTED)
c.showPage()

page(5, "Images and sketches", "Keep a chart in Notes, add an image to the PDF, or draw on a separate canvas.", "#sketch")
panel(44, 140, 312, 214, color="#F0F3F8")
label(60, 331, "COURTYARD TEMPERATURE")
text(60, 312, "Two readings taken at 14:10", 11, BODY, MUTED)
rule(65, 183, 335)
panel(101, 184, 57, 103, color=SUN, radius=2)
panel(225, 184, 57, 77, color=BLUE, radius=2)
text(119, 293, "32°", 15, BOLD)
text(243, 267, "24°", 15, BOLD)
text(117, 161, "Sun", 12)
text(237, 161, "Shade", 12)
y = section(387, 342, 329, "Capture part of a page",
            "Choose Snip and drag around a figure. Lapis adds an image to that page's note. Open Preview to see it in context.")
y = section(387, y, 329, "Paste or crop an image",
            "Use Copy Image in your browser or copy a screenshot. Paste into Notes Edit or over the PDF. On the PDF, select the image with Cursor, choose Crop beside Delete, and drag an edge.")
section(387, y, 329, "Draw in Sketch",
        "The Sketch tab has its own pen, shapes, eraser and undo. This page's Sketch already has axes.")
guide_link(LEFT, 111, "User Guide: images in Notes", "#images-in-notes")
c.showPage()

page(6, "Flashcards", "Questions written in Notes become cards in the Flashcards trainer.", "#13-flashcards--active-recall")
y = section(LEFT, 342, 326, "Free recall",
            "Use Question :: Answer, or write a Q: block with one A: line. In Flashcards, choose Show Answer and rate how well you remembered it.")
section(LEFT, y, 326, "Multiple choice",
        "Write a question with Q: and each choice on its own A: line. Write the correct answer first. The trainer shuffles choices on each attempt and brings back missed cards.")
panel(396, 151, 320, 204, color=NAVY)
label(418, 332, "IN NOTES EDIT", "#BDCFFF")
text(418, 298, "Shade reading :: 24 degrees", 12, MONO, WHITE)
text(418, 255, "Q: What did the field note leave out?", 12, MONO, WHITE)
text(418, 234, "A: Wind and surface temperature.", 12, MONO, WHITE)
text(418, 213, "A: The time of day.", 12, MONO, WHITE)
text(418, 192, "A: The air temperature in the shade.", 12, MONO, WHITE)
note(LEFT, 120, RIGHT - LEFT, "OPEN OR EXPORT A DECK",
     "Open Flashcards from the toolbar. Press 1–9 to pick a choice and Enter to advance. Use Refresh after editing notes or Export Anki to save a TSV deck.")
c.showPage()

page(7, "Audio", "Attach a short spoken note to the page you are reading.", "#12-voice-memos")
y = section(LEFT, 342, 365, "Record from Notes",
            "Click the microphone at the bottom of Notes to start a voice memo. Click Stop when you're done. The memo stays with the page you were on when recording started.")
section(LEFT, y, 365, "Listen or transcribe",
        "Play it from the Voice Memos strip. Use the memo's transcription action if you have the Parakeet model installed. You can search memo text alongside other document content.")
panel(454, 153, 262, 202)
label(472, 331, "WHAT A MEMO IS GOOD FOR")
paragraph(472, 294, "Record a question while the page is in front of you, or leave a quick explanation of a diagram in your own words.", 226, 16)
lesson_link(472, 181, "Work with a longer lecture recording", 13)
c.showPage()

page(8, "Saving and export", "Choose what to include and how the notes should appear in the exported PDF.", "#exporting-a-pdf")
y = section(LEFT, 342, 311, "Choose the content",
            "In Settings > Export & PDF, set Export content to Annotations only, Notes only, or Annotations + notes. Choose a Notes layout and adjust the printed notes font size in the same section.")
y = section(LEFT, y, 311, "Export to a folder",
            "Open File > Export PDF and pick the name and destination. Printed notes include Markdown, supported LaTeX, images, sketches, and flashcard blocks.")
section(LEFT, y, 311, "Keep working in Lapis",
        "File > Save Notes keeps notes and annotations with the PDF you're working on.")
panel(384, 72, 332, 283)
label(401, 332, "WHERE THE NOTES GO")
for name, detail, y in (
    ("Side by side", "Notes sit to the right of the original page.", 304),
    ("Side by side, then notes only", "Overflow goes to full-width notes pages.", 259),
    ("Following page", "Notes start on the next page.", 214),
    ("Below original page", "Notes start under the original page.", 169),
    ("PDF comments", "Read text notes in your PDF reader's comments.", 124),
):
    text(401, y, name, 14, BOLD)
    text(401, y - 17, detail, 12, BODY, MUTED)
c.showPage()

page(9, "Appearance and settings", "Choose the font you read and write in, then adjust the workspace around it.", "#appearance")
panel(44, 140, 358, 215)
label(61, 332, "CUSTOM NOTES FONT")
text(59, 280, "Aa", 52, DISPLAY, BLUE)
text(143, 297, "Load Font (.ttf/.otf)...", 17, BOLD)
text(143, 274, "Reset Font returns to the default.", 12, BODY, MUTED)
paragraph(61, 238, "Open Settings > Appearance > PDF & notes text. Under Custom notes font, select Load Font and choose a .ttf or .otf file.", 322, 14)
paragraph(61, 164, "Use Notes font size to adjust the text size.", 322, 14)
paragraph(LEFT, 113, "Font, theme, and shortcut choices are app preferences. They stay set when you close this tutorial.", 358, 13, MUTED)
y = section(433, 342, 283, "Theme and density",
            "Under Appearance, pick a preset or a Catppuccin palette. Use Customize palette to change colors and save a named theme. Compact density makes the controls take up less room.")
y = section(433, y, 283, "Put toolbars where you want",
            "Topbar sets its edge and auto-hide. Under Tools & Study, set the annotation toolbar to a horizontal bar or a vertical rail.")
section(433, y, 283, "Change a shortcut",
        "Open Keybindings to edit, disable, or reset a shortcut. Tooltips show your current binding.")
c.showPage()

page(10, "Custom pages", "Add space for handwritten notes, worked examples, or a diagram.", "#7-custom-study-pages")
y = section(LEFT, 342, 361, "Insert a page where you need it",
            "New Page inserts a sheet after the current page. Right-click the button to choose Ruled, Dotted, Grid or Blank. You can set the default in Settings > Workspace.")
y = section(LEFT, y, 361, "Arrange the document",
            "Open Thumbnails to move, hide or delete pages. Study content such as notes, sketches and voice memos follows its page when you reorder it.")
section(LEFT, y, 361, "Start a notebook from Home",
        "Use Create notebook to make a new PDF for notes and drawings without opening an existing PDF.")
panel(451, 152, 265, 203, color="#F0F3F8")
label(469, 332, "GRID PAGE")
for y in range(183, 309, 18):
    rule(469, y, 698)
c.setStrokeColor(HexColor(LINE))
for x in range(469, 699, 18):
    c.line(x, 183, x, 291)
text(482, 234, "32 − 24 = 8", 23, DISPLAY)
text(469, 168, "Useful for calculations and diagrams", 12, BODY, MUTED)
note(451, 119, 265, "DRAW WITHOUT HOLDING THE MOUSE",
     "Hold Space (the default drawing shortcut) and move the pointer.")
c.showPage()

page(11, "Notes formatting", "Keep results in a table and put longer equations on their own line.", "#8-markdown-notes")
y = section(LEFT, 342, 351, "Markdown beyond bullets",
            "In Notes Edit, use a header row and dashes to make a table. Use a fenced block for code, and add a language name for syntax highlighting. Switch to Preview to read the result.")
y = section(LEFT, y, 351, "Inline and display math",
            "Wrap an expression in single dollar signs to keep it in the sentence. Put it between lines of $$ for a displayed equation.")
section(LEFT, y, 351, "Spellcheck while writing",
        "Right-click an underlined word for suggestions. Settings > Dictionaries lets you add and enable spelling languages.")
panel(426, 115, 290, 240)
label(442, 331, "IN NOTES EDIT")
for index, line in enumerate((
    "| Spot  | Reading |",
    "| ----- | ------- |",
    "| Sun   | 32      |",
    "| Shade | 24      |",
    "",
    "$$",
    r"\Delta T = 32 - 24 = 8",
    "$$",
)):
    text(442, 304 - index * 21, line, 13, MONO)
guide_link(426, 84, "User Guide: manage dictionaries", "#9-spellchecking-and-dictionaries")
c.showPage()

page(12, "Search and presentation", "Find what you were reading, or bring a page up for an audience.", "#14-search--command-palette")
y = section(LEFT, 342, 325, "Find a word across the document",
            "Open Search (Ctrl+F by default). Results identify PDF text, Notes, transcripts and memos. Click one to jump there or press Enter to cycle through matches.")
section(LEFT, y, 325, "Find a command by name",
        "Open File > Command Palette and type an action such as Fit Page or Book. Type p4 to jump directly to page 4.")
y = section(390, 342, 326, "Present with notes beside the page",
            "Choose Slideshow + Notes from the view menu. Pin a note in the Notes header to keep it visible as pages change. Double-click the divider to fit the PDF and notes together.")
section(390, y, 326, "Point and leave presentation",
        "In either slideshow, hover at the bottom center for Laser Pointer. Hover at the top to reveal Exit or press Esc.")
guide_link(390, 105, "User Guide: slideshow and fullscreen", "#2-pdf-viewing-modes")
c.showPage()

page(13, "Lecture audio", "Play a lecture beside the PDF and connect moments in the recording to pages.", "#11-offline-lecture-transcription")
y = section(LEFT, 342, 326, "Open Lesson Audio",
            "Use the headphones at the bottom of Notes. Record Lesson captures audio from your microphone. Import Audio / Video opens an existing recording.")
y = section(LEFT, y, 326, "Move through the recording",
            "Click a position on the waveform to seek. Use Pin Page to associate that time with the page on screen. Trim can cut material outside a selected range.")
section(LEFT, y, 326, "Find the audio controls",
        "The dock also has playback speed and silence removal.")
y = section(390, 342, 326, "Turn a recording into text",
            "With Parakeet installed, use Transcribe to create a local transcript. Select a timestamp to seek to that moment. Use Align to map the transcript across a range of pages.")
section(390, y, 326, "Keep a piece of the transcript",
        "Use +Note to append the current page's transcript to its Markdown note.")
guide_link(390, 132, "User Guide: recording, playback and editing", "#10-lecture-audio-workspace")
c.showPage()

page(14, "Import and export", "Bring existing notes into a PDF or save them as files you can open elsewhere.", "#16-importing-and-exporting-notes")
y = section(LEFT, 342, 367, "Import notes by page",
            "Choose File > Import Notes and open a .md or .txt file. A heading like # Page 4 tells Lapis where the notes underneath belong.")
y = section(LEFT, y, 367, "Export Markdown or the original PDF",
            "File > Export Raw Notes saves the notes as Markdown. File > Save Original PDF saves a copy of the unmodified PDF.")
section(LEFT, y, 367, "Find locally stored document data",
        "Settings > Storage & Data shows notes backups, audio and original-PDF copies. It also has tools for managing PDF revision history and caches.")
panel(440, 174, 276, 181)
label(457, 332, "EXAMPLE MARKDOWN FILE")
text(457, 296, "# Page 4", 13, MONO)
text(457, 268, "Check the shade at noon.", 13, MONO)
text(457, 231, "# Page 5", 13, MONO)
text(457, 203, "Compare the two readings.", 13, MONO)
text(440, 139, "Practice edits are cleared when you close", 13, BODY, MUTED)
text(440, 121, "the tutorial. Export to keep a copy.", 13, BODY, MUTED)
c.showPage()

c.save()
