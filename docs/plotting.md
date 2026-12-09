# Sheets: the plot frame, sheet sets and the sheet generators

A drawing is handed over on paper, or as PDF pages that stand in for paper.
Katana's single-page plot (`crates/katana_cad/src/plot.rs`, `docs/cad.md`) puts
one plan view on one page. This document describes what a whole SET of sheets
is made of: several sheets, each with a title block and several views, all
numbered and filled in automatically.

The owner asked for three things:

- the frame of their own cross-section app, with every piece of the original
  organisation's branding removed and a slot for the user's own logo;
- several sheets and several kinds of view per sheet, without the system
  becoming complicated;
- sheets laid out for the user: fitted, tiled, strung along an alignment,
  packed with cross sections.

The first part is the **model**: the data, the frame, the generators and the
undoable edits. It lives in `katana_cad` and draws nothing itself, so every
front end and every agent reaches the same sheets. The painter that draws a
sheet, the sheet editor and the plot outputs are the window's
(`katana_window`), from "The sheet painter" on; the verbs every front end
shares are "Sheets on the command line".

| Module (`crates/katana_cad/src/plotting/`) | What it holds |
|---|---|
| `frame.rs` | the frame: paper, margins, drawing area, lines, texts, cells, field slots, the logo slot; uniform scaling to other sizes |
| `sheet_set.rs` | `SheetSet`, `Sheet`, `Viewport`; fields and their automatic values |
| `layout.rs` | the eight tiling presets, the tiling rank of every viewport kind, snapping |
| `generators.rs` | fit, grid, strips, cross sections, sheets from plot frames, the smart layout |
| `sheet_json.rs` | the versioned JSON a project stores its sheets in |
| `sheet_commands.rs` | the undoable edits, the logo import, the project's field values |
| `north_arrow.rs` | the north arrow's styles and the MGA words read from the project's coordinate system ("The north arrow") |

`crates/katana_cad/src/document.rs` gains `sheet_set()`, `sheet_set_status()` and
`set_sheet_set()`, and `plot.rs` gains the finer sheet scale ladder
`SHEET_SCALES` and `sheet_scale_at_least`. The tests are in `crates/katana_cad/tests/plotting/`.

## Paper coordinates

Every position on a sheet (the frame, its cells and the viewports) is in
**millimetres from the bottom-left corner of the paper, Y up**. The frame was
measured in that convention, and model space uses it too. A renderer flips Y
once, at the device, so nothing in the model has two conventions.

## The model

A **SheetSet** is every sheet of a project. It holds the title-block values
the sheets share (`SheetDefaults`), the numbering pattern, the revisions and
the sheets. A **Sheet** is one piece of paper. A **Viewport** is a rectangle
on that paper showing either a view of the drawing or a panel of paper
furniture.

| `SheetDefaults` | |
|---|---|
| `organisation` | the organisation cell (a slot the user fills) |
| `project_lines[0..3]` | the project block's four lines; the first two default to the project's name and description |
| `client` | a field for a frame that has a client cell |
| `locator`, `surveyor`, `compiler`, `reviewer`, `approver` | a name and a date each (`SignOff`); a missing date prints the plot date |
| `notes` | the notes cell (the other slot the user fills) |
| `height_datum`, `coordinate_system`, `model_name` | text for the survey-details cells; an empty coordinate system is the project's |
| `set_number` | the drawing-set number |
| `logo_asset` | the logo's file name in the project's `assets/` directory |

| `Sheet` | |
|---|---|
| `id` | `s1`, `s2`...: stable for the sheet's life, so a match line or key plan can refer to the sheet however the sheets are reordered or renamed; never given to a new sheet while a mark still names it |
| `name` | what the sheet shows (`PLAN TILE 3`, `ROAD CH 0.000 TO 172.500`) |
| `paper`, `landscape` | ISO A0 to A4 |
| `frame` | `a3_landscape` (the built-in frame, scaled to the paper), a frame the customisation in use offers ("A customisation's title frames"), or empty for no frame |
| `frame_legend` | whether the frame's legend block is drawn |
| `fields` | the title-block values this sheet overrides, by field name; an override always wins |
| `viewports` | back to front |

| `Viewport` | |
|---|---|
| `id` | `vp1`, `vp2`...: unique across the set |
| `kind` | `Plan`, `LongSection`, `CrossSections`, `Model3D` (a snapshot of the 3D view), `Legend`, `Notes`, `Image`, `KeyPlan`, `SheetIndex` (the drawing register), `Revisions` (the revision table) |
| `rect` | the rectangle on the paper, mm; empty until the viewport is placed |
| `scale`, `auto_scale` | 1 : `scale`; with `auto_scale` the painter chooses the largest standard scale at which the content fits |
| `centre`, `auto_centre` | the world point at the rectangle's centre: for a plan (easting, northing); for a long section (chainage, level); for a cross section (offset, level), offset 0 being the centreline. `auto_centre` asks the painter to centre what it draws and keep the scale |
| `rotation` | radians counter-clockwise: the world direction that runs left to right across the paper |
| `vertical_exaggeration` | sections only |
| `tilt_degrees` | a 3D snapshot's camera height angle |
| `source` | the alignment, the chainage range, and the section interval or stations |
| `hidden_layers` | a `katana_cad::layer_overrides::LayerOverrides`, the same value a plan view uses to hide layers |
| `title` | empty: `automatic_title` (`PLAN 1:500`, `LONG SECTION H 1:500 V 1:50`, `CROSS SECTION CH 120.000`) |
| `north_arrow`, `scale_bar` | furniture flags for the painter |
| `north_style` | how the north arrow is drawn: `Plain`, or `Mga` with the project's MGA zone and a GDA mark under it; `None` follows the sheet's frame ("The north arrow") |
| `locked` | tiling and snapping leave the viewport alone |
| `text` | a Notes panel's text; an Image panel's asset file name |
| `marks` | world lines drawn over the view: match lines and a key plan's sheet outlines (`WorldMark`) |
| `revision_limit` | a Revisions table's newest so many revisions; 0 for every one |

Everything is a plain value deriving `PartialEq`, so a test, an undo step and
the JSON round trip can each compare whole sets.

## The frame

### Where it comes from

The frame is the owner's cross-section app's A3 landscape frame. It was
measured item by item from the app's own parser and renderer, and the
renders were compared with the app's page. The result is committed as data:
`resources/plot_frames/a3_landscape.json`. The build compiles that file in
with `include_bytes!` (`crates/katana_cad/src/plotting/frame.rs`; the C++
used C++26 `#embed` of the same file). Cargo tracks the included file, so
editing it rebuilds the frame, and a missing file is a build error rather than
a blank title block.

The measured frame had 179 items (85 lines, 80 texts, 14 symbols) and 18
fields. The 34 items of the original organisation's branding were removed
before the data was committed: its logo, the header naming it, and the
disclaimer naming it. 145 items remain: 57 polylines, 74 texts and 14
legend symbols. There are also 16 named cells. The three cells the branding
occupied are now **empty slots the user fills**:

| Slot | Cell (mm, bottom-left origin) | Size | Filled with |
|---|---|---|---|
| logo | 167.265..220.229 x 22.625..34.625 | 52.964 x 12.0 | the user's own logo image (`fit_image`: the largest size that fits inside the cell less 1 mm of padding all round, aspect ratio kept, centred; a 4:1 logo prints 40 x 10 mm) |
| organisation | 297.117..401.843 x 28.865..34.625 | 104.726 x 5.76 | `{organisation}`, centred, at the removed header's 3.738 mm cap height |
| notes | 220.229..297.117 x 12.0..34.625 | 76.888 x 22.625 | `{notes}`, from the removed text's first-line anchor (220.918, 32.961), 0.85 mm caps |

### What was measured

- **Paper and margins.** A3 is 420 x 297 mm, with margins of 23 left, 10
  right, 10 top and 35 bottom. The **drawing area**, where viewports go, is
  23..410 x 35..287 mm (387 x 252).
- **Border and title block.** The drawn border is 21.825..411.309 x
  34.625..289.265 at 0.53 mm. The title-block strip under it is
  389.484 x 25.68 mm. The drawing area sits unevenly inside the border
  (1.2 mm on the left, 2.3 mm at the top); that is kept, because the goal is
  to plot exactly like the app.
- **Lines.** Rules are 0.53 mm and the legend grid 0.13 mm. The twelve field
  underlines are dashed, 2.2 mm on and 1.1 mm off, at 0.53 mm. Colours are
  exact hex values. Dashes are paper millimetres. A closed ring does not
  repeat its first point.
- **Construction guide.** Two rectangles at the paper's edge (orange,
  0.18 mm) are construction lines. The app plots them; here they are
  `FrameRole::Construction` with `plots == false`, drawn while editing and
  never on paper.
- **Texts.** Each text's `anchor` already includes its offset and raise; six
  texts carry one. For example, "No. of" is measured at (406.169, 32.970)
  with an offset of -1.349 and a raise of 0.063, so it is drawn at
  (404.820, 33.033).
  - The height is the **cap height**, not the em.
  - Nearly every label has an x factor of 0.82. A painter applies it as a
    horizontal painter scale, never as a font stretch: on Arial the painter
    scale gives exactly Arial Narrow's width, while a font stretch of 82
    (Qt's, measured in the C++) gave 89%.
  - A multi-line text anchors on its first line, and later lines step down by
    1.5 x the cap height whatever the justification.
  - Justification is vertical (bottom, middle, top) by horizontal (left,
    centre, right). The angle is in degrees counter-clockwise; the filename
    up the left margin is at 90.
- **Centred values.** The scale, the sheet number and the sheet count are
  centred in their ruled cells (`FrameText::centred_in`), as the app
  re-centres them.
- **Legend symbols.** The 14 legend symbols are kept by the name of their
  style (`FrameSymbol`). `Sheet::frame_legend` turns the legend block off.

The cells are `drawing_area`, `legend`, `scale`, `coord_system`,
`height_datum`, `file_model`, `logo`, `signoff`, `notes`, `manager`,
`organisation`, `project`, `sheet_count`, `sheet_number`, `left_margin` and
`stamp` (`Frame::cell(id)`).

### What changed from the measured frame

- **Field tokens.** The frame's numbered text tokens become named fields (the
  table below). A numbered token the build has no name for fails the parse,
  so a changed frame cannot print a raw token.
- **Dates.** The app fed one date to all six date texts, so a sheet reviewed
  a week after it was surveyed said otherwise. Here each sign-off row has its
  own date field, and the stamp has the plot date.
- **Regional text.** The coordinate-system and height-datum texts were
  hard-coded for one country's grid and datum. They are now
  `CO-ORD SYSTEM: {coordinate_system}` and `HEIGHT DATUM: {height_datum}`.
  The project block's first line lost its regional label ("LGA:") ahead of
  the user's text.
- **Stamp.** The stamp under the title block names the paper (`{paper}`),
  since a scaled frame is no longer A3.

### Other sizes: uniform scaling

Every frame compiled in is A3, so the other A sizes use it **scaled uniformly**.
The factor is `min(paper width / 420, paper height / 297)`, the largest that
fits (`frame_scale_for`):

| Paper (landscape) | Factor | Why |
|---|---|---|
| A0 1189 x 841 | 2.8310 | 1189 / 420 (841 / 297 = 2.8316 is larger) |
| A1 841 x 594 | 2 exactly | 594 / 297 (841 / 420 = 2.0024) |
| A2 594 x 420 | 1.4141 | 420 / 297 |
| A3 420 x 297 | 1 | |
| A4 297 x 210 | 0.7071 | 210 / 297 |

**Everything** scales: positions, cells, text heights, line spacing, line
weights, dashes and symbol sizes. A1 is the A3 sheet doubled, with a 1.06 mm
border and 2 mm labels. The millimetre or two that the ISO roundings leave
goes to the right and top margins: A1's drawing area is 46..820 x 70..574, so
its right margin is 21 and its top 20. The construction guide follows the
paper's real edge, not the scaled frame's.

**A portrait sheet has no frame.** The title block is a strip 389 mm long,
laid out for landscape paper. Scaled to fit across a portrait page it would
print 0.7 mm labels on A3. A portrait sheet (and a sheet whose `frame` is
empty) gets the paper less 10 mm all round as its drawing area: the
single-page plot's default margin, so the two agree. `frame_for` refuses a
portrait sheet with `InvalidArgument` rather than hand back a frame that
does not fit.

### A customisation's title frames

A customisation may **offer frames of its own** beside the default
(`docs/customisation.md`, "The title frames of a customisation"): its
`plotFrames` member names them, and the session's customisation decides
which are on offer (`CustomisationState::plot_frames`). The NSW built-in
offers one, `nsw_a3_utility_cross_section`: the owner's A3 utility
cross-section frame, carried EXACTLY as they made it - its heading, its logo
and the logo's text, its disclaimer - by their decision of 2026-11-19. It is
the frame the default was measured from, with the 34 branding items present,
so it has all 179 items of the file (85 lines, 26 of them filled, 80 texts,
14 symbols) and no user slots: nothing is drawn over its own organisation,
logo and notes. Katana Standard offers none, and its sheets keep the
unbranded default.

**Where a frame comes from.** A frame is data compiled into Katana beside
the default (`COMPILED_IN_FRAMES` in `crates/katana_cad/src/plotting/frame.rs`,
`resources/plot_frames/<name>.json`), in the same model as
`a3_landscape.json`, read by the same parser (`parse_frame`), with three
members the default does not need: `user_slots`, the cells a sheet fills
with the user's own (absent: logo, organisation and notes, as the default
always had), a line's `fill_hex`, the colour its shape is filled with, and
`north_style`, the north arrow the plans on its sheets draw when they choose
none (absent: plain; "The north arrow").
`tools/title_frame_from_tbf.py` makes one from a title block file (`.tbf`):
every line with its points (an arc drawn as pieces within 0.005 mm of it),
colour, weight, dash and fill; every text with its position plus its offset
and raise, size, angle, condensing, justification, face, weight, colour and
the fields its tokens name, in the default frame's names; every symbol; the
sheet's size and margins. What the file does not hold it takes from
arguments, never by guessing: the cells (`--cells-from`, a frame of the same
layout), the colour names of the program that drew it (`--palette-from`,
`--palette`), the user slots (`--user-slots`) and the north arrow its plans
draw (`--north-style`, written only when given). The NSW frame was made so:

```text
python -I tools/title_frame_from_tbf.py <the owner's title block file>.tbf \
    resources/plot_frames/nsw_a3_utility_cross_section.json \
    --cells-from resources/plot_frames/a3_landscape.json \
    --palette-from resources/plot_frames/a3_landscape.json \
    --north-style mga
```

(`--north-style mga` was added on 2026-12-09 with the member itself, by
hand to the committed file, where the converter now puts it: the owner's
utility plans on that frame carry the MGA arrow.)

The converter was checked against the default frame, which was measured from
the same file by hand: every one of the default's 145 items has its twin in
the converted frame, kind, role, colour, weight, dash, text, justification
and every coordinate within the default's rounding to the thousandth; only
the 34 branding items are new
(`customisation_frames::the_customisation_frame_is_the_default_frame_with_the_branding_present`
holds it). The title block file itself is the owner's and is not committed;
the converted frame is.

**How a sheet takes one.** A sheet names its frame (`Sheet::frame`); the set
names its frame too (`PageSetup::frame`, `a3_landscape` unless chosen), which
a new or generated sheet takes and `frame=on` means:

| Where | What |
|---|---|
| Sheet Set > Page Setup... | Frame (`pageSetupFrame`): the default, then the frames the customisation in use offers, each by its title (`frame_title`: "A3 landscape", "A3 utility cross-section"; a frame this build does not have by its name). The name of the frame chosen there is Save's `frame=` |
| `SHEETS PAGESETUP frame=<name>` | the set's frame, put on every sheet that has a frame, as one step (`set_page_setup_frame`, `PAGE_SETUP`); a sheet whose frame is off keeps it off |
| `SHEET SET n frame=<name>` / `SHEET NEW ... frame=<name>` | one sheet's frame |
| `SHEETS FRAMES` | the frames on offer: `frames count=2 set=a3_landscape customisation="NSW"`, then `frame name=... from=default` or `from=customisation` a line, then a `problem ...` line for the set's frame when it is not on offer and for each frame the customisation names that Katana does not have |

The verbs are the shared interpreter's, so the window's command line,
`katana_cli` and `katana_mcp` (which runs session lines) all take them; the
customisation they offer from is the session's, which `CUSTOMISE BUILTIN NSW`
makes the NSW built-in. `frame=` takes only a frame on offer, in any letter
case, and refuses any other (`NotFound`, listing what is on offer). A Page Setup Save for the
colours names no frame, so it never puts the set's frame over a sheet given
one of its own; only choosing another frame there adds `frame=`. The choice
is kept in the set's JSON: the sheet's `frame` as it always was, and the page
setup's `frame`, left out at the default, so a set that never chose one is
written as it was before (an older reader skips the member, and its sheets
name their frames themselves; no new version of the sheet set's format).

**A frame not on offer is drawn as the default, and said.** A set made
under the NSW customisation and opened under Katana Standard still names the
NSW frame. It is not redrawn silently and not dropped: `resolve_sheet_frame`
hands the painter the DEFAULT frame with a sentence saying why ("the frame
nsw_a3_utility_cross_section is not one the customisation in use offers: the
sheet plots with the default frame a3_landscape"), which the painter adds to
its problems (`frame: ...`), `SHEETS CHECK` reports as `frame.unknown` on
the sheet, and `SHEETS FRAMES` reports for the set. A frame name Katana has
not compiled in at all is the same, with its own reason. The sheet keeps its
frame's name, so the set plots in it again under a customisation that offers
it. `drawing_area` takes the frame of the sheet's name, or the default for a
name Katana does not have, without asking what is on offer: every frame
compiled in has the default's drawing area, so the answer is the same.

*Rejected: the frame inside the customisation file.* A frame is a hundred
kilobytes of coordinates and descriptions a person does not edit by hand,
the customisation is read by a strict, bounded reader whose texts stop at
1,000 bytes, and the frame's own parser is another; carrying it inline
would make the customisation undiffable and need a second reader of frames.
A name the file offers and data compiled in keep each to its format. What it
costs: a customisation of a user's own can offer only a frame Katana has
compiled in.

*Rejected: a frame chosen by the customisation alone*, with no choice on the
set. The NSW customisation is used for drawings that are not utility cross
sections; the frame is offered, and chosen per set and per sheet.

The tests are `crates/katana_cad/tests/plotting/customisation_frames.rs`
(the compiled frame's counts, sheet, heading, logo, disclaimer and fields;
what is on offer; the fallback), `crates/katana_cad/tests/road_sheet_verbs/sheet_frame_verbs.rs`
(the verbs, the step, the JSON, the fallback in `SHEETS CHECK`),
`crates/katana_window/tests/sheets/customisation_frame_painter.rs` (ink where
the heading and the logo are, against the default frame's; the fallback
painted as the default and said), the Page Setup cases of
`crates/katana_window/tests/sheet_editor/sheet_set_menu.rs`,
`cli.a_customisations_title_frame_is_offered_and_chosen_by_verb`,
`cli.a_title_frame_the_customisation_does_not_offer_is_refused` and
`title_frame_from_tbf_script` (the converter on an invented A4 frame,
`tools/test_title_frame_from_tbf.py`).

## Fields and their automatic values

`resolve_fields(set, sheet_index, context)` gives every field of a sheet. The
order of precedence is: the sheet's own override, then the set's value, then
the automatic value. `expand_template` fills a frame text's `{field}`
placeholders, and `{{` is a literal brace. The `FieldContext` is what the
project contributes; `field_context_for(document, plot_date)` builds it, so
`resolve_fields` stays a pure function.

| Field | Automatic value |
|---|---|
| `sheet_number` | the sheet's position, written by the set's numbering pattern: `{n}` the position from 1, `{n:02}` padded, `{N}` the count, `{set}` the set number (default `{n}`) |
| `sheet_count` | **the number of sheets in the set**. The app left this as typed, so a set that grew to twelve sheets still said "of 1" |
| `scale` | the main viewport's scale; see below |
| `sheet_name`, `paper` | the sheet's |
| `plot_date` | the date the sheet is plotted, as `dd/mm/yy` (`frame_date`) |
| `locator_name/_date` ... `approver_name/_date` | the set's sign-offs, each with its own date; a missing date is the plot date |
| `project_line_1`, `project_line_2` | the set's, else the project's name and description |
| `project_line_3`, `project_line_4`, `organisation`, `client`, `notes`, `height_datum`, `model_name`, `set_number` | the set's (the project records no height datum or organisation) |
| `coordinate_system` | the set's, else the project's coordinate system |
| `file_name` | the project directory's name (printed twice: up the left margin and in its cell) |
| `revision` | the code of the latest revision |

**The scale** is that of the main viewport: the lowest tiling rank among the
viewports drawn to scale (plans and sections).
- If those viewports disagree, it is `AS SHOWN`.
- A key plan inset beside a plan is at its own, smaller scale by design and
  does not make the sheet `AS SHOWN`. On a sheet with no plan or section (a
  key-plan sheet) the key plan's scale is the sheet's.
- If nothing on the sheet is drawn to scale, it is `N.T.S.`.
- A section always states both scales, `H 1:500 V 1:50`, even when they are
  equal. A lone 1:500 leaves the reader to assume the vertical, and that is
  the assumption that goes wrong.
- A denominator prints as a whole number, as a scale rule reads it: 1:250 at
  8 times is `V 1:31`.

**Match lines and key-plan outlines** name the sheet they lead to by its id
(`WorldMark::sheet`). The number is looked up when the mark is drawn
(`mark_label`: `MATCH LINE CH 250.000 - SEE SHEET 3`), so reordering the
sheets cannot make a mark lie.

Removing a sheet cannot make one lie either. The marks that led to it still
name its id, and `new_sheet_ids` counts every id a mark names as taken, so the
next sheet added gets a new one. A mark whose sheet is gone prints its label
alone (`MATCH LINE`), not `SEE SHEET` and the number of a stranger. Example:
a key plan and three tiles, `s1` to `s4`. Remove `s4` and add a legend: the
legend is sheet 4 but its id is `s5`, and the middle tile's match line reads
`MATCH LINE`, not `MATCH LINE - SEE SHEET 4`.

Ids are numbers after a prefix, and a stored set is read unchecked. New ids
follow the highest number in use. An id too near the largest 64-bit count to
have room after it gives the lowest free numbers instead. Nothing throws, and
no id is given out twice.

## The sheet scale ladder

The single-page plot's `STANDARD_SCALES` starts at 1:100. It is unchanged,
along with its tests. Sheets hold details and sections too: a cross section
at 1:100 on a 120 mm cell is only 12 m wide. So sheets use their own ladder,
`SHEET_SCALES`:

1:1, 2, 5, 10, 20, 25, 50, 75, 100, 125, 150, 200, 250, 500, 750, 1000, 1250,
2000, 2500, 5000, 10 000, 20 000, 25 000, 50 000.

It contains every step of the plot ladder. `sheet_scale_at_least(needed)` gives
the first step at or above `needed`: the largest standard scale at which
something needing 1:`needed` still fits. Beyond 1:50 000 it returns `needed`
itself, as `fit_scale` does.

**Round scales for a map that is read, not measured.** An overview's key plan
is read off the title block ("1:6500") and never scaled off with a rule, and
on the ladder it would jump from 1:5000 to 1:10 000, drawing the sheets at
two thirds of the size the paper holds. So a key plan of a series
(`reads_round_scale`) fits itself on a second, finer rule,
`round_scale_at_least(needed)` in `crates/katana_cad/src/plot.rs`: the ladder's
own steps up to 1:100, whole hundreds to 1:1000, steps of 250 to 1:5000, of
500 to 1:20 000, and whole thousands beyond. Worked: 6437 is 1:6500, 1180 is
1:1250, 1001 is 1:1250, 5001 is 1:5500, 20 001 is 1:21 000 (the tests in
`crates/katana_cad/tests/road_sheet_verbs/sheet_series.rs`). The steps grow
with the scale so that each is a number a person says easily and none is
more than about a tenth larger than needed. Rejected: the ladder for these
too (a key plan at half the size it could be is the complaint); any
denominator at all, 1:6437 (correct but unreadable, and a scale bar of
odd lengths).

The scale bar under any scale is round by its own rule: its length is 1, 2
or 5 times a power of ten metres, at most 50 mm of paper, cut in four cells
(1 and 2) or five (5) and labelled at its ends and middle - at 1:6500, 200 m
in cells of 50 m labelled 0, 100 and 200 m - so a round scale needed no
change there.

## Layout: the presets, the ranks, snapping

`tile_viewports(sheet, preset)` lays a sheet's viewports into one of the
app's eight presets. It uses the app's 3 mm gutter, inside the drawing area
inset by 1 mm (`tiling_area`). Each cell is its share of that area less half
the gutter on every side:

| Preset | Id (stored, never renamed) | Cells |
|---|---|---|
| Full frame | `full` | one |
| Two columns | `cols2` | halves side by side |
| Two rows | `rows2` | halves one above the other |
| Quarters | `quad` | four |
| Main and panel right | `sectionR` | main 66% wide, a panel right |
| Main and panel below | `sectionB` | main 64% high, a panel below |
| Main and panel in the corner | `sectionBR` | main 66% high across the top, a panel bottom-right |
| Main and two panels right | `sectionMap3d` | main 64% wide, two panels stacked right |

On A3 the tiling area is 24..409 x 36..286 mm, so "Full frame" is
25.5..407.5 x 37.5..284.5. In "Two columns" the second column starts at 218,
exactly 3 mm after the first ends at 215.

**Every kind has a rank**, and the lowest rank takes the first (largest)
cell:

| Kind | Plan | LongSection | CrossSections | Model3D | KeyPlan | Image | Legend | Notes | SheetIndex | Revisions |
|---|---|---|---|---|---|---|---|---|---|---|
| Rank | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 |
| Minimum (mm) | 35 x 30 | 70 x 45 | 70 x 45 | 30 x 24 | 30 x 26 | 8 x 8 | 16 x 8 | 16 x 8 | 70 x 30 | 50 x 20 |

The app sorted its panels by a table with no entry for its map panels. The
comparator then returned NaN, and a map could land in the big cell. That was
measured: given map, section and 3D view in that order, "Section + map + 3D"
left the map in the main cell. Here a key plan, cross sections and a 3D view
added in that worst order still put the sections in the main cell (a test
says so).

The tiling rules:
- Ties keep the sheet's order.
- Locked viewports and Notes are left where they are; the app placed notes
  by hand too.
- Viewports beyond the cell count are not moved.
- A cell never makes a viewport smaller than its kind's minimum. It grows
  right and down from the cell's top-left corner, as the app's do.

`snap_rect(moving, drawing_area, others, tolerance)` snaps a moving rectangle.
Its left edge, right edge and centre line are compared with every edge and
centre line of the drawing area and of the other viewports. The smallest move
within the tolerance wins, separately on each axis. The line snapped to is
returned for the editor to draw as a guide. A tolerance of 0 turns snapping
off.

## The generators

Each generator returns sheets. None touches a document. Each is
deterministic: the same request gives the same sheets, compared whole in a
test. `add_sheets(document, sheets)` adds a generator's output as ONE undo
step. It gives every sheet and viewport a new id (`new_sheet_ids`,
`new_viewport_ids`) and moves the marks' sheet references with them
(`prepare_for_append`). The paper is A3 landscape with the built-in frame
unless a `SheetTemplate` says otherwise.

**Fit to one sheet: `fit_to_sheet(extent)`.** This gives one plan filling the
tiling area, centred on the extent, at the largest standard scale that holds
it. A 300 x 100 m extent in 385 x 250 mm needs 1 : max(300000 / 385 = 779,
100000 / 250 = 400), so the sheet is at 1:1000. A line along an axis fits by
its length. A single point has nothing to scale to and is refused.

**Tiles: `grid_sheets({area, scale, overlap_m, key_plan, drawn}, &skipped)`.**
- Tiles cover the area at the chosen scale and are centred on it.
- With `drawn`, a tile with nothing drawn in it is left out, and `skipped`
  says how many were ("2 of 6 tiles, with nothing drawn in them"). The
  others keep their places on the grid.
- They are numbered in reading order, among those kept: rows from the top,
  left to right.
- Each tile's plan carries a match line down the middle of every overlap it
  shares with a tile kept, leading to the sheet across it. There is none
  towards a tile left out, which has no sheet to lead to.
- With `key_plan`, sheet 1 shows every kept tile's outline, numbered, at the
  scale that holds them all.
- Not one tile with anything drawn in it is refused (`NotFound`). Without
  `drawn`, every tile is kept.

Example: 400 x 200 m at 1:500 with 10 m of overlap.
- A tile is 192.5 x 125 m, stepping 182.5 m across and 115 m down. That gives
  3 columns and 2 rows: six tiles and a key plan at 1:2000.
- The top-left tile's match lines are at x = 108.75, leading to sheet 3, and
  at y = 100, leading to sheet 5.
- With something drawn only in the top-left and top-middle tiles, they are
  sheets 2 and 3. Nothing leads down to the bottom row. The key plan frames
  375 x 125 m and is at 1:1000.

**What counts as drawn in a tile.** The tile's whole ground counts, overlaps
included, since its plan shows them.
- Headless, it is `draws_in(model, view, box)` (`arrange.rs`), what a plan of
  the drawing draws:
  - an entity by its geometry as a crossing box takes it
    (`katana_cad::selection::touches_box`, the rule `pick_in_box` selects by);
  - a hatched closed boundary by its fill as well;
  - every alignment;
  - construction lines left out, as `drawn_extent` leaves them.
- In the window, it is `plan_draws_in` (`plan_painter.rs`), which adds what
  only the window holds:
  - the road model's outlines, as `draw_road_model` draws them;
  - a visible surface, by its triangles;
  - imagery, point clouds and meshes, by their extents, as `plan_drawn_bounds`
    counts them.

Why the geometry and not the bounding boxes: one diagonal road's box covers
every tile of the grid, so a box test would leave none out. Why not every
pixel: a hatch's interior is drawn, so a tile inside a large fill is kept.
That is the one place the interior counts. An unfilled closed outline - a
lot, a site boundary - draws only its edges.

Why tiles left out keep their places, and the grid is not re-cut around the
data: the tiles kept still meet their neighbours on the same match lines,
and the numbers follow reading order over one regular grid.

**Strips along an alignment: `stripSheets(alignment, name, {scale, overlapM,
from/to chainage, keyPlan})`.**
- Each strip is a plan rotated so the alignment runs left to right across it.
- Strips advance by the strip's length less the overlap.
- A strip is shortened, a tenth at a time, where a curve would bend out of
  it. A test checks every metre of every strip lies inside its viewport.
- Match lines run square across the alignment at each change of sheet,
  labelled with their chainage.

Example: a straight 1000 m alignment at 1:500 with 20 m of overlap gives six
strips (0, 172.5, 345, 517.5, 690 and 862.5 to 1000), each rotated to the
alignment's bearing. The first strip's match line crosses at CH 172.500.

**North-up tiles along an alignment: `along_sheets(alignment, name, {scale,
overlap_m, from/to chainage})`.**
- Each tile is a plan at the scale, NEVER turned: north is up on every
  sheet.
- A tile shows the alignment's next stretch: the longest that fits the tile
  with a twentieth of its width and height to spare each side (the strips'
  0.9). A longer stretch never fits where a shorter one does not (its extent
  only grows), so the end is found by halving, to a tenth of a micrometre.
- The next tile starts `overlap_m` back along the alignment, so neighbours
  both show that much of it; 10 m when not given (`ALONG_OVERLAP_M`, about a
  twentieth of a 1:500 tile, enough for a pit at one sheet's edge to be whole
  on the next).
- A tile is centred on its stretch's middle chainage, so the alignment runs
  through its middle, wherever the stretch then stays inside it (always on a
  straight); round a tight bend, on the middle of the stretch's extent.
- A match line crosses the alignment square at the middle of each overlap,
  `MATCH LINE CH 182.500`, leading to the neighbour.
- Refused: a scale that is not positive, an overlap of a tile's room or more
  (each tile must move on), an empty chainage range.

Example: the straight road (0,0)-(600,450) at 1:500 on A3, 750 m along
(0.8, 0.6). A tile is 192.5 x 125 m and holds 173.25 x 112.5 m of road, so
the rise limits a stretch to 112.5 / 0.6 = 187.5 m. The tiles are 0-187.5,
177.5-365, 355-542.5, 532.5-720 and 710-750, centred at (75, 56.25),
(217, 162.75), (359, 269.25), (501, 375.75) and (584, 438)
(`sheet_series::along_tiles_cover_a_straight_diagonal_road_north_up_each_overlapping_the_next_by_ten_metres`).

Why north-up tiles and not turned strips for utility plans: a utility plan is
read against the ground - the cadastre, the aerial photograph, the other
utility plans and the dial-before-you-dig plans, all drawn north up - and a
reader on site lays the sheet the way the street runs from the north arrow,
the same arrow on every sheet. A strip turned to the road's bearing fits the
road on fewer sheets, but the owner's utility sets (66 A3 sheets for one
corridor) are north-up tiles, and a reader turning every sheet to find north
is the cost the strips' saving buys. Strips stay for road design, where the
long section under the plan wants the road left to right.

**Cross sections: `crossSectionSheets(alignment, name, {interval or stations,
halfWidth, rows, columns, scale, exaggeration, surfaces})`.**
- The stations follow the rule of `katana_cad::section::section_stations`: every interval
  from the start, and the end.
- Each section is cut square to the alignment itself at its true chainage
  (`point_at_station_offset` either side), left to right looking along it, as
  `cross_section_line` draws one. It is not cut at a distance along the
  alignment's chorded polyline. That polyline is shorter than the alignment
  on every curve, so the end chainage fell past its end and was refused.
- Example: east 300 m, a 100 m radius curve, then north 300 m. The road ends
  at CH 557.0796 (200 + 100 pi / 2 + 200); its chords end at 557.0791. The
  last of the sections every 100 m is at CH 557.0796, titled
  `CROSS SECTION CH 557.080`.
- A given station within 0.1 micrometre of an end is taken as the end. One
  further out is refused.
- They are packed rows x columns per sheet, in chainage order down each
  column and then across, and spill onto as many sheets as they need.
- All share one scale and one exaggeration.
- With `scale` 0, the scale is the largest standard scale at which the width
  fits 80% of a cell.
- With `exaggeration` 0, it is the largest of 1, 2, 2.5, 4, 5, 8 and 10 at
  which the deepest sampled section fits 80% of a cell's height. With no
  surfaces it is 1, and each section is centred when drawn.
- Given stations are sorted and duplicates dropped.

Example: 100 m cut every 20 m on 2 x 2 cells gives six sections, four on the
first sheet and two on the second. The scale is 1:500, because a 40 m
section in 80% of a 191 mm cell needs 1:262. Over ground falling 20 m across
the section, the exaggeration is 2: 20 m at 1:500 is 40 mm, and 80% of a
123.5 mm cell allows up to 2.47.

**From imported plot frames: `sheetsFromPlotFrames(model, template,
&skipped)`.** The archive importer keeps each plot frame as a closed polyline
with `plot_frame.*` properties: width, height, scale, rotation, xorigin,
yorigin and the four margins (`docs/interop.md`). Each frame becomes a sheet:
- on the ISO paper its size matches (within 2 mm, either way round);
- its plan viewport is the frame's own window on the paper, kept inside the
  sheet's drawing area;
- the viewport is centred where that window falls on the ground, at the
  frame's scale;
- the frame's own layer is hidden in the viewport.

Where the paper lies comes from the frame's OUTLINE, not from its xorigin,
yorigin and rotation properties:
- the outline's first corner is the paper's corner;
- its first edge runs along the paper's bottom and gives the rotation;
- its last corner is up the paper's left side.

The properties are the file's own. An import with an origin shift (the
default "Shift Alongside" import and the command line's LOCAL option) moves
the outline and leaves the properties as they were. So does a later move or
rotation of the frame. A sheet placed from the properties showed ground
millions of metres from the frame. Width, height, scale and margins still
come from the properties. A mirrored frame is placed inside its outline.

Frames that cannot be read are listed in `skipped` rather than dropped
silently: no size or scale, not an ISO size, margins leaving nothing, or an
outline that is no longer the frame's four corners.

Examples:
- An A3 frame at 1:1000, rotated 30 degrees, with its corner at (1000, 2000)
  and margins L23 R10 T10 B35. Its window's centre (216.5, 161) mm lands at
  (1106.9945, 2247.6801).
- An A3 frame at 1:500 whose file puts its corner at (300000, 6200000),
  imported with that shifted to (0, 0). Its window's centre lands at
  (108.25, 80.5), inside the outline, not near (300108, 6200081).

**The smart layout: `smart_layout(model, request)`.** A request says what to
show, and the layout decides how to lay it out:
- a plan area;
- a plan along an alignment;
- a long section;
- cross sections every N m;
- a 3D snapshot;
- a legend;
- the paper, and a scale or 0 for auto.

The rules:
- **Plan and profile.** A plan along an alignment with its long section
  becomes plan-and-profile sheets. The plan goes in the top cell of "Main and
  panel below", and the long section of the same chainages goes under it at
  the same horizontal scale, exaggerated 10 times (H 1:500 V 1:50).
- **Long section alone.** A long section without a plan takes as many
  chainages per sheet as the sheet's width holds.
- **Plan of an area.** On auto it is one sheet at the fitted scale. At a
  fixed scale it is one sheet when the area fits, and tiles with a key plan
  when it does not. An empty area is refused.
- **3D and legend.** These can go beside the plan, in "Main and panel right"
  (one of them) or "Main and two panels right" (both). That needs three
  things:
  - the plan is the only one: a plan of an area or along the alignment, not
    both;
  - there is no long section;
  - the plan, made for the narrower main cell, still shows everything asked
    of it.

  The plan is made for that cell from the start. On auto its scale is fitted
  to the cell, and the whole plan fits there on one sheet. At a fixed scale,
  an area must fit the cell at that scale, and an alignment must still be one
  strip. When the plan does not fit, it keeps its whole sheet and the 3D view
  and legend go on a sheet of their own after it. The plan is never squeezed
  after it is made: that cut the ends off a strip, and the edges off an area.
- **Cross sections** follow on sheets of their own.
- **Auto** fits everything on as few sheets as it can.

Examples:
- A 300 x 200 m plan with a 3D view and a legend is one sheet: the plan at
  1:1250 in the main cell, the 3D view and legend to its right.
- A 180 m straight road on auto with a 3D view is one sheet. The main cell of
  "Main and panel right" is 251.1 mm wide, so the strip is at 1:750, holding
  188 m, and the whole road is in it. At a fixed 1:500 the cell holds only
  125.55 m. So the strip keeps the whole sheet (191 m), and the 3D view is
  sheet 2.
- A 180 x 100 m area at 1:500 with a legend would need 1:717 beside the
  legend. So it keeps its whole sheet, and the legend is sheet 2. A
  100 x 80 m area needs 1:398 and shares its sheet with the legend.
- A 1000 m road at 1:500, plan and profile, with cross sections every
  100 m, is eight sheets: six plan-and-profile sheets (191 m each), then two
  of cross sections (eleven sections, eight to a sheet).
- The same road on auto is one plan-and-profile sheet at 1:5000.

## Series and their overviews

One set may hold several series. The owner's utility survey of a corridor is
66 A3 sheets: a utilities overview (sheet 1) and 32 plans of the services
but drainage (2 to 33), then a drainage overview (34) and 32 plans of the
drainage alone (35 to 66). Each series' plans hide the other series' layers.

**The series.** `Sheet::series` is a name ("utilities", "drainage"), empty
for none. It is stored in the set's JSON as `series`, left out when empty.
Numbering stays the whole set's: sheet 35 is "35" of 66, not "2" of the
drainage, because the set is issued and referred to as one.
- Every `GENERATE` kind but the register takes `series=` (the sheets it makes
  are of it) and `hidden=layer,layer`: every view it makes that draws the
  drawing (plans, key plans, sections) hides those layers and everything
  beneath them, the viewport's own `hidden_layers` that `VIEW SET hidden=`
  sets. A key plan it makes is of the series too.
- `SHEET SET n series=name` moves a sheet into a series; `series=""` takes it
  out. `SHEETS LIST` and every sheet line end `series="name"` for a sheet of
  one, and say nothing for a sheet of none, so the lines of a set without
  series are what they were.
- The register is the cover of the whole set and takes no series.

**A key plan of a series** (`Viewport::series`, set by `VIEW SET id
series=`):
- outlines only the plans of the sheets of that series
  (`key_plan_outlines_in`), numbered as the whole set numbers them;
- draws them in the overview's look: thin (0.25 mm) dashed black outlines,
  unfilled so the imagery under them reads, each labelled "Sheet N"
  (`outline_caption`) in 2.5 mm bold black on a white ground;
- when automatic, fits them at a round scale (`round_scale_at_least`, "The
  sheet scale ladder"), and so does `VIEW FIT` and `ARRANGE MATCHSCALE`'s
  measure of it (`drawn_scale`).

A key plan of no series keeps the red outlines, the blue "you are here", the
bare numbers and the ladder ("The live key plan"), so every set made before
draws as it did. Rejected: a separate switch for the look. The look follows
from what the key plan is for: one of a series is an overview's map, read by
someone finding which sheet to turn to; one of the whole set is an inset
saying where this sheet is.

### The overview of a series

`overview_sheet({series, notes, scale, paper})` makes ONE sheet, of the
series, named "<SERIES> OVERVIEW":
- **Left**, a column 120 mm wide on A3 (at most two fifths of the tiling area
  on smaller paper) of notes views, stacked top to bottom with the 3 mm
  gutter, each as tall as its words need. The last stands at the foot of the
  column, as a plan's numbered notes stand at the foot of the reference
  overview, the room left over above it. Notes that together need more than
  the column are all shrunk alike.
- **Right**, a key plan of the series filling the rest of the tiling area,
  automatic in centre, and in scale unless `scale=` fixes one, with a north
  arrow and a scale bar.

A note's height is estimated as the painter sets it: under its heading (9 mm)
or its 2.5 mm margin, a line per wrap of each paragraph at 0.75 of the
capitals' height a letter (Arial at the painter's 0.9 width averages 0.63 for
mixed text and 0.84 for capitals), the margin below. An estimate cannot be
exact without the fonts, which the headless generator has not got; the
painter sets text that does not fit smaller, so a note too short is
smaller, never cut.

`GENERATE overview series=name [notes=a,b,...|none] [scale=auto|n]
[hidden=...] [alignments=on|off] [paper= orientation= frame=]` puts it BEFORE the first sheet of
the series, as one step (`GENERATE_SHEETS`), and replies where it went, how
many notes it has, how many sheets its key plan outlines and the scale that
comes to headless (`overview series="drainage" notes=3 outlines=5
scale=3000`), then the sheet. It is drawn on the paper and in the frame of
the series' first sheet unless `paper=`, `orientation=` or `frame=` says
otherwise: an overview is the first page of its series (2026-12-09: the
260825kj overviews came out in the default frame beside plans in the NSW
one; `sheet_series::an_overview_is_drawn_on_its_series_paper_and_frame_unless_the_line_names_its_own`).
Refused: no `series=`; a series no sheet is of
(`NotFound`, naming the set's series); a note the customisation does not
offer (`NotFound`, naming those it does); `replace=on`.

**Alignments on a plan** (`Viewport::alignments`, `VIEW SET id
alignments=on|off`, `GENERATE ... alignments=off`; the sheet editor's
"Alignments drawn" tick). A plan draws the drawing's alignments over it -
centreline, ticks and name - as a road plan wants; a plan set whose corridor
only laid the tiles out (UTILITY PLANSET's) turns them off, so no reader
takes the corridor for a feature. Written in the set's JSON only when off.

**Survey shot marks on a plan** (`Viewport::point_marks`, `VIEW SET id
pointmarks=on|off`, `GENERATE ... pointmarks=off`; the sheet editor's
"Survey shot marks" tick). A point with no symbol of its own is drawn as a
small cross, the mark of a survey shot; off, such a point draws nothing,
while a point whose style has a symbol - a pit, a valve - still draws it.
2026-12-09, the owner's "i dont like the crosses for point survey shots
showing on the plan": UTILITY PLANSET's sheets turn them off, the
services' vertices and the survey's shots being points. Written in the JSON
(`point_marks`) only when off; the reply and `VIEW LIST` say
`pointmarks=off` only when off
(`sheet_series::view_set_pointmarks_hides_a_plans_survey_shot_crosses_and_says_so_until_turned_back_on`).

**The notes come from the customisation.** `CustomisationState::sheet_notes`
lists the notes a customisation offers: a name, a title, the text and an
emphasis (`CustomisationSheetNote`). The NSW customisation names its
overview notes `sui-classification` (the AS 5488.1 classification, on grey),
`plan-warnings` (bold), `pothole-warning` (red), `extent-investigation` and
`extent-potholing` (legend boxes framed magenta and green) and `plan-notes`
(the numbered notes). Without `notes=` an overview takes those of these
names the customisation in use offers, in that order
(`DEFAULT_OVERVIEW_NOTES`); one that offers none gets an overview that is
all key plan. With `notes=` it takes exactly those named, in any letter
case, in the order given, and refuses one not offered; `notes=none` takes
none. A note is copied onto the sheet, so editing it there edits the sheet's
copy only, as a frame's text is the sheet's own once placed.

**The notes view** prints what a note needs:
- its `title` as its heading, underlined, set smaller (down to the text's
  smallest) when wider than the view rather than run past its edge (the
  AS 5488.1 heading did, 2026-12-09); a plain notes view with none still
  says NOTES, an emphasised one with none has no heading (`note_heading`): a
  warning or a legend box is its own words;
- `emphasis` (`Viewport::emphasis`, `VIEW SET id emphasis=`; `note_look`
  reads it): `bold`; `warning`, red and bold; `shaded`, a light grey ground;
  `boxed-magenta`, `boxed-green` (and `boxed-red`, `-blue`, `-black`), a
  0.5 mm frame of that colour with the text centred in it at 3 mm, as a
  legend box naming what an outline of that colour on the plan means. The
  words a person reaches for are read too ("red", "grey", "plain");
  `note_emphasis_from` stores the name. An emphasis a later version wrote
  and this one does not know is drawn plain;
- an emphasised note draws its own edge (its ground, its frame, or none) and
  is not boxed in black as every other view is;
- text that does not fit at its size is set smaller a tenth at a time, down
  to 1.2 mm capitals (`NOTE_SMALLEST_CAP_MM`), before any line is left out.
  Before, a long note was cut off silently.

Why the overview is a generator and not a template sheet: what it shows
depends on the set - which sheets are the series', where their plans lie,
the scale that holds them, which notes the customisation offers - and every
one of those changes as the set is worked on. A generator lays it out from
the set as it is, its key plan stays live, and it is one line for an agent,
as every other layout is. A template would have to be edited by hand to the
series each time; a fixed copy of the key plan would go stale at the first
moved tile.

The tests are `crates/katana_cad/tests/road_sheet_verbs/sheet_series.rs` (the
tiles worked by hand, series and hidden layers, the overview, its notes and
its round scale, the refusals, the JSON, the key plan's filter and caption,
the round scales), the dialog's in
`crates/katana_window/tests/sheet_editor/generate_dialog.rs`, the notes' look in
`sheet_painter::an_emphasised_note_is_shaded_framed_or_red_and_draws_its_own_edge`, and
`cli.generate_along_and_an_overview_lay_out_a_series_with_its_key_plan_first`
and `cli.an_overview_refuses_a_sheet_note_the_customisation_does_not_offer`.

## Storage and undo

**No schema change.** The set is stored as versioned JSON under the
project's metadata key `sheets`. The storage layer keeps any metadata key it
does not read and writes it back unchanged (`ProjectMetadata::unknown_keys`).
So sheets reach a project's file without a migration, and a build older than
this one keeps them intact.

```json
{"format": "katana-sheets", "version": 1,
 "defaults": {"organisation": "...", "surveyor": {"name": "...", "date": "..."}, "logo_asset": "logo.png"},
 "revisions": [{"code": "A", "date": "...", "description": "...", "by": "..."}],
 "sheets": [{"id": "s1", "name": "PLAN",
             "viewports": [{"id": "vp1", "kind": "plan", "rect": [24, 36, 409, 286], "scale": 1000,
                            "centre": [150, 50], "north_arrow": true, "scale_bar": true}]}]}
```

- **Defaults are left out.** Only the format, the version, and each sheet's
  and viewport's id (and a viewport's kind) are always written. Any other
  member is written only when it differs from the default of its type, and a
  member left out reads as that default. The example's sheet is A3
  landscape with the built-in frame, and its plan is not rotated, because
  those are the defaults. So a default never changes without a version
  increase, which lets the reader supply an old version's defaults to an old
  set.
- **Doubles** are written in the shortest form that reads back to the same
  bits, and compared bit for bit against their default, so `-0.0` survives. A
  save and a load give back exactly the set that was saved; a test compares
  it whole.
- **An unplaced viewport's** empty rectangle is the default, so it is left
  out. Any other number that is not finite is refused when the set is
  written, because JSON has no form for it that reads back.
- **A newer version** than this build's (`SHEET_SET_VERSION` = 1) is refused
  (`Unsupported`), not read wrongly. The document then refuses to overwrite
  those sheets (`CommandRejected`) and keeps the text as it was. A new member
  that must survive being saved by an older build also needs a version
  increase.
- **Members added since, at version 1**: a sheet's `series`, and a view's
  `series` (key plans) and `emphasis` (notes) ("Series and their
  overviews"), and a view's `north_style` ("The north arrow"), as the page
  setup's `frame` was. Each is
  left out at its default, empty, so a set without them is written byte for
  byte as before and an older build reads every set this one writes. The
  version was not raised: raising it would make every older build refuse
  every set this one saves, series or none, while all an older build loses
  by saving one with series is the series - the sheets, their plans and
  their notes' words stay - and the owner's sets are made and issued in one
  build. A set written before them reads as of no series (a test reads one),
  and its views follow their frames' north arrows, which on every frame but
  the utility frame is the plain arrow they had.

**Undo.**
- `Document::set_sheet_set(set, step_name)` is the one way in. It records the
  state before and after (the JSON and the set parsed from it) as a single
  command on the document's history, so undo and redo are exact and parse
  nothing.
- Undoing the first sheet ever added leaves the metadata with no `sheets` key
  at all.
- An edit that changes nothing records no step. A refused edit changes
  nothing.
- `Document::sheet_set()` parses the stored JSON once per change. It compares
  the text rather than a revision counter, because `set_metadata` replaces the
  whole metadata and must be seen.

The helpers in `sheet_commands.rs` are each one step:

| Edit | |
|---|---|
| `add_sheets` / `add_sheet(sheet, at)` | append a generator's output, or insert one sheet, with fresh ids |
| `remove_sheet` | the last sheet can go too: an empty set is valid |
| `move_sheet(from, to)` | reorder; marks follow their sheet by id |
| `duplicate_sheet` | a deep copy after the original, `<name> (copy)`, new ids, without the original's typed sheet number |
| `edit_sheet`, `edit_viewport(id)`, `edit_sheet_set` | apply a function to a copy and store the result; a function that returns an error changes nothing |

**The logo.** `import_logo(document, image)` copies the image into the
project's `assets/` directory and sets `logo_asset`, as one step.
- The image must be PNG, JPEG, GIF or BMP, recognised by its first bytes,
  not by its extension.
- It may be at most 4 MiB (`MAXIMUM_LOGO_BYTES`). The logo prints
  53 x 12 mm, which is 1250 x 283 pixels at 600 dpi, so a bigger file is a
  photograph that would ride along in every PDF of the set.
- The stored name is the source's stem made safe for any file system.
- The same image imported again is found and reused. A different image of
  the same name gets a name of its own (`logo-2.png`) and never overwrites
  one an undo could bring back.
- After an undo the file stays in `assets/`; only the name is undone, so a
  redo finds it.
- A drawing not yet saved as a project has nowhere to keep a logo
  (`InvalidState`).

**Cost.** Each edit writes the whole set's JSON once. The undo step keeps the
state before and after, each as the text together with the set parsed from
it, so an undo or redo swaps them back without parsing anything. Only
members that differ from their type's defaults are written.

The C++'s sheet benchmark measured a large set (it went with the C++, and the
Rust has none of its own yet; every number below is the C++'s, and the design
it justified - the whole set written once an edit, both states kept parsed in
the undo step, defaults left out - is the Rust's too): a 10 km road drawn
plan-and-profile at 1:500 with cross sections every 20 m, which is 116
sheets and 607 viewports. It was run with the C++'s `compare_benchmarks.py
--alternate 4` against the first version of this code, with a second copy of
that version as the A/A control. Medians of 12 samples each, release build:

| Benchmark | First version | A/A control | Last C++ version | Ratio |
|---|---|---|---|---|
| `BM_SheetEditViewportAndUndo` (edit one viewport, read, undo, read) | 103.1 ms | 97.8 ms | 7.65 ms | 13x faster |
| `BM_SheetSetToJson` | 24.6 ms | 24.3 ms | 6.3 ms | 3.9x |
| `BM_SheetSetFromJson` (a project being opened) | 39.3 ms | 36.8 ms | 18.7 ms | 2.1x |
| `BM_SheetSmartLayoutLongRoad` (generating the 116 sheets) | 2.16 ms | 1.94 ms | 1.87 ms | within noise |

The A/A control moved by 1-11%. The JSON went from 300,942 bytes to 125,652
(0.42x). What an edit still pays is one write of the whole set. A drag in the
editor should therefore commit once, on release; it should not commit on
every mouse move.

The review fixes changed how the generators append their output and cut
cross sections. The smart layout no longer copies the sheets made so far
into a set for each append, `prepare_for_append` no longer copies the set once
per sheet it numbers, and each cross section is built on the alignment. The
same benchmarks were run again, twice, the fixed build against two copies of
the build before it (`--alternate 4`, then `--alternate 6`). Ratios of
medians, fixed over before:

| Benchmark | Run 1 | Run 2 | A/A control (runs 1, 2) |
|---|---|---|---|
| `BM_SheetSmartLayoutLongRoad` | 0.75-0.79 | 0.65-0.67 | 1.05, 1.03 |
| `BM_SheetEditViewportAndUndo` | 1.06-1.11 | 1.05-1.08 | 0.95, 1.03 |
| `BM_SheetSetToJson` | 1.06-1.22 | 1.07-1.12 | 1.14, 0.96 |
| `BM_SheetSetFromJson` | 0.92-1.14 | 0.91-1.04 | 1.23, 0.88 |

The smart layout is 1.3 to 1.5 times as fast. The other three run code the
fixes did not touch, on the same set (125,652 bytes both times). Their ratios
are at the edge of the A/A spread, and no claim is made for them either way.

## The sheet painter

`crates/katana_window/src/sheet_painter.rs` draws one sheet onto any `Canvas` (`crates/katana_window/src/canvas/painter.rs`): the
editor's canvas and every PDF page go through the same `paint_sheet`, so the
editor shows exactly what plots. It reads no widget and keeps its caches
(frames, cut sections, 3D snapshots, images, the plan painter's) in a
`SheetPaintCache` the caller owns.

- **Order.** White paper, then the viewports back to front, then the frame
  over them, as the owner's app drew it.
- **The frame.** Lines at their measured weights, dashes in paper
  millimetres (flat caps, so a 2.2 mm dash is 2.2 mm). Text in Arial set by
  cap height at a 200 px reference size and scaled, with the 0.82 x factor
  as a painter scale. Field values come from `resolve_fields`; `centred_in`
  values are centred in their cells. A single-line field wider than the room
  to its cell's right edge is squeezed, as the app did. The notes slot wraps
  to its cell. The 14 legend glyphs are the app's procedural glyphs, redrawn
  in a -1..1 box at a 0.18 mm stroke. The logo is `fit_image` in the logo
  slot. The construction guide and faint "YOUR LOGO" / "ORGANISATION" hints
  are drawn only when the options ask (the editor).
- **Plan and key plan.** `paint_plan` on paper through a `PlanFrame` sized to
  the viewport, rotated by minus the viewport's rotation (the world
  direction that runs across the paper), clipped. `auto_scale` picks the
  first of `SHEET_SCALES` at which the drawing - or the viewport's stretch
  of its alignment - fits with 4% to spare; the title block reports the
  scale drawn. Match lines are dash-dot with their label along them; a key
  plan fades the drawing and outlines the other sheets, numbered.
- **Imagery under the plan.** Rasters (an aerial photo, a GeoTIFF), point
  clouds and meshes print beneath the linework, as the plan view
  shows them. A raster is cropped to what the viewport shows and averaged
  down to at most `SheetPaintOptions::raster_dpi_cap` (200 dpi in a PDF, 110 in
  the editor) and 16 megapixels, so a sheet over a 400-megapixel orthophoto
  embeds only its viewport's few megapixels; a cloud is splatted into an
  image of the viewport at the same cap; a mesh's faces are an image at
  the same cap printed at half opacity, or, with View > Meshes Seen from Above >
  Footprints, a 0.13 mm dashed
  outline. `docs/plan_view.md`, "Imagery on paper", has the rule and the
  measurements.
- **Sections.** Cut once per drawing revision from the window's visible
  surfaces along the named alignment, the design profile added when the
  alignment has one. A long section gets a data band (design and ground
  levels at each grid chainage, then the chainage); a cross section gets
  its centreline and a "CH" caption. Crossings are dashed with their layer
  name and a circle at their level. The datum is written inside the plot.
- **3D snapshot.** The 3D view's renderer on a white background, capped at
  200 dpi and 8 megapixels. The dpi cap is the same option the plan's
  imagery is capped by.
- **Legend, notes, image.** A sample line per layer in use (in its paper
  colour and weight); wrapped notes; a project image fitted.

  200 dpi and 8 megapixels.
- **Legend, notes, image.** What the sheet's plans show, a sample each as
  it prints ("The smart legend", below); wrapped notes, headed by their
  title and set as their emphasis says ("Series and their overviews"),
  smaller rather than cut off when they do not fit; a project image
  fitted.
- **Furniture.** North arrow (pointing where world +Y is on the paper; in
  the MGA style with the grid's name and the datum's mark under it, "The
  north arrow"),
  scale bar (1, 2 or 5 times a power of ten, at most 50 mm), and the view's
  title underlined in its bottom-left corner.
- **Problems.** A viewport that cannot be drawn - no such alignment, no
  surface to cut - is outlined and left empty on paper, reported in
  `SheetPaintStats::problems`, and explained inside it in the editor. A plan
  that IS drawn but without part of a surface's style - the contours of a
  style whose interval is too fine to trace are refused
  (`docs/surface_display.md`, "In plan") - adds a line to the same list
  (`vp1: ground (style Fine): contours: an interval of 0.000001 ... not drawn
  - set a larger interval`), which the editor shows in the viewport's panel
  and every plot reports (`PlotReport::problems`, so the Plot dialogs, the
  editor's message and `PLOTSHEETS`' log). The plot is not refused for it,
  as it is not for a finding of the checks; `plan.surface-style` finds it
  before the paper ("Preflight checks"). A sheet that was silently without
  its contours is what this replaces
  (`sheet_painter::a_plan_drawn_without_a_surfaces_contours_says_so_in_the_sheets_problems_and_stays_drawn`).

`plot_sheets_to_pdf` writes the whole set, or chosen sheets, to one vector PDF,
each page the size of its sheet's paper. File > Plot Sheets to PDF and
`katana --plot-sheets out.pdf` use it; a project with no sheets plots one
fitted to the drawing without adding it to the project.

## The sheet editor

File > Sheets (Ctrl+Shift+P) opens `crates/katana_window/src/sheet_editor.rs`, a window
beside the drawing:

- **Sheets** on the left, each with a picture of itself: add, duplicate,
  remove, reorder (drag), rename (double-click).
- **The canvas**: the painter's output, cached and painted again only when
  the document, the zoom or the pan changes. Click to select a viewport;
  drag to move it and the handles to resize it, snapping to the drawing area
  and the other viewports (Alt: no snap); Shift-drag pans the drawing inside
  a plan; arrows nudge (Shift: 10 mm); Delete removes; the wheel zooms and a
  middle or Space drag pans; an empty-paper drag is a rubber band;
  double-click the desk to fit the page. Several viewports at once, the
  clipboard, the paper grid and the rulers are in "Editing on the canvas".
  A drag is ONE command, committed on release.
- **Properties** on the right: a viewport's title, scale (or Auto),
  rotation, centre, exaggeration, alignment and chainages, north arrow and
  its style, scale bar, hidden layers (plans and sections), text, picture, lock, and
  its place on the paper; or, with nothing selected, the sheet's paper,
  orientation, frame and legend block, Choose Paper, and a table of every
  field the frame prints with this sheet's overrides.
- **Toolbar**: Generate Sheets (every layout and option of `GENERATE`; see
  below), New Sheet, Add View, Tile (the eight presets), Title Block
  (organisation, project lines, client, set number and numbering,
  coordinate system, datum, the five sign-offs, notes, revisions and the
  logo), Fit Page, Plot Sheet, Plot All.
- **Menus**: Sheet Set (save, load, append, copy as JSON, Page Setup; "The
  Sheet Set menu and Page Setup"), Edit and View ("Editing on the canvas").

**The editor's lines.** Generate Sheets, Choose Paper and the view fields
below do not edit the set themselves. Each builds the line a person would
type and hands it to `SheetEditor::run_line`, which in the window is the
window's one executor (`MainWindow::run_verb_line`, `desktop.md`, "One
executor: the command runner"): the line is echoed in the command log, kept
in the history, and undone as one step, exactly as if it had been typed. An
editor made without a window (the tests make one) runs the line through the
interpreter's own sheet verbs (`run_sheet_verb`) and posts the line and its
reply through `on_message`. Either way the verb gets the same context
(`sheet_verb_context_for`: what the plan view draws, the visible surfaces, what
a view shows), which the window's command line is given too, so a line
means the same typed or built. A refused line changes nothing, and the
panel is redrawn to show what is stored. The fields that edit the set
directly (title, scale, rotation, centre, north arrow, the grid) are older
and still make their one `edit_viewport` step themselves.

| In the editor | Object names | The line it runs |
|---|---|---|
| On the paper: Left, Bottom, Width, Height in mm | `sheetViewportX`, `sheetViewportY`, `sheetViewportW`, `sheetViewportH` | `VIEW SET id rect=x0,y0,x1,y1`, refused when it misses the paper; a field left as it was keeps its exact value and writes nothing |
| Chainage from, to (long sections, plans on an alignment, and now cross sections) | `sheetChainageFrom`, `sheetChainageTo` | `VIEW SET id from=` / `to=` |
| Cross sections: At chainages with the list, or Every with the interval | `sheetSectionsAtChainages`, `sheetSectionStations`, `sheetSectionsEvery`, `sheetSectionInterval` | `interval=0 stations=a,b,c`, or `stations="" interval=m`, and with no range yet `from=` and `to=` the alignment's whole length: the painter cuts a list when there is one and an interval only over a range (`viewport_stations`) |
| Hidden layers... on plans, key plans, long sections and cross sections | `sheetViewportHiddenLayers`; its dialog `sheetHiddenLayersDialog`, `sheetHiddenLayersList`, `sheetHiddenLayersOk` | `VIEW SET id hide="a" show="b"`, only what the ticks changed, so an entry that is no layer of its own (a parent path) is kept |
| An image view's Browse... | `sheetImageName`, `sheetImageBrowse` | `VIEW SET id file="path"`: copied into the project's assets (`import_image_asset`, up to 32 MB) and named in one step; a headless session opens no file dialog and names the verb |
| A plan's or key plan's North style: As the frame, Plain, MGA zone and GDA mark | `sheetViewportNorthStyle` | `VIEW SET id northstyle=frame\|plain\|mga` ("The north arrow") |
| Choose Paper for This Scale | `sheetChoosePaper`; its dialog below | `SHEET SUGGESTPAPER n scale=... apply=on` |
| Generate Sheets... | `sheetGenerate`; its dialog below | `GENERATE kind ...` |

**Choose Paper** (`sheetSuggestPaperDialog`) takes the scale the sheet's
main plan is to be drawn at (`sheetSuggestPaperScale`: As drawn, a
standard scale, or one typed) and shows at once the paper that holds it
(`sheetSuggestPaperAdvice`, "A1 landscape, 83% full at 1:500"). The advice
is `SHEET SUGGESTPAPER n scale=...` itself, run without `apply=on`, which
changes nothing: the answer Apply (`sheetSuggestPaperApply`) then gives,
worked out by the same code on the same content. Before, the button applied
at once, at the scale the plan was drawn at, with nothing to read first.

**Generate Sheets** (`sheetGenerateDialog`) offers every layout and every
option `GENERATE` takes, and shows the line OK will run
(`sheetGenerateLine`) as the choices change; a line that cannot be typed (a
list of chainages that are not numbers, a window with no breadth) disables
Generate (`sheetGenerateOk`) and says why there. The fields:
- `sheetGenerateLayout` (fit, grid, strips, along, profile, sections, frames,
  register, overview), `sheetGeneratePaper`, `sheetGenerateOrientation` and
  `sheetGenerateFrame` for every layout that takes them, the register and
  the plot frames included (the frames take `frame=`, and the series and
  hidden layers below).
- `sheetGenerateArea` for a fit and for tiles: the whole drawing, the
  current plan view (offered only when the window has one: what it shows,
  `SheetEditor::plan_view_area`), or a window typed in
  `sheetGenerateAreaX0`, `Y0`, `X1`, `Y1`.
- `sheetGenerateScale`; `sheetGenerateAlignment`, whose "(none)" is a fit
  of the area or, for a layout along an alignment, the drawing's only one
  (a layout along an alignment starts on the first); `sheetGenerateFrom`
  and `sheetGenerateTo` for strips at a fixed scale; `sheetGenerateOverlap`
  and `sheetGenerateKeyPlan` for tiles and fixed-scale strips;
  `sheetGenerateDrawnOnly` ("Only tiles with something drawn in them", on
  by default; `empty=off`, or `empty=on` when cleared) for tiles and for a
  fit of an area at a fixed scale, which may spill onto tiles.
- Cross sections: `sheetGenerateNoSections`, or `sheetGenerateEvery` with
  `sheetGenerateInterval` (after a fit's or a profile's plan, or a sections
  layout), or `sheetGenerateAtStations` with `sheetGenerateStations` (a
  sections layout); `sheetGenerateHalfWidth`, and for a sections layout
  `sheetGenerateRows`, `sheetGenerateColumns` and `sheetGenerateVe` (Auto,
  1, 2, 5, 10, 20).
- `sheetGenerateModel3d` and `sheetGenerateLegend` for a fit and a profile;
  `sheetGenerateRotate` for a fit of an area with no sections;
  `sheetGenerateReplace` for all but the register and an overview.
- "Plan tiles along an alignment, north up" (`GENERATE along`) takes the
  alignment, a fixed scale (Auto makes no line and says to choose one), the
  overlap and the chainages.
- `sheetGenerateSeries` (`series=`) and `sheetGenerateHidden` (`hidden=`, the
  layers typed with commas, spaces and empty names dropped) for every layout
  but the register; "Overview of a series" (`GENERATE overview`) needs the
  Series, and takes `sheetGenerateNotes` (`notes=`; empty is the
  customisation's overview notes, `none` none). An overview is put before
  the first sheet of its series, and the editor shows that sheet.

The sheet's own properties take its Series (`sheetSeries`, run as `SHEET SET
n series="..."`); a key plan's, its Series (`sheetViewportSeries`, `VIEW SET
id series="..."`); a notes view's, its Emphasis (`sheetViewportEmphasis`:
plain, bold, a warning in red, a grey ground, boxed in magenta or green;
`VIEW SET id emphasis=...`). Its title is the Title every view has.

The line writes out every option the layout takes, so it says the whole
choice: "The drawing, fitted" with a window, a snapshot and no legend is
`GENERATE fit paper=A3 landscape frame=on area=0,0,200,100 scale=auto
model3d=on legend=off`. The dialog used to lay the sheets out with the
generators itself, always over the whole drawn extent, landscape, with the
built-in frame, with no range for strips, no chainage list and no
exaggeration for sections; through the verb it has all of them, and cannot
come to lay out other sheets than the typed line. The toolbar opens it
without waiting (`open_generate_dialog`), which is how a headless session
fills it; `generate_sheets` still runs it and waits.

The tests are `crates/katana_window/tests/sheets/sheet_painter.rs`,
`sheet_editor.rs`, `crates/katana_window/tests/sheet_editor/sheet_view_options.rs` (each field
above, its line, its one step and its refusal) and
`crates/katana_window/tests/sheet_editor/generate_dialog.rs` (each layout's choices, the line they
make, and the same sheets as that line typed into a second document with
the window's context). `qt_generate_sheets_runs_the_line_it_shows_headless`
fills the dialog in the window by its control names, presses Generate, and
undoes it as one step.

## Sheets on the command line

Everything the editor does to sheets can be typed. The verbs are in
`crates/katana_cad/src/plotting/sheet_verbs.rs`: `runSheetVerb(document,
words)` runs one line and returns its reply, with no window. The
`CommandInterpreter` hands them on, so they work in three places:
- the window's command line;
- `katana_cli` scripts and `-c`;
- `katana --command`.

A person, a script and an AI agent drive the sheets with the same words.
Only plotting needs the window, because it paints.

**The words.**
- Verbs, keys and words are case-insensitive. Separators in a key or field
  name do not matter: `project_line_1`, `ProjectLine1` and `project1` are one
  key.
- A sheet is its number in the set (`3`) or its id (`s3`). A view is its id
  (`vp7`), unique across the set.
- Options are `key=value`. A switch is `on` or `off` (`yes`/`no`,
  `true`/`false` and `1`/`0` also work).
- Double quotes group words (`""` is an empty value). `\n` in a text is a
  line break.
- A scale is `500`, `1:500` or `auto`. A rectangle is `x0,y0,x1,y1` in paper
  millimetres (either corner first).
- Words left over after the sheet are the name or the value, so
  `SHEET RENAME 2 LONG SECTION CH 0 TO 500` needs no quotes.

| Verb | What it does | Undo step |
|---|---|---|
| `SHEETS [LIST]` | every sheet: number, id, name, paper, orientation, frame, legend block, its own fields, and each view's id, kind, scale and rectangle | |
| `SHEETS JSON [path]` | the set's JSON (`sheet_json.rs`), printed, or written to a file | |
| `SHEETS SAVE path` | the JSON written to a file | |
| `SHEETS LOAD path` | the whole set replaced from a JSON file | `LOAD_SHEETS` |
| `SHEETS APPEND path` | another set's sheets from its JSON file put after these, renumbered (`prepare_for_append`); this set keeps its own title block, revisions and page setup; an empty set is refused ("The Sheet Set menu and Page Setup") | `APPEND_SHEETS` |
| `SHEETS CHECK [sheets=1,3-5] [json]` | the preflight checks ("Preflight checks"): `checked 2 sheets: 1 error, 3 warnings`, then a finding a line, `severity code sheet view message="..." fix="..." subject="..."` (`check_reply_line`; `-` for the set or no view); `json` gives `findings_to_json` instead. In the window, with what the painter knows (`SheetVerbContext::check`) | |
| `SHEETS PAGESETUP [style=colour\|grey\|mono] [lineweight=f] [dpi=n] [pattern=text] [filepersheet=on\|off] [frame=name]` | the set's page setup ("Plot styles and output"), printed as `pagesetup style=... lineweight=... dpi=... pattern="..." filepersheet=... frame=...`, or changed; refused whole by `validate_page_setup`. `frame=` is a frame on offer, put on every framed sheet in the same step ("A customisation's title frames") | `PAGE_SETUP` |
| `SHEETS FRAMES` | the frames on offer - the default, then the customisation's - and the set's frame, with a `problem` line for a frame not on offer or not compiled in ("A customisation's title frames") | |
| `SHEET NEW [name] [paper=A1] [portrait] [frame=off] [legendblock=off] [at=n]` | a blank sheet, at the end or at position n; no name numbers it | `ADD_SHEET` |
| `SHEET REMOVE n` / `MOVE n to` / `COPY n` | `remove_sheet`, `move_sheet`, `duplicate_sheet` | `REMOVE_SHEET`, `MOVE_SHEET`, `DUPLICATE_SHEET` |
| `SHEET RENAME n name` | | `RENAME_SHEET` |
| `SHEET SET n [paper=] [orientation=] [frame=on\|off\|name] [legendblock=on\|off] [name=] [series=]` | the sheet's paper and frame; `on` is the set's frame, a name a frame on offer; `series=` the series it is of, `""` none ("Series and their overviews") | `EDIT_SHEET` |
| `SHEET FIELD n field [value]` | the sheet's own value for a field its frame prints (`sheet_number`, `scale`...); `""` clears it; no value prints it, marked `automatic` when the sheet has none | `SET_SHEET_FIELD` |
| `SHEET SUGGESTPAPER n [scale=n\|auto] [apply=on]` | the smallest paper that holds what the sheet's main plan (`main_plan_of`) shows at its drawn scale or `scale=` (`fit_paper_to_viewport`): `sheet 1 view=vp1 scale=500 paper=A0 orientation=landscape frame=a3_landscape fill=0.761`; `apply=on` puts the sheet on it (`choose_paper_for_scale`) | `CHOOSE_PAPER` with `apply=on` |
| `VIEW ADD n kind [option=value...]` | a view placed as the editor's Add View places one, then given the options | `ADD_VIEWPORT` |
| `VIEW SET id option=value...` | | `EDIT_VIEWPORT` |
| `VIEW REMOVE id` | | `REMOVE_VIEWPORT` |
| `VIEW LIST [n]` | every view, with every option it has | |
| `VIEW FIT id` | a plan's or key plan's rectangle fitted to what it shows (`fit_viewport_to_content`) | `FIT_VIEWPORT_TO_CONTENT` |
| `VIEW BESTROTATE id` | a plan turned to the rotation that shows most of it, and scaled to fit (`rotate_to_best_fit`): `rotated vp1 rotation=deg scale=n` | `ROTATE_TO_BEST_FIT` |
| `TILE n preset` | `tile_viewports`, by the preset's id (`sectionR`) or its menu name (`Main and panel right`, no quotes needed) | `TILE_VIEWPORTS` |
| `ARRANGE n` | `auto_arrange`: no two views overlapping, the main view first; `arranged sheet n moved=... overlapping=... unplaced=... mainshrunk=on\|off` and the sheet | `AUTO_ARRANGE` |
| `ARRANGE ALIGN left\|right\|top\|bottom\|hcentre\|vcentre id id ...` | `align_viewports` on the views' sheet (one sheet at a time) | `ALIGN_VIEWPORTS` |
| `ARRANGE DISTRIBUTE across\|up id id id ...` | `distribute_viewports`: equal gaps, the first and last staying | `DISTRIBUTE_VIEWPORTS` |
| `ARRANGE MATCHSCALE from id id ...` | `match_scale`: the views take the scale `from` is drawn at (an automatic plan's as the painter resolves it) | `MATCH_SCALE` |
| `GENERATE kind [option=value...] [replace=on]` | a generator's sheets, appended, or in place of every sheet | `GENERATE_SHEETS` |
| `GENERATE register [paper=] [portrait] [frame=]` | the drawing register and the revision table on a cover put first (`add_register_sheet`); refused when the set has one, and with `replace=on` | `ADD_REGISTER_SHEET` |
| `GENERATE overview series=name [notes=a,b\|none] [scale=auto\|n] [hidden=]` | the series' overview put before its first sheet (`overview_sheet`, "Series and their overviews"); refused with `replace=on` | `GENERATE_SHEETS` |
| `TITLEBLOCK [LIST]` | every shared title-block value, the logo and the revisions | |
| `TITLEBLOCK field [value]` | reads or sets one value | `EDIT_TITLE_BLOCK` |
| `TITLEBLOCK REVISION [LIST]` | the revisions, one a line | |
| `TITLEBLOCK REVISION ADD code date description [by]` | a revision; a code already used is refused | `ADD_REVISION` |
| `TITLEBLOCK REVISION REMOVE code` | | `REMOVE_REVISION` |
| `TITLEBLOCK LOGO path` | `import_logo`; `""` removes the logo | `SET_LOGO` |
| `HELP SHEETS` | every verb and option (`sheet_verb_help`) | |
| `PLOTSHEETS [path] [format=pdf\|pdfs\|png\|tiff] [style=colour\|grey\|mono] [sheets=1,3-5] [dpi=n] [lineweight=f] [folder=path] [pattern=text]` | the window only: the sheets plotted as the Plot dialog and `--plot-sheets` plot them (`parse_plot_sheets`, `plot_request_for`), the page setup giving what is not said; one PDF unless `format=` says otherwise (`folder=` alone is a PDF a sheet); the summary, then `file="path"` a line for each file written | |

**The view kinds** are the stored names (`plan`, `key_plan`, `long_section`,
`cross_sections`, `model_3d`, `legend`, `notes`, `image`, `sheet_index`,
`revisions`), plus some common words: `profile`, `xs`, `sections`, `3d`,
`key`, `register`, `drawing_register`, `revision_table`. A new view is set up as Add
View sets one up (`default_viewport`):
- On an empty sheet it fills the tiling area. Otherwise it gets its kind's
  own size, centred.
- A plan is automatic in scale and centre, with a north arrow and a scale
  bar.
- Sections run along the drawing's first alignment. Cross sections are cut
  half way along it, or half way along the one named by `alignment=`.
- A key plan is automatic in scale and centre and stores no outlines: it
  outlines the sheets' plans where they are when it is drawn, as the
  editor's Add View > Key Plan does ("The live key plan").
- An image view needs `file=path`, which is copied into the project's
  `assets/` as a logo is (`import_image_asset`, up to 32 MB), or
  `text=name` for a file already there.

| View option | Views | |
|---|---|---|
| `rect=x0,y0,x1,y1` | all | refused when it misses the paper |
| `scale=500\|1:500\|auto`, `centre=x,y\|auto` | plan, key plan, sections | `auto` sets `auto_scale` / `auto_centre`; a section's automatic scale is `fit_section`'s ("The automatic section scale") |
| `rotation=deg` | plan, key plan, 3D | the world direction across the paper, counter-clockwise |
| `alignment=`, `from=`, `to=` | plan, key plan, sections | the alignment must exist |
| `stations=a,b,c`, `interval=`, `halfwidth=` | cross sections | |
| `ve=` | sections | vertical exaggeration |
| `tilt=deg` | 3D | 1 to 89 |
| `north=on\|off`, `scalebar=on\|off` | plan, key plan | |
| `northstyle=plain\|mga\|frame` | plan, key plan | how the north arrow is drawn; `frame` follows the sheet's frame. The reply adds a `north` record: the style drawn, `from=view` or `from=frame`, and for `mga` the `label=` and `datum=` the project's coordinate system gives ("The north arrow") |
| `alignments=on\|off` | plan, key plan | whether the drawing's alignments are drawn over it ("Series and their overviews") |
| `pointmarks=on\|off` | plan, key plan | whether a point with no symbol (a survey shot) draws its cross ("Survey shot marks on a plan") |
| `grid=none\|ticks\|crosses\|lines`, `gridinterval=m\|auto` | plan, key plan | the coordinate grid ("The coordinate grid") |
| `legend=this_sheet\|whole_set\|whole_drawing` (or `scope=`) | legend | what the legend lists ("The smart legend") |
| `series=name` | key plan | only that series' sheets, "Sheet N", a round scale ("Series and their overviews"); `""` every sheet |
| `emphasis=plain\|bold\|warning\|shaded\|boxed-magenta\|boxed-green` | notes | how the text is set (`note_look`); `red`, `grey` and `boxed-red`, `-blue`, `-black` are read too |
| `revisions=n\|all` | revisions | the newest n revisions, or every one |
| `locked=on\|off`, `title=text` | all | an empty title is the automatic one |
| `text=text` | notes, image | |
| `hide=layer`, `show=layer`, `hidden=a,b` | all | the view's hidden layers |
| `file=path` | image | |

An option a kind does not have is refused by name (`scale= is for plan,
key_plan, long_section and cross_sections views, not legend`). A view's kind
is fixed: remove it and add another.

**GENERATE** runs a generator and adds its sheets (`add_sheets`), or with
`replace=on` puts them in place of every sheet, as one step:

| Kind | Generator | Options |
|---|---|---|
| `fit` | `smart_layout` of the drawing, `area=` or `alignment=`; with `rotate=on`, `smart_layout_rotated` | `scale=auto\|n`, `model3d=on`, `legend=on`, `interval=`, `halfwidth=`, `rotate=on\|off`, `empty=on\|off` |
| `grid` | `grid_sheets` over the drawing or `area=`, tiles with nothing drawn in them left out | `scale=500`, `overlap=m`, `keyplan=on\|off`, `empty=on\|off` |
| `strips` | `strip_sheets` at a fixed scale; on `auto`, the whole alignment fitted on one sheet (`smart_layout`) | `alignment=`, `scale=`, `overlap=`, `from=`, `to=`, `keyplan=` |
| `along` | `along_sheets`: north-up tiles following the alignment, each overlapping the next | `alignment=`, `scale=500` (fixed; `auto` refused), `overlap=10`, `from=`, `to=` |
| `profile` | `smart_layout`, plan and profile | `alignment=`, `scale=`, `interval=`, `halfwidth=`, `model3d=`, `legend=` |
| `sections` | `cross_section_sheets` | `alignment=`, `interval=` or `stations=`, `halfwidth=`, `rows=`, `columns=`, `scale=`, `ve=auto\|n` |
| `frames` | `sheets_from_plot_frames`, and the frames skipped, with the reason | `frame=on\|off` |
| `register` | `add_register_sheet`: a cover first in the set, the drawing register beside the revision table | `paper=`, `portrait`, `frame=` |
| `overview` | `overview_sheet`: the series' notes and key plan, before its first sheet | `series=` (needed), `notes=`, `scale=auto\|n`, `hidden=` |

`GENERATE fit rotate=on` turns the plan to fill the sheet, as the Generate
dialog's "Rotate the drawing to fill the sheet" always did (see "In the
editor" under "Arranging a sheet"). What is turned is what the plan shows:
the front end's content for a plan of the drawing (with the window's
imagery), else the drawing's outline, or with `area=` the area's four
corners, so a tall area on a wide sheet is turned when that holds it at a
larger scale, and no further than it takes: 100 x 300 m on A3 is 1 : 1250
square and 1 : 1000 turned 56.2 degrees. A plan
along `alignment=` or with sections after it (`interval=`) is refused, as
`smart_layout_rotated` refuses it: a strip already follows its alignment.
The option was added so the dialog's choice has a verb; before, it was the
one Generate choice an agent could not make.

`GENERATE grid` leaves out every tile with nothing drawn in it, and so does
`GENERATE fit` of an area at a fixed scale when the area spills onto tiles
(`GridRequest::drawn`, "What counts as drawn in a tile" under "The
generators"):
- The reply ends `skipped 2 of 6 tiles, with nothing drawn in them`.
- Tiles of which none has anything drawn in it are refused: `nothing is drawn
  in any tile over the area; empty=on keeps every tile`.
- `empty=on` keeps every tile, as before. `empty=` on a fit along
  `alignment=` is refused, since such a plan is never tiled.

Why leaving tiles out is the default: the owner asked for it (2026-10-21),
because a sheet of empty ground is paper wasted and its number on the key
plan leads nowhere. Why the option is kept: a fixed sheet grid, the same
over every issue of a drawing, needs its empty tiles too.

All kinds but `frames` also take `paper=`, `portrait` or `landscape`, and
`frame=`; all but `register` take `series=name` and `hidden=layer,layer`
("Series and their overviews"). `alignment=` may be left out when the
drawing has only one. An
option the kind does not take is refused, and the reply lists the ones it
does. The document holds neither the surfaces a section samples nor
the imagery a plan draws, so the front end supplies them
(`SheetVerbContext`):
- The window passes everything its plan view draws, as the extent `fit` and
  `grid` cover and as what a tile must have in it to be kept (`draws_in`,
  `plan_draws_in`), and its visible surfaces for `sections`.
- Headless, the extent is the drawing's entities, a tile is kept for what a
  plan of the drawing draws in it (`katana_cad::plotting::arrange::draws_in`, through the
  document's spatial index), and each section is centred when drawn at an
  exaggeration of 1.
- `GENERATE` asks for the context once, however many of its choices need it.
- The window also gives `SHEETS CHECK` its checker (`check_sheets_for`: the
  imagery and meshes, the painter's rule for an automatic plan), and
  `ARRANGE MATCHSCALE`, `VIEW FIT`, `VIEW BESTROTATE` and
  `SHEET SUGGESTPAPER` what each view shows with its reference layers
  (`viewport_content` in `crates/katana_window/src/plotting/sheet_arrange.rs`). Headless they check
  the document (`check_document_sheets`) and measure the drawing.
- The context is asked for only by the verbs that need it.

**A whole round trip, headless.** The `--command` lines run before
`--sheets-json` and `--plot-sheets`, so an agent can lay a set out, check it
and plot it in one run, reading each reply on stderr:

```sh
katana <copy-of-project> --command "GENERATE fit legend=on" \
    --command "VIEW SET vp1 grid=ticks" --command "GENERATE register" \
    --command "SHEETS CHECK" --plot-sheets out.pdf
```

The `qt_sheets_agent_headless` test (`tools/check_sheets_agent_headless.cmake`)
runs such a line with every verb above, and the verbs themselves are tested
in `crates/katana_cad/tests/road_sheet_verbs/sheet_agent_verbs.rs`.

**Title-block fields** are the set's shared values (`title_block_value`,
`set_title_block_value`):
- `organisation`, `project1` to `project4`, `client`, `setnumber`;
- `numbering`, the sheet-number pattern, which must contain `{n}`;
- `coordsys`, `datum`, `model`, `notes`;
- `<role>name` and `<role>date` for the locator, surveyor, compiler, reviewer
  and approver.

The frame's own field names (`project_line_1`, `height_datum`) are accepted
too. A project line cleared at the end of the list is removed from it, so
clearing the lines returns the set to its default.

**Replies** are one fact per line, in the `key=value` form the options take,
so an option an agent reads can be typed back. Text values are in double
quotes, with a line break written as `\n` and a backslash as `\\` (and a
typed `\n` in a name, a title, a text or a title-block value is read as a
line break, `\\` as a backslash, and any other backslash as itself, so
`C:\data` needs no escaping). A text typed back as the reply wrote it is
the text stored. The command line has no way to type a double quote inside
a value, so a value holding one (only a loaded set can) is written `\"` and
cannot be typed back. What only describes (a
view's `id=`, `kind=` and `marks=`, a sheet's `views=`) is not an option. Numbers are rounded to a
millionth and written in their shortest form. For example:

```
2 sheets
sheet 1 id=s1 name="PLAN" paper=A3 orientation=landscape frame=a3_landscape legendblock=on views=2
  view id=vp1 kind=plan scale=500 rect=24,36,409,286
  view id=vp2 kind=legend rect=176.5,111,256.5,211
sheet 2 id=s2 name="KEY PLAN" paper=A4 orientation=portrait frame=a3_landscape legendblock=on views=1
  view id=vp3 kind=key_plan scale=auto rect=11,11,199,286
```

An edit replies with what it made: `added sheet 3 id=s5 ...`, `generated 7
sheets: 1 to 7` followed by each sheet, or `view id=vp2 ...` after a `VIEW
SET`. An error names what was refused and why, with a code an agent can test:
- `NotFound`: `no sheet 9: the set has 3 sheets`, a view or alignment that
  does not exist;
- `ParseFailure`: a number or list that cannot be read;
- `InvalidArgument`: a value out of range, or an option a kind does not
  take;
- `AlreadyExists`: a revision code in use;
- `Unsupported` (a newer version) or `ParseFailure` (text that is not a
  set) with "the project's sheets cannot be read": the stored sheets cannot
  be read. Every verb but `SHEETS LOAD` is then refused, so neither a list
  shows them as none nor an edit made on nothing replaces them. `SHEETS
  LOAD` replaces them on purpose, as one step `UNDO` takes back.

**One step each.** Every edit goes through `sheet_commands.rs`, so it is ONE
undo step. An edit that is refused, or has one bad option among good ones,
changes nothing and records nothing: `VIEW SET vp1 scale=100 tilt=45` on a
plan keeps neither. `VIEW ADD` and `VIEW SET` try every option before an image
is copied into the project. The same lines give the same set every time.

**The window and the switches.**
- `PLOTSHEETS path.pdf [sheets=1,3-5] [dpi=300]` is read by the window with
  the interpreter's tokenizer (`CommandInterpreter::tokenize`) and
  `parse_plot_sheets`. It calls the same `plot_sheets_to_pdf` (`sheet_painter.rs`) as
  File > Plot Sheets to PDF.
  - `sheets=` takes numbers, ids, ranges (`2-4`, `s2-s4`) and `all`, in the
    order given.
  - `dpi=` is what 3D snapshots and images are rasterised at, 72 to 1200.
- `katana project --sheets-json out.json` writes the project's sheets and
  exits; `-` writes them to stdout.
- Without `--screenshot`, `--command` lines run before `--sheets-json` and
  `--plot-sheets`, and a refused one fails the run. So an agent can lay out,
  keep and plot in one headless run (`docs/headless.md`):
  `katana project --command "GENERATE grid scale=500" --command SAVE
  --sheets-json - --plot-sheets out.pdf`.

The tests are `crates/katana_cad/tests/road_sheet_verbs/sheet_verbs.rs`, which types lines
through the interpreter:
- every verb, with its reply and its errors;
- each edit undone and redone exactly, one step at a time
  (`sheet_verbs::every_edit_is_one_undo_step_that_undoes_exactly`);
- the JSON saved, loaded and compared whole
  (`sheet_verbs::sheets_json_save_and_load_round_trip_the_whole_set`);
- the same lines giving the same set (`sheet_verbs::the_same_lines_make_the_same_set`).

`cli.sheet_verbs_lay_out_edit_and_list_the_sheets` runs the verbs in
`katana_cli`. `qt_sheets_headless` runs them, `PLOTSHEETS` and both switches
in the window.

## Preflight checks

A plot that comes out with a view under the title block, a plan over empty
ground or a blank "Surveyed by" wastes the paper and the time of whoever
reads it. `crates/katana_cad/src/plotting/preflight.rs` finds such things
before the plot. `check_sheets(set, model, context, options)` reads the sheet
set, the drawing and the project's field values and returns a list of
`Finding`s. It changes nothing and needs no window, and the same input gives the
same findings in the same order.

A finding has:
- a **severity**. `Error`: the sheet is wasted, because something is not
  drawn, is cut off or is covered. `Warning`: probably not what was meant.
  `Info`: worth knowing;
- a stable **code** (below). Codes are never renamed, so an agent can key on
  them;
- where it is: the sheet's position and id, and the viewport's id. A finding
  about the whole set has no sheet;
- a **subject**, what else it names: the field, the other viewport of an
  overlap, the alignment, the sheet a mark leads to;
- a **message** and a **fix**, in words.

The order is fixed. The set's own findings come first. Then each sheet in
turn: the sheet's own findings, then its viewports' from back to front, each
viewport's in the order `preflight_checks()` lists them.

| Code | Severity | Found when |
|---|---|---|
| `field.empty` | Warning (some Info) | a value the frame prints resolves to nothing: the organisation, a sign-off name, the height datum, the coordinate system... |
| `logo.missing` | Info | the logo slot is empty |
| `logo.unreadable` | Warning | the logo named is not in the project or cannot be read |
| `pagesetup.invalid` | Error | the set's page setup would be refused by a plot: a resolution or line weight scale out of range, or a file-name pattern that cannot be expanded (`validate_page_setup`) |
| `sheet.duplicate-id` | Error | a sheet has no id, or an earlier sheet's |
| `sheet.duplicate-name` | Warning | a sheet has an earlier sheet's name, ignoring case and spaces at the ends |
| `frame.unknown` | Error | the sheet names a frame this build does not have, or one the customisation in use does not offer: the default frame prints in its place, and the finding says which and why |
| `portrait.no-frame` | Warning | a portrait sheet asks for a frame; it prints without one |
| `sheet.empty` | Warning | a sheet has no views |
| `viewport.duplicate-id` | Error | a viewport has no id, or one used before in the set |
| `viewport.unplaced` | Warning | a viewport has no rectangle, so it does not print; nothing more is checked on it |
| `viewport.outside` | Error or Warning | off the paper or under the title block (Error); past the drawing area into the margin (Warning) |
| `viewport.overlap` | Warning or Info | a viewport covers part of an earlier one; a panel set wholly inside a view is an inset (Info) |
| `viewport.too-small` | Info | smaller than its kind's minimum (the tiling table above) |
| `scale.invalid` | Error | a fixed scale that is not a positive number; an automatic one with nothing to fit and no usable stored scale |
| `scale.non-standard` | Info | a fixed scale not on `SHEET_SCALES`; the fix names the steps either side. A key plan of a series fixed at a round scale (1:6500, `round_scale_at_least`) is standard for what it is and not reported |
| `plan.alignment-missing` | Warning | a plan or key plan follows an alignment the drawing does not have |
| `plan.empty` | Warning | nothing a plan or key plan draws is in its window |
| `plan.surface-style` | Warning | a plan's window reaches a visible surface whose style cannot be drawn in whole: its contours are too fine to trace (`katana_cad::terrain::surface_plan::surface_style_problems`), so the plot would be without them; the subject is the surface, the message names it, its style and why |
| `text.too-small` | Warning | drawing text in a plan prints under 1.8 mm at the plan's scale |
| `grid.invalid` | Error | a plan's coordinate grid cannot be drawn at the window it is drawn at: its lines would be closer than `GRID_MINIMUM_SPACING_MM` (`plan_grid`) |
| `grid.empty` | Info | a plan's grid interval is wider than its window, so no grid line prints |
| `section.alignment-missing` | Error | a section has no alignment, or names one the drawing does not have |
| `section.alignment-invalid` | Error | the alignment cannot be solved |
| `section.no-stations` | Error | cross sections with no chainage to cut at |
| `section.station-outside` | Error or Warning | a cross section's chainage is off the alignment (Error); a long section's range runs past its end (Warning), or lies wholly off it (Error) |
| `section.no-surface` | Error | no surface to cut, and for a long section no design profile either |
| `image.missing` | Error | an image panel names no file, or one the project does not have |
| `notes.empty` | Info | a notes panel has no text |
| `legend.empty` | Info | a legend lists nothing: the plans it reads, at its scope, show nothing (`compute_legend`) |
| `legend.overflow` | Warning | a legend has more entries than fit (`layout_legend`, the labels measured by Arial's widths) and prints "+N more" |
| `revisions.empty` | Info | a revision table on a set with no revisions prints its headings alone |
| `table.overflow` | Warning | a drawing register or revision table has rows that do not fit, laid out as the painter lays it out (`layout_viewport_table`), and prints "+N more" or "+N earlier" |
| `matchline.dangling` | Warning | a match line or key-plan outline leads to a sheet that no longer exists |

How the harder checks decide:
- **Outside.** The limits are the paper, the frame's title-block box and the
  drawing area (`drawing_area`). They are allowed 0.05 mm, a hand-drawn
  rectangle's rounding. A viewport filling the drawing area exactly is
  inside. A frameless sheet has no title block.
- **Overlap.** Two rectangles overlap when they share more than 0.5 mm on
  both axes, so views snapped edge to edge do not. The finding goes on the
  viewport in front and names the one behind.
- **An empty plan.** The window is the viewport's rectangle at its scale,
  about its centre, turned by its rotation. So a 100 x 10 m window turned 45
  degrees sees a point at (30, 30), which the level window misses.
  - Lines and polylines are clipped against the window itself, not tested by
    their bounding box. A diagonal line whose box covers the window but
    which passes 49.5 m from it is not seen.
  - A window inside a HATCHED closed outline or circle looks at its fill,
    and counts as showing it. Inside a bare outline - a site boundary, a
    buffer circle - there is nothing to see, so the plan is empty unless
    the outline crosses the window.
  - A dimension is seen by everything it draws (its line, arrows and
    label, `query_extents`), not only by the two points it measures.
  - Hidden layers (the view's own and the document's) are left out.
    Alignments count, and so do imagery, point clouds and meshes when the
    caller passes their boxes (`other_content`).
  - An automatic plan is checked where the painter will draw it:
    `plan_window` applies the painter's rule to the model, and the editor
    passes the painter's own `resolve_plan_viewport`. A test compares the two,
    turned, along an alignment, over a mesh alone and with a layer hidden.
  - A key plan is drawn as a plan is, so it is checked as one. Its sheet
    outlines and a plan's match lines count as what it shows. Its own small
    text is not reported: a key plan is a small-scale map of the sheets.
- **Small text.** A text prints `height x 1000 / scale` mm high. A dimension's
  text is its style's height. The finding counts every too-small text in
  the plan's window and gives the smallest. The fix names the largest
  standard scale at which that text reaches the minimum, and the height text
  needs at this scale. Example: at 1:500 a 0.5 m text prints 1.0 mm, so the
  fix is "Plot the view at 1:250 or larger, or make the text at least 0.9 m
  high". `minimum_text_mm` changes the 1.8 mm.
- **Sections** list their chainages as the painter does: the stations given,
  else every interval over the range. A cross section is off the alignment
  when either end of its cut is: `point_at_station_offset` at plus and minus
  its half width. The message names up to three such chainages and the
  alignment's own range.
- **Blank title-block values** are listed once for the set, not once per
  sheet, with how many sheets print them blank: "every sheet", or "1 of 2
  sheets" when one sheet fills the blank itself. A value a sheet sets to
  nothing is blank on purpose and is not counted. Project lines 3 and 4, the
  client and the notes may be blank. Project line 2, the set number, the
  model name and the revision are Info. The rest are Warnings. Only framed
  sheets count, since a frameless sheet prints no title block.
- **Match lines.** Marks leading to removed sheets are counted per viewport
  ("2 match lines and 1 key-plan outline"), and each missing id is named
  once.

`PreflightOptions` changes what is checked:
- `sheets`: check only these sheets. The set's own checks then count only
  these sheets too.
- `minimum_text_mm`, `overlap_tolerance_mm`, `outside_tolerance_mm`: the limits
  above.
- `skip`: codes not to report.
- What the model alone cannot know: `resolve_plan` and `other_content` (above),
  `section_surfaces` (how many surfaces sections are cut from), `logo_readable`
  and `assets`. Each one left unset leaves its check out: no surface finding
  when the surfaces are unknown, no missing-image finding when there is no
  assets folder to look in.
- `surface_problems`: the visible surfaces whose styles cannot be drawn in
  whole, each with its plan box (`katana_cad::terrain::surface_plan::surface_style_problems`). A plan whose
  window box meets one is warned (`plan.surface-style`), once for each such
  surface, in the store's order. Unset when not known (nothing is checked);
  `check_document_sheets` fills it from the document, so `SHEETS CHECK` in
  `katana_cli` and `katana_mcp` has it, and the editor's `preflight_options_for`
  from the painter's own source. The box is the window's bounding box against
  the surface's, as the painter culls: a surface the box misses is not drawn
  and says nothing.
- `index`: a spatial index in step with the model, so a plan's window is
  searched rather than the whole drawing.

For a caller with only a document, `check_document_sheets(document)` supplies
the document's drawing, spatial index, fields, assets folder and whether its
logo file is there. `findings_on_sheets(findings, indices)` keeps what
concerns some sheets: their own findings and the set's. `summarize` counts
each severity. `summary_text` writes the counts ("2 errors, 1 warning, 3
notes"). `finding_line` writes one finding as a log line:

```
ERROR viewport.outside [s2/vp3] PLAN 1:500 (vp3) runs 14.6 mm under the title block: the title block covers it. Fix: Drag it back inside the drawing area, or tile the sheet.
```

`findings_to_json` writes the findings for an agent. Empty members are left
out. `findings_from_json` reads them back to the same findings and refuses
another format, another version, an unknown severity, or a sheet index that
is not a whole number of zero or more.

```json
{"format": "katana-sheet-checks", "version": 1,
 "summary": {"errors": 1, "info": 0, "warnings": 1},
 "findings": [{"severity": "warning", "code": "field.empty", "subject": "organisation",
               "message": "Organisation is blank in the title block of every sheet",
               "fix": "Fill it in on Title Block > Project"},
              {"severity": "error", "code": "viewport.outside", "sheet_index": 1, "sheet": "s2",
               "viewport": "vp3", "message": "...", "fix": "..."}]}
```

**In the editor** (`crates/katana_window/src/plotting/sheet_checks.rs`):
- `preflight_options_for(source)` fills the options from the painter's
  `SheetSource`, and `check_sheets_for(set, source, sheets)` runs the checks
  with them. The checks and the painter then agree about what prints empty:
  - an automatic plan is resolved by `resolve_plan_viewport`;
  - visible imagery, point clouds and meshes are content;
  - only visible surfaces are cut, so a section over a hidden one is
    reported;
  - the surfaces the painter draws are asked whether their styles can be
    drawn in whole (`katana_cad::terrain::surface_plan::surface_style_problems`, the painter's own refusal
    of contours too fine to trace), so a plan the painter would draw without
    them is warned about before the plot (`plan.surface-style`);
  - a logo that did not decode is unreadable.
- The **Checks** dock (`sheetChecksDock`) lists the last run's findings under
  the canvas: severity mark, sheet, view, problem and fix, with the code in
  the tooltip.
  - Errors come first, then warnings, then notes, each in the checker's
    order.
  - Its title and summary line (`sheetChecksSummary`) give the counts.
  - Double-click a row (or press Enter on it) to go to the finding: its
    sheet is made current, its viewport selected, and the fix is shown on
    the status bar (`SheetEditor::show_finding`).
- The toolbar's **Check Sheets** (`sheetCheck`, `SheetEditor::check_sheets`)
  checks every sheet at once and shows the dock.
- After every change to the document, undo and redo included, the checks
  run again once the edits have stopped for 400 ms
  (`SheetChecksDock::schedule`). A drag or a burst of edits costs one run.
  While the editor is closed, a change only marks the findings out of date;
  they are checked once it is shown again.
- **Plot Sheet** and **Plot All** check first. When the sheets being
  plotted have errors, the dock is brought up and the plot's message ends
  "The checks found 1 error on it: the Checks panel lists them". The plot
  goes ahead anyway, with no dialog in the way.
- File > Plot Sheets to PDF and `--plot-sheets` log a summary line and each
  error before plotting (`preflight_log`), and plot.

The tests are `crates/katana_cad/tests/sheetverbs/preflight.rs` (each check with the
smallest set that trips it and the nearest that does not, the order, the
options, the JSON; `plan.surface-style` with a surface just inside and just
outside the window), `crates/katana_cad/tests/road_sheet_verbs/sheet_agent_verbs.rs`
(`SHEETS CHECK` on a document with a too-fine style: the record and the JSON,
mended and hidden), `cli.sheets_check_warns_of_a_surface_whose_contours_are_too_fine_to_plot`
and `mcp_server::the_sheet_checks_warn_of_a_surface_whose_contours_are_too_fine_to_plot` in
`crates/katana_app/tests/mcp/mcp_server.rs`, and
`crates/katana_window/tests/sheet_editor/sheet_checks.rs`.

## Arranging a sheet

Layout advice and tidying, headless first. `crates/katana_cad/src/plotting/arrange.rs`
holds pure functions on world points and on `Sheet` and `SheetSet` values.
`crates/katana_cad/src/plotting/arrange_commands.rs` makes each of them ONE
undoable step on a document, through `edit_sheet`, `edit_viewport` or
`edit_sheet_set`. The sheet editor's Arrange menu calls those steps, and an
agent or a command-line verb calls the same ones.

**Content** is a set of world points; only its convex hull matters.
`drawn_outline(model, layers)` is everything a plan with those layers hidden
draws:
- each entity by its vertices;
- an arc or circle by a polygon whose sides touch it at points 1/32 of a turn
  apart, so the hull holds the whole curve and not only its chords;
- texts and dimensions by their boxes;
- every alignment, chorded to 5 cm.

`viewport_content(model, viewport)` is what a plan or key plan shows: its
stretch of the alignment its source names (sampled every 0.5 m, with every
element change), else the drawing. Given the set, a key plan's content is
the live outlines of the sheets' plans, each automatic plan placed as the
painter places it, and the drawing only when there is no plan to outline;
the outlines it stored when it was made are stale and not counted. A
chainage range wholly off the alignment shows none of it, and then, as the
painter does, the drawing. The
editor adds the window's reference layers and meshes
(`crates/katana_window/src/plotting/sheet_arrange.rs`, `drawing_content`).

### The best rotation

Rotations follow `Viewport::rotation`: radians counter-clockwise, the world
direction that runs across the paper. A drawing turned half a turn needs the
same room, so a rotation returned is in (-90, 90] degrees.

`best_fit_rotation(content, rectangle)` finds the rotation at which the content
fills a rectangle of that shape at the largest scale, exactly:
- It walks the rotating calipers of the hull. Between two orientations at
  which a hull edge lies along or square to the paper, the same vertices are
  widest across and up the paper. There the needed scale is the larger of two
  concave curves, so its least is at an end of the stretch or where width and
  height ask the same scale. Both kinds are tried.
- Of rotations that tie, the one nearest 0 wins (the positive one of two
  equally near).
- A result within 1 degree of a multiple of 90 is snapped to it, at the scale
  that costs (`ROTATION_SNAP_DEGREES`).

It returns a `RotationFit`: the rotation, the turned content's width, height
and middle, the exact scale, and the first of `SHEET_SCALES` at or above it.

Examples, in the A3 tiling area (385 x 250 mm):
- A 300 x 100 m rectangle lying along 30 degrees is turned back 30 degrees,
  at 1 : 300000 / 385 = 779.2. Along 120 degrees the answer is -60, not 120.
- The thin triangle (0, 0), (100, 10), (100, -10) fits best where its width
  and height ask the same scale: tan t = 0.5875, t = 30.43 degrees, at
  1 : 237.1 against 1 : 259.7 square.
- A line fits along the rectangle's diagonal.

A drawing turned only to gain a scale no one can print is a drawing with a
north arrow askew for nothing. Two more functions work on the standard
ladder:
- `least_rotation_to_fit(content, rectangle, scale)` is the rotation nearest
  north-up at which the content fits at 1 : `scale`. It is 0 when that
  already fits. When no rotation fits, the message says what the best needs.
- `best_standard_rotation(content, rectangle)` is the least turn that reaches
  the largest STANDARD scale any rotation reaches. A 450 x 20 m strip along
  45 degrees needs 1 : 2000 square and 1 : 1168.8 along its length; it is
  turned only 3.62 degrees, the least turn that reaches 1 : 1250.

`rotate_to_best_fit(viewport, content)` turns a plan or key plan by
`best_standard_rotation` inside its rectangle, less the painter's 4% to spare
(`AUTO_SCALE_SPARE`). It centres the view on the content, gives it that scale
and turns automatic scale and centring off. The painter's automatic fit
measures the drawing's box, which a turned drawing overfills.

### Paper and scale

`suggest_paper(content, {scale, rotation, frame, share_across, share_up})` is
the smallest ISO sheet whose tiling area holds the content at that scale:
A4 to A0, landscape before portrait at each size. The shares say how much of
the area the content may use, for a main view beside panels. A portrait sheet
has no frame, so its area is the paper less 10 mm, inset 1. When not even A0
holds it, the answer is `NotFound`, and the message names the scale at which
A0 would. Examples:

| Content | Scale | Sheet | Why |
|---|---|---|---|
| 100 x 60 m | 1:500 | A4 landscape | 200 x 120 mm in 271.64 x 176.18 |
| 200 x 100 m | 1:500 | A2 landscape | 400 mm is wider than A3 landscape (385) and A3 portrait (275) |
| 100 x 300 m | 1:1000 | A3 portrait, no frame | 300 mm is higher than A3 landscape (250); 275 x 398 holds it |
| the same, turned 90 degrees | 1:1000 | A3 landscape | |
| 272 x 100 m | 1:1000 | A3 with the frame, A4 without | A4's frame leaves 271.64 mm, its paper less 22 mm 275 |

`suggest_scale(content, sheet, rotation)` is the largest standard scale at
which the content fits the sheet's tiling area.

`fit_paper_to_viewport(sheet, id, content, scale)` is "Choose paper for this
scale":
- The sheet goes on the smallest paper that holds what the view shows at
  that scale, with the painter's 4% to spare, in the share of the tiling area
  the view takes now.
- `apply_paper` then maps every placed view from the old tiling area onto the
  new one, so the layout keeps its proportions.
- The view keeps the scale and is centred on its content. Its automatic scale
  is turned off, so the larger paper does not choose another.

For example, 500 x 300 m at 1 : 1000 filling an A3 sheet is 520 x 312 mm
with room to spare. That needs A2 landscape, 545.27 x 354.36. The same plan
beside a legend has 251.1 of the 385 mm across, so it needs 797 mm of tiling
width and gets A0.

### Arranging the views

`auto_arrange(sheet)` removes the overlaps between the unlocked views inside
the tiling area:
- Locked views stay where they are, and the others keep clear of them.
- The main view, the lowest tiling rank (ties in the sheet's order), keeps
  its place and size.
- Every other view that overlaps nothing kept before it, lies inside the
  tiling area less half a gutter and is no larger than the main view stays.
  One that has strayed outside that is brought back first.
- The rest are packed in rank order into the free space, one gutter from
  everything. Each goes to the highest, then the left-most, place it fits,
  the order a sheet is read in.
- An unplaced view is packed at the size of the cell tiling would give it.
  So a plan and a legend with no place yet land exactly in "Main and panel
  right".
- When they do not all fit, they shrink together in 5% steps, never below
  their kind's minimum. Next, every view but the main one is packed again.
  Only then is the main view made smaller, from its top-left corner, in 10%
  steps. A view that gives way is never made larger than the main view.
- A main view with no place yet, or in the way of a locked view, is packed
  first, with the rest, and nothing packed after it is made larger than it.
- A view with no room even at its minimum stays where it was, and the views
  placed after it keep clear of it.

It is deterministic, and a sheet arranged completely does not change when it
is arranged again. What it could not place is reported
(`ArrangeResult::overlapping`, `ArrangeResult::unplaced`) and left where it
was.

The other commands act on a list of ids, so a multiple selection plugs
straight in:

| Function | What it does |
|---|---|
| `align_viewports(sheet, ids, edge)` | lines the views up on the outermost of their `left`, `right`, `top` or `bottom` edges, or on the middle of the box round them (`hcentre`: one vertical line; `vcentre`: one horizontal line). One view alone aligns to the tiling area. A locked view counts where it is and does not move |
| `distribute_viewports(sheet, ids, axis)` | equal gaps `horizontal`ly or `vertical`ly: the first and last stay and the others move between them; needs three that can move. When the views between are wider together than the room between the first and the last, equal gaps would lay them over each other: that is refused (`InvalidArgument`, saying both sizes) and nothing moves |
| `match_scale(set, ids, from_id)` | the views, on any sheet, take `from_id`'s scale and lose their automatic scale; a section matched to a section takes its exaggeration too; views with no scale are left out |
| `fit_viewport_to_content(viewport, content, area)` | the rectangle grows or shrinks about its centre until the content, with 5% round it, just fits at the view's scale (`FIT_SPARE`), never below the kind's minimum and kept inside the drawing area; the view is centred on its content. A section measures (chainage or offset, level) points, the level exaggerated |

`AlignEdge` and `DistributeAxis` read and write those names (`align_edge_from`,
`distribute_axis_from`), for a command line.

### One step each, for the editor and for agents

`arrange_commands.rs` records each of these as one step. An edit that
changes nothing records none, and a refused one changes nothing. When the
caller gives no content, it is gathered from the document's drawing with
`viewport_content`.

| Call | Step |
|---|---|
| `auto_arrange_sheet(document, sheet_index)` | `AUTO_ARRANGE` |
| `align_viewports(document, sheet_index, ids, edge)` | `ALIGN_VIEWPORTS` |
| `distribute_viewports(document, sheet_index, ids, axis)` | `DISTRIBUTE_VIEWPORTS` |
| `match_scale(document, ids, from_id, from_scale)` | `MATCH_SCALE` |
| `fit_viewport_to_content(document, id, content, scale)` | `FIT_VIEWPORT_TO_CONTENT` |
| `rotate_to_best_fit(document, id, content)` | `ROTATE_TO_BEST_FIT` |
| `choose_paper_for_scale(document, id, content, scale)` | `CHOOSE_PAPER` |

An automatic view is measured at the scale it is drawn at. `drawn_scale`
applies the painter's rule to the content: the first standard scale that
holds it with 4% to spare, measured about the content's middle for an
automatic centre and about the view's own centre otherwise. A view along an
alignment is measured by the content's points, any other by the four
corners of the content's box, as the painter measures the drawing's box; so
a turned automatic plan is matched at the scale it prints at. The editor
passes the painter's exact answer instead. `main_plan_of(set, sheet_index)` is
the plan "Choose paper" acts on: the sheet's first placed plan, else its
first placed key plan.

### In the editor

The toolbar's **Arrange** button (`sheetArrangeButton`, its menu
`sheetArrangeMenu`) and an **Arrange** submenu at the top of the canvas's
context menu hold:

| Command | Object name | Acts on |
|---|---|---|
| Auto Arrange | `sheetArrangeAuto` | the sheet |
| Align Left, Right, Top, Bottom, Centres Horizontally, Centres Vertically | `sheetAlignLeft`, `sheetAlignRight`, `sheetAlignTop`, `sheetAlignBottom`, `sheetAlignHCentre`, `sheetAlignVCentre` | the selected views (one alone to the tiling area), or every view |
| Distribute Horizontally, Vertically | `sheetDistributeHorizontal`, `sheetDistributeVertical` | the selected views, three or more (fewer is refused, so views not chosen never move), or every view on the sheet |
| Match Scale To... | `sheetMatchScaleMenu`, each item `sheetMatchScale_<id>` (`sheetMatchScaleNone` when there is none) | the selected views, or every scaled view on the sheet, take the chosen view's scale as drawn - an automatic section's fitted scale and exaggeration |
| Fit View to Content | `sheetFitToContent` | the selected plan, or the sheet's main plan |
| Rotate to Best Fit | `sheetRotateToBestFit` | the same |

The Match Scale list is filled when it opens: every view in the set drawn to
a scale, but the selected one, with the scale it is drawn at. The ids come
from `arrange_targets`, the one place the selection is read: the whole group
chosen on the canvas (`selected_ids`), whichever of it is the primary. Every command
reports what it did, or why it did nothing, in the status bar and the log.

With nothing selected, the sheet's properties have a **Choose paper for this
scale** button (`sheetChoosePaper`). It is disabled on a sheet with no plan,
and opens Choose Paper ("The sheet editor"): the scale, the advice at it,
and Apply, which runs `SHEET SUGGESTPAPER n scale=... apply=on`.
The Generate dialog's "The drawing, fitted" has **Rotate the drawing to fill
the sheet** (`sheetGenerateRotate`), which writes `rotate=on` on its
`GENERATE fit` line, and so calls `smart_layout_rotated`:
- On an automatic scale, the plan is turned when that buys a larger standard
  scale, and left square otherwise.
- At a fixed scale that would need tiles, or a sheet of its own for the 3D
  view and legend, the plan is tried turned on one sheet, beside its panels.
  The tiles stay when it does not fit.

The strip above, generated fitted, is one sheet at 1 : 2000 square and at
1 : 1250 turned 3.62 degrees.

The tests are `crates/katana_cad/tests/sheetverbs/arrange.rs`,
`crates/katana_cad/tests/sheetverbs/arrange_commands.rs` and
`crates/katana_window/tests/sheet_editor/sheet_arrange.rs`. The last paints a turned
plan at 4 px a millimetre and finds each corner of the strip inked where the
view's rotation, centre and scale put it, so the rotation means to the
painter what it means to the model.

## The drawing register and the revision table

A set of drawings is handed over with a cover that lists its sheets and the
revisions they have been through. Two viewport kinds draw those lists as
ruled tables:

| Kind (stored as) | Columns | Rows |
|---|---|---|
| `SheetIndex` (`sheet_index`), the drawing register | SHEET No. \| TITLE \| SCALE \| PAPER \| REV | a row per sheet, in the set's order; the sheet it is drawn on shaded light grey |
| `Revisions` (`revisions`), the revision table | REV \| DATE \| DESCRIPTION \| BY | `SheetSet::revisions`, newest at the top - the newest is the last in the list, the order they were issued in, not the latest date or code; with `revision_limit` N only the newest N (0: every one) |

The heading across the top is the viewport's title, else `DRAWING REGISTER`
or `REVISIONS` (`automatic_title`). A table writes no title in the corner as
the views do. Both kinds tile (rank 8 and 9, after Notes, so the register
takes the big cell) and need at least 70 x 30 and 50 x 20 mm. Neither is
drawn to scale, so a sheet of tables is `N.T.S.`.

**The rows are the title blocks'.** `drawing_register(set)` reads each sheet's
fields through `resolve_fields`, so the register cannot disagree with the
sheets:
- the number is the one the numbering pattern gives the sheet where it is
  now (`format_sheet_number`), or the one typed on it. Move a sheet and its row
  moves and is renumbered with it;
- the title is the sheet's name, or its typed `sheet_name`;
- the scale is what its title block reports (`sheet_scale_text`). An automatic
  plan scale is decided first, as the painter decides it for the title block
  (`resolved_sheet_set` in `crates/katana_window/src/plotting/sheet_tables.rs`), so a
  plan drawn at 1:2000 is not listed at the 1:500 it was stored with. An
  automatic key plan is fitted to the sheets' outlines, as the painter fits
  it, and an automatic section's scale and exaggeration are the fitted ones
  (`resolve_section_viewport`). Preflight lays a register out with the same
  scales (`PreflightOptions::drawn_set`), and `SHEET FIELD n scale` in the
  window prints them;
- the revision is the one typed on the sheet (its `revision` field), else
  the set's latest - the last in `SheetSet::revisions`.

**The layout is headless.** `crates/katana_cad/src/plotting/tables.rs` lays a
table out: every rule, every text and its anchor in paper millimetres, the
text size, the rows shown and the rows left out. The painter only draws what
it is given, shading first, then rules, then text. The tests check the
layout without pixels. Text is measured by a function the caller passes: the
painter passes its own font's, so what was measured is what is drawn. Without
one, `estimate_text_width` uses Arial's published advance widths, the same on
every machine.

| Rule | Value |
|---|---|
| Text | 2.5 mm caps, stepping down by 0.1 mm to no less than 1.8 mm, condensed to 0.9 |
| Heading, header | the heading bold at 1.25 times the text; the column headers bold |
| Row | 2 cap heights; each further line of a wrapped description 1.5 more |
| Padding | half a cap height each side of a cell's text |
| Rules | 0.25 mm round the box, under the heading and the header, and between blocks; 0.13 mm between rows and columns, down to the foot of the box, so a short list is a ruled form with room below |
| Columns | each as wide as its widest text; TITLE and DESCRIPTION take what is left, and the description wraps at spaces and starts a new line at each line break |

**Fitting.** The layout takes the first of these that holds every row:
1. the largest text at which the rows fit one block of columns;
2. the register only: the largest at which they fit two blocks side by side,
   each with its own header. A revision table stays one block, so an older
   revision is never level with a newer one;
3. otherwise the smallest text in as many blocks as are wide enough, with as
   many rows as fit and a last line counting the rest, grey and right-aligned
   (`+57 more`, or `+12 earlier` for revisions). The painter reports the
   viewport (`vp3: 57 of 100 rows do not fit; make the view larger`), and the
   editor shows that under its properties.

A size that fits but presses any line below 0.8 of its width is tried only
after every size that does not, so a long title is set a size smaller rather
than squeezed to half its width. A line still too wide is squeezed to its
cell, as the frame's fields are. Example: 100 rows in 200 x 89.2 mm need the
1.8 mm text in two blocks of 22 rows. The last line of the second block is
the count, so 43 rows are shown and `+57 more`.

**The cover sheet.** `register_sheet(set, paper)` makes a sheet named
`DRAWING REGISTER` with the register in the big cell of "Main and panel
right" and the revision table in the panel beside it. It has no utility
legend, which explains symbols a cover does not draw. A set that already
has a register anywhere is refused (`AlreadyExists`, naming the sheet): two
registers would be two lists to keep in step. `addRegisterSheet(document,
paper)` puts it FIRST in the set with new ids (`prepare_for_append`), as ONE
undoable step, and returns its id. The other sheets are numbered one on, and
their marks follow them by id.

**In the editor.**
- Generate Sheets has the layout "Drawing register (cover sheet)"; scale and
  "Replace" do not apply to it.
- Add View has "Drawing register" and "Revision table". Every Add View action
  is named `sheetAddView_` and the kind's stored name, such as
  `sheetAddView_revisions`.
- A revision table's properties have "Newest revisions" (`sheetRevisionLimit`,
  All for 0), one step per value.
- An empty revision table says in the editor, never on paper, that revisions
  are added under Title Block.

**The revision in the title block.** A frame text showing the `revision`
field prints the current revision: typed on the sheet, else the set's
latest. The built-in frame has no such text, and it is left as it was
measured; its sheets show their revisions in a revision table. A frame
written for Katana names the field directly, `REV {revision}`, and
`parse_frame` reads that as a field text.

**Storage.** The kinds are stored by their names above. `revision_limit` is
written only when it is not 0, and a value that is not a whole number of at
least 0 is refused rather than read as some other count.

The tests are `crates/katana_cad/tests/plotting/tables.rs`,
`crates/katana_window/tests/sheets/sheet_tables_painter.rs` and
`crates/katana_window/tests/sheet_editor/sheet_register_editor.rs`.

## The smart legend

A legend that lists every layer of the drawing tells the reader about things
that are not on the sheet. A set strung along a road then names the whole
survey on every page. So a Legend viewport lists what the sheet's plans
actually SHOW, each entry with a sample drawn exactly as the plan prints it.

The logic is headless, in `crates/katana_cad/src/plotting/legend.rs`:
`compute_legend(model, set, sheet_index, scope, options)` is a pure function of
the model, the set and the options. The painter, the editor, a test and an
agent all get the same list from it.

**What is shown.** An entity is listed when all of these hold:
- it is visible, and on a layer the document shows;
- the plan does not hide its layer (`hidden_layers`, children with their
  parent);
- its SHAPE meets the plan's window on the ground. The window is the
  viewport's rectangle at its scale about its centre, turned by its
  rotation. A turned viewport shows its rotated rectangle, not the box
  around it.

Example: a strip 100 x 10 mm at 1:1000, turned 45 degrees about the origin,
is 100 m along the diagonal and 10 m across it. The point (40, 0) lies inside
the box around the strip, but 28 m from the strip's middle line, so it is not
listed. A line from (30, 0) to (38, 0) is not listed either: its own box lies
inside the strip's box, but the line never meets the strip.

The finer rules:
- A symbol reaches half its size past its point. That is the size its
  style gives it on the ground; a symbol sized on paper (a style with no
  size) is judged by its point alone, so one whose point lies just outside
  the window is not listed although a sliver of it prints at the edge.
- A hatched area that covers the whole window is shown, although none of its
  edges is in the window.
- Dimensions are not listed.
- Key plans are not counted: they show the drawing faded, as a map of the
  sheets.
- An entity that two plans show is counted once.

**Grouped by what prints.**
- An entity drawn in a style of the drawing (a library linestyle or symbol,
  or the style a survey code gave it) is grouped with that style's other
  entities, whatever their layers.
- Any other entity is grouped by its layer. A style name the drawing has no
  style for counts as no style.
- Within a group, each kind of mark is an entry of its own: a symbol, a plain
  point, a line (lines, arcs, polylines and circles), a filled or hatched
  area (a closed polyline) and a text. A point and a line of one layer print
  differently.

**Labels.** An entry's label is the description the survey code library
gives the code its entities carry, when every coded entity of the entry
agrees on it. Otherwise it is the style's or the layer's name. A point's
field code is looked up by its string name, so `SP1 ST` finds the rule
`SP*`. A style's own description is not used: in practice it holds a colour
name or the import's provenance, not words for a reader. The survey code
library is optional: without one, every label is a name.

**Look.** An entry is drawn with the look most of its entities resolve to
(`resolve_display`: colour, weight, linetype, symbol and its size, hatch). A
tie goes to the look of the entity with the lowest id.

**Order.** Symbols, then points, lines, areas and texts, each sorted by label
with letter case folded. The same input always gives the same list.

**Scope** (`Viewport::legend_scope`, a new member at the end of `Viewport`):

| `LegendScope` | Stored as | Lists what is shown by |
|---|---|---|
| `ThisSheet` (the default) | left out | the plans of the legend's own sheet |
| `WholeSet` | `"legend_scope": "whole_set"` | every plan of the set |
| `WholeDrawing` | `"legend_scope": "whole_drawing"` | the whole drawing, every entity shown in the document |

A sheet with no plan lists what the set's plans show, and a set with no plan
lists the whole drawing. `Legend::scope` says where the fall-back led. An
unplaced plan (one with an empty rectangle) shows nothing. An unknown
`legend_scope` is refused when the set is read.

**Automatic plans.** A plan on automatic scale or centre shows the window the
painter chose. The painter passes its own rule (`resolve_plan_viewport`), so
the legend lists what the plan beside it drew. Without it, `fitted_plan_window`
applies the same rule to the model. It does not count imagery and meshes,
which the model does not hold.

**On the paper** (`crates/katana_window/src/plotting/legend_painter.rs`):
- The heading reads LEGEND.
- Each entry has a sample cell of 10 x 3.6 mm and its label in capitals
  beside it, 1.8 mm high.
- `layout_legend` flows the entries down columns and then across. Each column
  is as wide as its widest label needs, and the rows are shared evenly
  between as few columns as hold every entry.
- A label wider than its column is squeezed to it.
- When the entries do not all fit, the last place says how many are left
  out, in grey. Example: a panel 40 x 60 mm holds one column of ten rows, so
  thirty layers print nine samples and "+21 more".

Each sample goes through the same resolution the plan painter uses, so a
legend cannot show a mark the plan does not print. Colours go through the
paper colour rule (`paper_colour`), so white prints black.

| Kind | Sample |
|---|---|
| Line | a library linestyle's own strokes through the shared style painter (`crates/katana_window/src/customisation/style_painter.rs`), else a model linetype's dashes, else a plain line, in the entry's weight; a style's symbol at each end, as the plan puts one at every vertex |
| Symbol | the symbol at its plotted size: a size on the ground at the legend's scale, the library definition's own, or the plain mark's for a built-in shape. It is shrunk only when it would not fit its cell |
| Point | the plain point mark, 2 mm across, as on the plan |
| Area | a swatch filled or hatched with the entry's pattern, outlined as a line of the entry is |
| Text | "Abc" in the entry's colour |

A size on the ground (a symbol in metres, a world linestyle, a hatch's
spacing) is drawn at `Legend::scale`. That is the scale of the first plan on
the legend's sheet, else of the first plan the entries came from, else the
legend viewport's own.

**In the editor.** A Legend viewport's properties have a **Lists** choice
(control name `sheetLegendScope`): what this sheet's plans show, what every
sheet's plans show, or everything in the drawing. A change is one undo step.
Under the choice, a line (`sheetLegendSummary`) says what the legend lists
now and where a fall-back led, for example "3 entries from 2 plans of the
set - this sheet has no plan".

**For an agent.** Every step is a function with parameters:

| Function | Does |
|---|---|
| `legend_for(document, viewport_id)` | the legend a Legend viewport lists, at its own scope, with the document's spatial index and survey code library. `NotFound` for no such viewport; `InvalidArgument` for one that is not a legend |
| `set_legend_scope(document, viewport_id, scope)` | sets the scope as one undoable step (`LEGEND_SCOPE`). An unchanged scope records no step |
| `compute_legend(model, set, sheet_index, scope, options)` | any sheet at any scope, headless |
| `legend_json(legend)` | the entries as JSON: kind, label, style, layer, code, colour, weight, linetype, symbol and its size, hatch and count, every member written |
| `to_string` / `legend_scope_from` | `this_sheet`, `whole_set`, `whole_drawing` |

The tests are `crates/katana_cad/tests/sheetverbs/legend.rs` (visibility by rectangle
and rotation, hidden layers, grouping, labels, order, scopes, storage, the
flow into columns), `crates/katana_window/tests/sheets/legend_painter.rs` (each
kind of sample, a symbol inked in its cell at its plotted size, the panel on
a sheet, "+N more") and `crates/katana_window/tests/sheet_editor/legend_properties.rs`
(the scope choice in the editor).

## The coordinate grid and the live key plan

Two things a plan viewport works out for itself. The geometry of both is in
`katana_cad`, with no window: `crates/katana_cad/src/plotting/plan_grid.rs` and
`crates/katana_cad/src/plotting/key_plan.rs`. The painter only strokes and sets
what they return, so both are tested without pixels
(`crates/katana_cad/tests/plotting/plan_grid.rs`, `key_plan.rs`) and then once
more on paper (`crates/katana_window/tests/sheets/plan_grid_painter.rs`,
`plan_grid_editor.rs`).

### The coordinate grid

A plan or key plan viewport has two members for it, at the end of `Viewport`:

| Member | JSON | |
|---|---|---|
| `grid_style` | `grid_style`: `none`, `ticks`, `crosses`, `lines` | `GridStyle`; `None` by default |
| `grid_interval` | `grid_interval` | metres between lines; 0, the default, is automatic |

Both are written only when they are not the default, like every member, and
an unknown style name fails the parse (`to_string`, `grid_style_from`).

**The interval.** An automatic grid (`automatic_grid_interval`) is spaced at 1,
2 or 5 times a power of ten metres: of those, the one whose lines fall
nearest 50 mm apart on the paper, nearest by ratio. So 1:500 has 20 m (40 mm
apart), 1:1000 has 50 m (50 mm), 1:2000 has 100 m, and 1:750 has 50 m
(67 mm, which is nearer 50 than 27 mm is). Every step of `SHEET_SCALES`
lands between 40 and 67 mm. A grid closer than 2 mm on the paper
(`GRID_MINIMUM_SPACING_MM`) is refused rather than drawn as a grey smear: the
plan is still drawn, and the painter reports why (`vp1: a 0.5 m grid at
1:1000 is 0.5 mm apart on the paper; ...`).

**The styles.**
- `Lines`: light grid lines right across the viewport, 0.13 mm in grey.
- `Crosses`: a 3 mm cross at every intersection, 0.18 mm in ink. Only a
  whole cross is drawn; one the border would cut reads as a tick that is not
  there.
- `Ticks`: a 2.5 mm tick in from the border where each line meets it,
  0.18 mm in ink, and nothing inside.

**The ground's grid, not the paper's.** The lines are eastings and northings
of the world, so on a rotated viewport they run askew across the paper. Each
line is clipped to the viewport's rectangle, and its ends are on whichever
edges it meets.

**The labels.** One where each line meets an edge: `E 305 200`,
`N 6 250 400`.
- Thousands are grouped with a space (`grouped_coordinate`). Decimals appear
  only when the interval needs them: none for whole metres, one for 0.5 or
  2.5 m, two for 0.25 m (`grid_decimals`). Nothing prints as `-0`.
- 1.8 mm capitals, set along their edge (reading up the sides), 0.8 mm in
  from it, or past the tick for ticks.
- Each is knocked out on white, 0.4 mm all round.
- A label is kept only when it lies wholly inside the viewport, clear of the
  view's title, scale bar and north arrow, and at least 1.5 mm clear of the
  labels already kept (`PlanGridOptions::label_spacing_mm`): two closer than
  that read as one label run on into the next. The painter passes the exact
  boxes those three knock out (`PlanGridOptions::keep_out`), so a label never
  sits over the title or the scale-bar corner, and never half-under either. Labels are taken bottom,
  left, top, right, and along each edge in order, so the same grid always
  keeps the same ones.

`plan_grid(viewport, placement, options)` gives all of it on the paper: the
lines, what is stroked (`PlanGrid::strokes`), the crosses, and the labels
with their anchor, angle, justification and knock-out box. The placement is
the viewport's scale and centre once "auto" is decided: `stored_placement`
for a fixed viewport, or what the painter resolved. `plan_paper_to_world`,
`plan_world_to_paper` and `plan_footprint` are the viewport's mapping both ways,
and the ground under its rectangle.

`set_plan_grid(document, viewport_id, style, interval)` sets both members as
ONE undoable step. It refuses a viewport that is not a plan or a key plan
(`InvalidArgument`), a missing one (`NotFound`), and an interval that is
negative or not finite. Setting what the viewport already has records no
step. In the editor a plan's properties have a Grid list (`sheetGridStyle`)
and a Grid interval box (`sheetGridInterval`, which shows "Auto" at 0, and
what that is now in its tooltip). They are a front end to `set_plan_grid`
and make the edit after the frame that took it, since the edit rebuilds
the panel they are on.

### The live key plan

A key plan used to draw the outlines stored in its marks when it was made.
Those were a snapshot: pan a tile, rescale it, add, remove or reorder the
sheets, and the key plan went on showing the old outlines. Now the outlines
are worked out whenever the key plan is drawn.

`key_plan_outlines(set, sheet_index, place)` gives one `KeyPlanOutline` for
every placed plan viewport on every sheet. Key plans and sections are not
outlined. Each outline has:
- the ground under the plan's rectangle, from its rectangle, scale, centre
  and rotation (`plan_footprint`);
- its sheet's id, index and viewport id;
- `label`, the number the sheet prints now: its typed `sheet_number` if it
  has one, else the set's numbering pattern (`printed_sheet_number`). So the
  numbers follow a reorder at once;
- `current`, set on the key plan's own sheet: "you are here";
- `labelled`, false for a plan whose centre lies inside a larger plan of the
  same sheet (an inset), whose number is written once already.

`place` decides where an automatic plan's ground is. The painter passes
`resolve_plan_viewport`, so an outline is exactly where its sheet draws.
`fit_plan_placement` is the same fit, headless, and a test holds the two
together.

**Without a window.** The painter fits an automatic plan over everything the
window shows, and that includes imagery, point clouds and meshes that only
the application holds. `place_plan(model, viewport)` is the same rule over the
model alone: the viewport's stretch of its alignment, else what the model
draws less the viewport's hidden layers, with the alignments included. It
also has a form that takes the set and the sheet index, which fits an
automatic key plan to every outline. `model_placer(model)` is the `place` a
command line hands `key_plan_outlines`. For a drawing of entities and
alignments they give what the painter gives, and a test holds them to it.
So `plan_grid(viewport, place_plan(model, set, sheet, viewport))` is the grid a
sheet plots, worked out without drawing it.

**On paper.**
- The other sheets are outlined in red (0.35 mm) over a faint red fill.
- The key plan's own sheet is drawn over them in blue (0.5 mm), with a
  stronger blue fill.
- The numbers go on last, so no fill covers one. Each is sized to its
  outline (1.2 to 3 mm capitals), so a small sheet's number stays inside it.
- A key plan of a series is drawn otherwise - only that series' sheets,
  dashed black, "Sheet N", at a round scale - as "Series and their
  overviews" says.

A key plan's stored `SheetOutline` marks are no longer drawn, since they are
the stale copies. Its other marks, match lines, still are. The editor's Add
View > Key Plan stores none, and neither does `VIEW ADD keyplan`. The tile
and strip generators still store them, and they still reserve their sheets'
ids (`new_sheet_ids`). Preflight and arrange ignore them too: preflight checks
an automatic key plan at the window it is fitted to, and counts its live
outlines as what it shows; arrange fits it to them.

**An automatic key plan** (`auto_scale` or `auto_centre`) fits the union of
the outlines (`fit_key_plan`), and the drawing only when the set has no plan to
outline. Before, it fitted the drawing alone, so a sheet over ground outside
the drawing's extent fell off it, and a stray entity far away shrank every
sheet to a speck. The painter and
the editor resolve it through the four-argument `resolvePlanViewport(viewport,
source, set, sheetIndex)`. For every other viewport that gives the same as
the two-argument form.

Example: a key-plan sheet and two plans 100 x 50 mm at 1:1000. Sheet 2 is over
E 950..1050, sheet 3 over E 1050..1150, both over N 1975..2025. A key plan
200 x 150 mm at 1:2000 over (1050, 2000) outlines sheet 2 at x 150..200 and
sheet 3 at x 200..250, y 162.5..187.5 on the paper, numbered 2 and 3. Pan sheet
3's plan 100 m north and its outline is 50 mm higher at the next paint. Move
sheet 3 ahead of sheet 2 and the same outline reads 2. Put a key plan on
sheet 2 and sheet 2's own outline is the blue one.

## The north arrow

A plan's or key plan's north arrow (`Viewport::north_arrow`) points where
the world's +Y is on the paper: grid north. It is drawn in one of two
styles (`north_arrow::NorthStyle`, `crates/katana_cad/src/plotting/north_arrow.rs`):

- **Plain**, the arrow every sheet had: a circle, an arrowhead half filled,
  "N" at its tip.
- **MGA**, the arrow of the owner's utility plans, which are north up: the
  same arrow, with the grid's name under it ("MGA Zone 56") and the datum's
  mark under that - "GDA" over "2020" (or "94") in a rounded box.

**The words come from the project's coordinate system, never from a typed
label.** `north_arrow::north_words` reads the code the project stores
(`EPSG:7856`, `project_crs.rs`) and nothing else: EPSG:7846 to 7859 are
GDA2020's MGA zones 46 to 59 and EPSG:28348 to 28358 GDA94's zones 48 to 58
(the register's codes, 7800 + zone and 28300 + zone, the zones
`project_crs.rs` offers). Any other system - geographic, UTM, Albers, a WKT
or PROJ string with no code, or none at all - is labelled "Grid North" with
no datum mark: no zone is read from words or guessed. The one rule serves
the window, the PDF and every reply, so a plan cannot name a zone its
coordinates are not in. Rejected: a label typed on the view or the frame
("MGA Zone 56" as text). It goes stale silently - a project moved to
another zone, a sheet set appended from another job, or GDA94 work
re-issued in GDA2020 keeps the old words over new coordinates, and nothing
checks them. The project's system
is already set, once, and already printed in the title block; the arrow
says the same thing from the same place. The title block's own
`coordinate_system` text (`SheetDefaults`) is not read: it is free text for
a person ("MGA2020 Zone 56"), and reading the zone out of it would be the
guess refused above.

**A view's style or its frame's.** `Viewport::north_style` is the view's
choice, or `None` to follow its sheet's frame: `Frame::north_style`, the
frame description's `north_style` member (plain when absent). The utility
frame (`resources/plot_frames/nsw_a3_utility_cross_section.json`) says
`mga`, so a plan on it carries the MGA words unasked; the default frame
says nothing, so every existing sheet keeps its plain arrow. The frame
counted is the one the sheet is DRAWN in (`north_arrow::sheet_north_style`,
through `frame::frame_drawn_as_itself`, the rule `resolve_sheet_frame`
follows): a sheet naming the utility frame under a customisation that does
not offer it is drawn in the default frame, with the default's plain arrow.
No frame (an empty id, portrait paper) is plain. `effective_north_style` is
the one answer, for the painter and the verb's reply.

**Drawn.** The painter (`crates/katana_window/src/sheet_painter.rs`) puts
the words in a column under the arrow: the label 1.2 mm under the circle,
1.6 mm capitals, then the 8 x 6 mm mark, "GDA" and the year in 1.5 mm bold
capitals. The column is centred on the arrow and moved left only as far as
keeps a wide label 1.5 mm inside the view; the arrow never moves, so
changing the style changes nothing above the words. The whole column is
knocked out white, and a coordinate grid's labels keep off it as they keep
off the plain arrow (`north_box`).

**Surfaces.**
- Command line, CLI and MCP: `VIEW SET id northstyle=plain|mga|frame` (and
  `VIEW ADD ... northstyle=`), one `EDIT_VIEWPORT` step. The view's line
  ends `northstyle=mga` when the view chose one; the reply adds a record
  saying what will be drawn and why: `north view=vp1 style=mga from=view
  label="MGA Zone 56" datum="GDA 2020"`, or `from=frame`, or `datum=none`
  off MGA. Anything else is refused: `northstyle= is plain, mga or frame`.
- Window: the North style list of a plan's properties
  (`sheetViewportNorthStyle`: As the frame, Plain, MGA zone and GDA mark),
  which runs that line.
- Stored: the view's `north_style` in the set's JSON, left out when it
  follows its frame (version 1 kept; "Storage and undo").

The tests are `crates/katana_cad/tests/plotting/north_arrow.rs` (the words
for each kind of system, the frames' styles, the JSON),
`crates/katana_cad/tests/road_sheet_verbs/north_style.rs` (the verb, its
reply and refusals), the painter's
`sheet_painter::the_mga_arrow_writes_the_projects_zone_and_a_gda_mark_under_an_arrow_that_stays_put`,
`sheet_painter::a_project_off_mga_is_labelled_grid_north_and_has_no_gda_mark` and
`sheet_painter::a_plan_on_the_utility_frame_carries_the_mga_words_unless_it_chose_the_plain_arrow`,
the editor's
`sheet_view_options::a_plans_north_style_is_chosen_in_its_properties_as_a_view_set_line`,
and `cli.view_set_northstyle_mga_names_the_projects_mga_zone_and_gda_mark`
and `cli.view_set_refuses_a_north_style_that_is_not_one`.

## Section smarts

A long section or a cross section viewport fits itself to what it shows,
keeps its labels off one another, shades its cut and fill, and says what
each service it crosses is and how deep. Every decision made with numbers is
headless, in `katana_cad`, so an agent reads the same numbers the sheet
prints:

| Module (`crates/katana_cad/src/plotting/`) | What it decides |
|---|---|
| `section_fit.rs` | the automatic scale and exaggeration (`fit_section`, `fit_exaggeration`, `SECTION_EXAGGERATIONS`), the label steps (`label_step`, `round_step_at_least`, `step_text`, `grid_values`), the plot's layout (`section_plot_layout`), a viewport's area, stations and half width (`section_drawing_area`, `viewport_stations`, `viewport_half_width`) |
| `section_annotation.rs` | the design and ground series (`design_series`, `ground_series`), levels (`level_at`, `level_range`), cut and fill (`cut_fill_at`, `cut_fill_text`, `earthwork_regions`, `outline_area`), a crossing's note (`own_level`, `crossing_note`) and where labels go (`place_labels`) |

The painter is `crates/katana_window/src/plotting/section_painter.rs`
(`paint_section_viewport`, `fit_section_viewport`). It measures its text and
draws what those decide. It draws through the sheet painter's paper, pens
and text setter (`SectionCanvas`), so every colour and weight still passes
through `paper_pen`, `dashed_pen` and the `TextSetter`. The tests are
`crates/katana_cad/tests/plotting/section_fit.rs` and `section_annotation.rs`
without pixels, and `crates/katana_window/tests/sheets/sheet_sections.rs` and
`section_editor.rs` on paper and in the editor.

### The automatic section scale

A section viewport with `auto_scale` is drawn at a scale and an exaggeration
chosen for it (`fit_section`):
- **What must fit across.** A long section's chainage range
  (`source.chainage_from` to `chainage_to`), or the whole alignment when the
  range is empty. A cross section's two half widths. With `auto_centre` off,
  the span is measured both ways from the viewport's centre.
- **What must fit up.** The levels shown: every series' samples over that
  range, the levels of the crossings drawn (hidden layers left out), and at
  a cross section the design profile's level at the centreline
  (`level_range`). All the cross sections of one viewport share one scale and
  one exaggeration, the deepest setting it.
- **The plot** is what the viewport leaves once its title strip, its level
  labels and its data band or axis values are taken out
  (`section_plot_layout`). The level labels are measured, so the fit is for
  the plot that is drawn. The section fills 90% of it each way
  (`SECTION_FIT_FILL`).
- **The scale** is the largest of `SHEET_SCALES` at which the span fits the
  plot's width, and at which the depth would still fit its height at true
  scale: a deep, narrow section is drawn smaller rather than out of its plot.
- **The exaggeration** is then the largest of `SECTION_EXAGGERATIONS` (1, 2,
  2.5, 4, 5, 8, 10, 20) at which the depth fits the height
  (`fit_exaggeration`). One that gives the vertical scale a whole denominator
  is preferred: at 1:750, 2.5 (V 1:300) rather than 4 (V 1:187.5). A section
  with no depth (flat, or nothing sampled) takes the flat value: 10 for a
  long section (H 1:500 V 1:50, as long sections are drawn), 1 for a cross
  section. The cross-section generator uses the same ladder, so a generated
  section and a fitted one agree.

The painter decides it once per paint, in the same step that decides an
automatic plan's scale (`SheetPainter::run`). So the viewport's title
(`LONG SECTION H 1:750 V 1:75`) and the title block's scale cell report the
scale drawn. A cross-section viewport with one station keeps its title
`CROSS SECTION CH 120.000`, and its scale is in the title block.
`resolve_section_viewport` (`crates/katana_window/src/sheet_painter.rs`) gives the same
answer without painting; the editor shows it as the tooltip of the scale
box.

Example: a 180 m road whose levels span 9 m, in a long section filling the
A3 drawing area. The band leaves a 363 x 210 mm plot. 180 m in 90% of
363 mm needs 1:551, so the scale is 1:750. At 1:750, 90% of 210 mm holds 9 m
up to 15.75 times, so the exaggeration is 10: `H 1:750 V 1:75`.

A stored scale that is not a positive number (the JSON is read unchecked)
is reported as a problem and the viewport is left empty.

### Labels that do not collide

- **Steps from measured widths.** The grid along the section is the
  smallest round step (1, 2 or 5 times a power of ten) at least 10 mm apart
  at which its widest label, as the painter measures it, still clears its
  neighbours by 2 mm (`label_step`). A finer step writes more decimals
  (`step_text`: 0.5 gives one, 0.25 two), so the widest label is measured
  for each step tried. A data band's values are turned across their row, so
  there their height is what must clear. The level step up the side is at
  least 7 mm on the paper.
- **The plot is laid out around its labels.** The column left of the plot is
  as wide as the widest level label (or the band's row names), so no level
  is drawn outside the viewport. A band that would leave the plot less than
  30 mm high gives way to plain axis values.
- **Placing.** Every label inside the plot (the datum, the key of series,
  the centreline's levels, each crossing's note and offset) is placed by
  `place_labels`: in priority order, each takes the first of its candidate
  places that lies inside the plot and clear of every label placed before.
  The labels nearest the middle go first. A label with no free place is
  dropped, never drawn over another; the notes dropped (a crossing's, the
  centreline's levels) are counted in `SheetPaintStats::section_notes_dropped`.
  The level labels, axis values, band columns and caption are placed the
  same way inside the viewport.
- **Nothing outside the viewport.** Lines, shades and labels are clipped to
  the viewport, and a long section with a chainage range is cut to exactly
  that range.
- **What cannot be drawn is said.** A section with no room in its viewport,
  a range that lies off its plot, or a stored scale, chainage, centre or
  width that is not a finite number is reported in
  `SheetPaintStats::problems` and outlined empty, as any viewport that
  cannot be drawn is; it is not counted as drawn.

### Cut and fill

`earthwork_regions(design, ground)` gives the regions between the design and
the ground. The design is the first series whose name starts with "design",
in any case (the alignment's grade line, `design ROAD`, or a design surface);
the ground is the first other series (`design_series`, `ground_series`).
- Where the ground is above the design the region is CUT, shaded light red.
- Where it is below, it is FILL, shaded light green.
- Regions split where the two lines cross between samples, at the crossing
  point on the straight lines between them, and at a gap in either.
- They are drawn under the grid and the lines.

A long section's data band gains a **CUT/FILL** row when it has both: the
design less the ground at each column, signed to three decimals (`+2.500`
fill, `-2.500` cut, `0.000`; `cut_fill_text`). A cross section writes the
design and ground levels at its centreline beside it, and the cut or fill
between them (`DESIGN RL 25.000`, `GROUND RL 23.500`, `FILL 1.500`), with a
tick across the centreline at each level. Its design level is the design
series', else the alignment's profile's. The note goes clear of the
services' lines when it can. Among services close either side it goes
across one, masked, but only after the services' own notes have their
places.

The long section's design profile is shifted by the alignment's start
chainage, so the design lies over the ground however the chainages are
numbered.

### Services crossed

Each line the section crosses that has a level is marked with a ring at it
and noted (`crossing_note`):
- **The level** is the entity's own (its vertex heights, straight between
  the two either side of the crossing; `own_level`), else the level the
  section found under it.
- **The depth** is the ground less its own level at the crossing: `WATER RL
  22.00 D 1.70`. Above the ground (an overhead line) it is a height:
  `POWER RL 36.00 H 6.00`. A line draped on the ground has no depth.
- The note is stood up beside its line, above or below its marker, on
  either side, never across another crossing's line or the centreline.
  When the whole does not fit, the layer alone is written. Its offset
  (cross section) or chainage (long section) is written under the marker.
- A crossing on a layer the viewport hides is neither drawn nor noted.

### A chainage range

A long section whose source has a range shows exactly that range: the plot
ends at its two chainages, drawn heavier, and nothing of the section is
drawn past them. Each end is written in full just inside it (`30.000`,
`150.000`), in the chainage row with its levels above. Without a range the
range is the whole alignment, ends labelled the same way.

### In the editor

A section's scale box offers Auto, as a plan's does. With Auto the
exaggeration box is disabled, since it is chosen with the scale, and a fixed
scale chosen from Auto keeps the exaggeration Auto drew. The tooltip is
worked out through the canvas's own cache (`SheetCanvas::paint_cache`), so a
selection cuts nothing again. New long
sections and cross sections are added with Auto on. Setting it is the usual
one-step `edit_viewport` (`viewport.auto_scale = true`).

Cross sections are cut at the chainages listed or every so many metres over
the chainage range, and both sections have their hidden layers, which the
painter leaves out as it does a plan's; the fields and the lines they run
are in "The sheet editor".

## Plot styles and output

A sheet set is plotted in a PLOT STYLE and to one of several OUTPUTS, all
chosen by plain data, so the Plot dialog, `katana --plot-sheets` and an agent
make the same call and get the same files.

**The colour mode** is `katana_cad::plot::PlotColourMode` in
`crates/katana_cad/src/plot.rs`, carried by `PlotSettings::colour_mode`
with `PlotSettings::line_weight_scale` beside it. The rule lives in the model,
in `katana_cad::plot::paper_colour` (a pen or a letter) and `katana_cad::plot::paper_fill_colour` (an
area), so the plan painter, the sheet painter and the frame agree:

- **Colour** prints as drawn (white still prints black under
  `white_to_black`).
- **Greyscale** prints every colour as the grey of its `katana_cad::plot::luminance`, the
  Rec. 601 luma in integers, so a colour keeps its lightness.
- **Monochrome** prints every pen and letter black. A FILL is black when its
  luminance is below `katana_cad::plot::MONOCHROME_FILL_THRESHOLD` (128) and paper white
  otherwise, as a one-ink plotter prints it: dark areas stay solid, light
  tints drop out and leave their (black) outline. The paper's own white -
  the page, a knock-out behind a label, the key plan's fade - is never a
  colour of the drawing and stays white in every mode; a fill's alpha is
  kept, so a faint tint stays faint.

In the sheet painter the mode is applied in ONE place: `paper_pen`,
`dashed_pen`, `TextSetter` and the `paper_fill` helper call `plot_ink` and
`plot_fill` (`crates/katana_window/src/plotting/plot_style.rs`), and every image placed
on a sheet - the logo, an image viewport, the 3D snapshot - passes through
`plot_image`, which greys it (a photograph is printed grey, not thresholded,
in monochrome). A plan viewport follows because the plan painter takes the
same `PlotSettings`. **The line weight scale** multiplies every pen width on
paper (0.1 to 5): a check plot at 0.7, a bold one at 1.4; text, dash lengths
and symbol sizes are unchanged.

**The page setup** is `katana_cad::plotting::page_setup::PageSetup`
(`crates/katana_cad/src/plotting/page_setup.rs`), kept at the end of
`SheetSet` and in its JSON as `page_setup` (each member only when it is not
the default): the colour mode (by name), line weight scale, resolution (50 to
1200 dpi, 300 by default), the file-name pattern and whether a PDF plot is a
file per sheet. `katana_cad::plotting::page_setup::set_page_setup` changes it as one undoable step
("PAGE_SETUP"). The pattern takes `format_sheet_number`'s `{n}`, `{n:02}`,
`{N}` and `{set}`, plus `{name}`, `{number}` and `{id}`; the default
`{set}{n:02} {name}` names the third sheet of set C "C03 PLAN TILE 3".
`katana_cad::plotting::page_setup::sheet_file_names` expands it, sanitises the result for every file
system (`katana_cad::plotting::page_setup::sanitise_file_name`: forbidden characters to '-', device
names prefixed, 120 bytes at most) and tells repeats apart with " (2)".

**A selection** is text: `katana_cad::plotting::page_setup::parse_sheet_selection` reads "1,3-5"
(positions from 1, in the order given, each once), sheet ids ("s7") and
""/"all", and refuses a sheet that is not there or a backward range saying
which; `katana_cad::plotting::page_setup::format_sheet_selection` writes the short form back.

**The outputs** are `crates/katana_window/src/plotting/plot_output.rs`: a
`PlotRequest` (sheets, `PlotFormat`, style, dpi, destination, pattern, title)
given to `plot_sheets` writes

- `pdf`: one vector PDF, a page a sheet, each page the size of its paper;
- `pdfs`: a PDF a sheet in the destination folder, named by the pattern;
- `png`, `tiff`: a raster a sheet at the dpi, with the resolution recorded
  in the file; one grey channel when the mode is not Colour. TIFF is written
  by `crates/katana_window/src/plotting/tiff_writer.rs` (baseline, Deflate), a
  writer of Katana's own, as the C++ had (Qt's TIFF plugin was not on every
  platform), so the file is the same wherever it is written;

and `print_sheets` writes the sheets as the pages of a PDF for a printer, a
page a sheet on the sheet's paper, scaled down to fit (and reported) when the
printer's paper is smaller; handing that PDF to the operating system's print
queue is not written yet, and answers Unsupported (`plot_output.rs`). `validate_plot_request` and `planned_files` check a request and list
its files without writing anything; the `PlotReport` lists the files
written, the sheets, every problem and whether it was cancelled. Every file
is written under a temporary name and takes its own only when it is
complete (`SaveFile`), so a cancelled or failed single PDF leaves no
half a set and an earlier file as it was.

**Progress.** `plot_sheets` calls a `PlotProgress` before each sheet;
returning false cancels before the next one. The Plot dialog
(`crates/katana_window/src/plotting/plot_dialog.rs`, `PlotDialog`) only collects a
request; `plot_with_progress` then runs it on the GUI thread behind an
application-modal progress dialog (`plotProgress`) with Cancel, so the
sheets cannot be edited while they are painted, and the plot paints from a
copy of the set. The editor's Plot Sheet and Plot All and File > Plot
Sheets to PDF open the dialog; its "Keep these settings" box stores the
choice as the page setup. Sheet Set > Page Setup changes the page setup
without plotting ("The Sheet Set menu and Page Setup"). On the command line, `--plot-sheets` takes
`--sheets`, `--format pdf|pdfs|png|tiff`, `--plot-style colour|grey|mono`,
`--dpi` and `--line-weight-scale` (`docs/headless.md`).

The tests are `crates/katana_cad/tests/plotting/page_setup.rs`,
`crates/katana_window/tests/sheets/plot_style.rs`, `crates/katana_window/tests/sheets/plot_output.rs` and
`crates/katana_window/tests/sheet_editor/plot_dialog.rs`.

## The Sheet Set menu and Page Setup

The Sheets editor's first menu, **Sheet Set** (`sheetSetMenu`,
`crates/katana_window/src/plotting/sheet_set_menu.rs`), keeps the whole set in a file
and changes how it plots without plotting. Each item runs the `SHEETS` line
a person would type through the editor (`SheetEditor::run_line`; in the
window, its one executor), so the log shows what to type and each edit is
one step:

| Item | Object name | The line | Step |
|---|---|---|---|
| Save Sheet Set As... | `sheetSaveSet` | `SHEETS SAVE "path"` | |
| Load Sheet Set... | `sheetLoadSet` | `SHEETS LOAD "path"` | `LOAD_SHEETS` |
| Append Sheets From File... | `sheetAppendSet` | `SHEETS APPEND "path"` | `APPEND_SHEETS` |
| Copy Sheet Set as JSON | `sheetCopySetJson` | `SHEETS JSON`, its reply put on the clipboard | |
| Page Setup... | `sheetPageSetup` | `SHEETS PAGESETUP style= lineweight= dpi= pattern= filepersheet=`, and `frame=` when another frame is chosen | `PAGE_SETUP` |

- **Load asks first** when there are sheets to replace, and says that Undo
  brings them back ("Replace the 3 sheets there are now? Undo brings them
  back.", `sheetLoadSetQuestion`); a set with no sheets is not asked about.
  Stored sheets that cannot be read are named in the question, since
  `SHEETS LOAD` is the one verb that replaces them.
- **Append** puts another set's sheets after these as one step
  (`add_sheets`): renumbered as a generator's output is when it joins a set
  (`prepare_for_append`, which also moves a key plan's references among
  them), so no id is used twice however often the same file is appended.
  The file's title block, revisions and page setup stay behind: they belong
  to its set, and this set keeps its own. An image view's picture is named,
  not carried, so one from another project's assets is missing until it is
  copied there; `SHEETS CHECK` says so. An empty set is refused ("the file
  holds no sheets to append") rather than made a step that changes nothing,
  and stored sheets that cannot be read are refused as every verb but LOAD
  refuses them. The editor shows the first appended sheet.
- **Copy Sheet Set as JSON** is the `SHEETS JSON` reply, the JSON the
  project keeps (`sheet_json.rs`), for another program or a message.
- **A headless session** opens no file dialog and asks nothing: the three
  file items name their verb instead (`A headless session opens no file
  dialog: type SHEETS SAVE "path" instead.`).

**Page Setup** (`pageSetupDialog`) is the Plot dialog in its page-setup
mode (`PlotDialogMode::PageSetup`): the set's title frame (`pageSetupFrame`,
the frames on offer, "A customisation's title frames"), the plot's colours
(`plotColourMode`), line weights (`plotLineWeightScale`), resolution
(`plotDpi`), file-name pattern (`plotPattern`, with the first file's name
under it) and "A PDF per sheet" (`pageSetupFilePerSheet`), starting from
the set's page setup; the sheet choice, the output, the file, the folder,
the printer and Plot are not there. Save (`pageSetupSave`) runs
`PlotDialog::page_setup_line`, for example `SHEETS PAGESETUP style=greyscale
lineweight=0.7 dpi=150 pattern="{n:02} {name}" filepersheet=on`: one step,
and nothing is plotted. A pattern `validate_file_name_pattern` refuses, or one
holding a double quote (the command line has no way to type one), disables
Save and says why; a backslash is written `\\` so the verb reads it back as
itself. Before, the page setup changed only after a plot had run with "Keep
these settings" ticked. `--dialog sheetPageSetup` finds the dialog by the
action's data, so a headless session fills and saves it.

The tests are `crates/katana_cad/tests/road_sheet_verbs/sheets_append.rs` (the verb: one
step, renumbered as `prepare_for_append` renumbers, the set's own title block
kept, every refusal) and `crates/katana_window/tests/sheet_editor/sheet_set_menu.rs`
(each item by its control name: save and load round trip with the question
answered and cancelled, append, the clipboard, the page setup saved with no
plot and refused when it cannot be typed, and the headless session).
`qt_sheet_set_menu_runs_its_lines_headless` drives the menu in the window,
and `cli.sheets_append_puts_another_sets_sheets_after_these` the verb in
`katana_cli`.

## Editing on the canvas

What makes the sheet editor a layout tool: several viewports picked and
moved at once, a clipboard, a paper grid, rulers, the world under the cursor,
and a list of sheets that shows each one. What an edit does is decided in
`crates/katana_cad/src/plotting/viewport_edits.rs`, with no window, so an agent
makes the same edits without the canvas and a test checks each without a
mouse. The editor's pieces are in `crates/katana_window/src/plotting/`: the rulers and
grid (`sheet_rulers.rs`), the cursor readout (`sheet_readout.rs`), the
pictures of the sheets (`sheet_thumbnails.rs`), the list
(`sheet_list_widget.rs`), the clipboard (`viewport_clipboard.rs`), the
Edit and View menus (`sheet_editor_editing.rs`), and the canvas's selection,
view and cursor (`sheet_canvas_editing.rs`).

Nothing new is stored. The selection, the grid and the rulers belong to the
editor; each edit stores the set through `Document::set_sheet_set`, as every
edit in `sheet_commands.rs` does, as ONE undoable step.

### Several viewports at once

- **Picking.** A click selects one viewport. Ctrl-click or Shift-click adds
  one or takes it out. (Shift-drag on a plan still pans its drawing; a
  Shift-click on it without a drag adds it or takes it out.) The last one
  picked is the
  **primary**: it has the handles and the properties. `SheetCanvas::selected`
  returns it, and `SheetCanvas::selected_ids` returns all of them in the
  sheet's order, for anything that acts on several.
- **The rubber band.** A drag on empty paper draws a band. Dragged left to
  right it is a window and takes what it encloses (solid, blue); right to
  left it is a crossing and takes what it touches (dashed, green), as CAD
  programs pick (`viewports_in_band`). With Ctrl or Shift it adds to the
  selection. The paper is panned with the middle button, or with Space held
  and the left.
- **A group drag.** Dragging any selected viewport moves them all. Their
  bounds snap, and each moves by the same distance: ONE step
  (`move_viewports`). A locked viewport stays where it is. A click on one of
  a group without a drag, locked or not, selects it alone, and Escape
  abandons a drag - a rubber band too, the selection left as it was.
- **The keys.** The arrows move every selected viewport by 1 mm (Shift:
  10 mm), one step a press. Delete or Backspace removes them all, locked or
  not, in one step (`remove_viewports`). Tab and Shift+Tab step the selection
  through the placed viewports in the sheet's order and wrap round
  (`cycle_viewport`); on a sheet with none, Tab moves the focus on.

### Copy, paste and duplicate

Ctrl+C puts copies of the selected viewports on the system clipboard as the
sheet set's own JSON, one sheet holding them, under the MIME type
`application/x-katana-viewports`. So they paste onto another sheet, into
another project, or into another Katana running beside this one. A copy
records nothing.

Ctrl+V pastes them onto the current sheet as one step (`paste_viewports`),
with new ids (`new_viewport_ids`) in their order, and selects them. Where they
land is `paste_offset`: the first of 0, 5, 10 ... mm right and down at which
no pasted rectangle lies exactly on a rectangle already on the sheet. So a
paste onto another sheet lands where the copies were, a paste onto their own
sheet lands 5 mm from them, and the next paste 5 mm further. Ctrl+X copies and
removes (one step); after it, a paste lands where the copies were. Ctrl+D
duplicates, copying and pasting on the same sheet as one step, without
touching the clipboard (`duplicate_viewports`).

Example: `vp1` at 100..200 x 100..180 on the first sheet, in a set whose
highest id is `vp4`. Copied and pasted onto the second sheet, it becomes
`vp5` at 100..200 x 100..180. Pasted there again, it is `vp6` at
105..205 x 95..175.

### The paper grid

View > Snap to Grid (F9) turns on a 5 mm grid (`PAPER_GRID_MM`) through the
paper's bottom-left corner, the corner the rulers count from. It is drawn
faintly, every tenth line a little stronger, and zoomed out only every
second, fifth or tenth line is drawn, so the lines are never closer than
4 pixels.

A drag snaps as before first: an edge or centre line of the moving
rectangle to one of the drawing area or another viewport within 8 pixels,
with a guide drawn. Then, on an axis where nothing was in reach, it takes
the smaller move that puts its left or right edge (its bottom or top edge)
on a grid line (`snap_moving_rect`). A panel next to another lines up with it
before it lines up with the grid. A handle's edge snaps the same way
(`snap_edge`). Alt turns all snapping off. Example: a panel 103 mm wide
dragged to 107.3..210.3 lands at 107..210, because its right edge is 0.3 mm
from a line and its left edge 2.3 mm.

### Rulers and the cursor

View > Rulers (Ctrl+R) shows rulers along the canvas's top and left. They
are in paper millimetres from the paper's bottom-left corner, Y up, and
follow the zoom and the pan. The numbers are at the smallest of 1, 2, 5, 10,
20, 50 ... mm that stands 50 pixels apart (`ruler_steps`). At 2 pixels a
millimetre they are every 50 mm, with ticks every 5. On the rulers the
paper's span is white, the selection's is shaded, and the cursor is marked
in red on both.

The right end of the status bar reads the cursor. It gives the paper
position, the viewport under the cursor with its kind and scale, and, over
a plan or key plan, the world point drawn there. That point is the
painter's mapping turned round (`plan_paper_to_world`), at the scale and centre
the plan is drawn at, with "auto" decided and kept until the next change.
Example: a plan at 1:500 in 100..300 x 100..250, centred on (1000, 2000) and
turned 30 degrees, reads
`X 222.3  Y 173.7 mm   vp1 Plan 1:500   E 1010.000  N 2005.000`. An agent asks
`SheetCanvas::readout_at` for the same values.

### What a drag shows

While viewports are dragged, each one's own paint goes with its rectangle,
taken from the last paint of the sheet, and where it was is faded. A
resized viewport keeps what it showed centred. A plate under it gives its
position and size. Nothing is painted afresh, and nothing is recorded, until
the button is let go.

Double-clicking a viewport selects it and fills the window with it. View >
Zoom to Selection (Shift+Home) fills the window with the selection. A
double-click on empty paper or the desk, or Home, fits the page.

### The list of sheets

Each sheet in the list has a picture of itself (`SheetThumbnails`), painted
by `paint_sheet`, the function that plots it, at 112 x 80 pixels. A picture
is kept until something it shows changes: the sheet, its position, the order
of the sheets (its number and the numbers its marks print, and the sheet
numbers the sheets its marks lead to override), the title-block
values the sheets share, the project's field values, and, only for a sheet
that shows the drawing (a plan, section, 3D snapshot, legend or key plan),
the drawing's revision. So an edit to one sheet of a hundred paints one
picture, and a line drawn in the model does not paint a sheet of notes.
Stale pictures are painted one at a time while the editor is idle and shown,
the old picture standing in until then.

A sheet dragged up or down the list is moved with `move_sheet` as one step,
and the list is built again from the document, so it never shows an order
the set does not have (`SheetListWidget::drop_at`); a drop in the spacing
between two rows goes between them. PgUp and PgDn show the previous and the
next sheet while the canvas or the list has the focus, and are left to a
spin box of the properties, which pages with them.

### The actions

Each is an action of the editor window with a control name, and each calls
a public function that an agent calls directly:

| Action | Key | Calls |
|---|---|---|
| `sheetCut` | Ctrl+X | `SheetEditor::cut_selection` |
| `sheetCopy` | Ctrl+C | `SheetEditor::copy_selection` |
| `sheetPaste` | Ctrl+V | `SheetEditor::paste` |
| `sheetDuplicateViews` | Ctrl+D | `SheetEditor::duplicate_selection` |
| `sheetDeleteViews` | Delete | `SheetEditor::remove_selected_viewport` |
| `sheetSelectAll` | Ctrl+A | `SheetCanvas::select_all` |
| `sheetSelectNextView`, `sheetSelectPreviousView` | Tab, Shift+Tab on the canvas | `SheetCanvas::cycle_selection` |
| `sheetZoomSelection` | Shift+Home | `SheetCanvas::zoom_to_selection` |
| `sheetFitPage` | Home | `SheetCanvas::fit_page` |
| `sheetSnapGrid` | F9 | `SheetCanvas::set_snap_to_grid` |
| `sheetShowRulers` | Ctrl+R | `SheetCanvas::set_rulers_shown` |
| `sheetPreviousSheet`, `sheetNextSheet` | PgUp, PgDn on the canvas or the list | `SheetEditor::set_current_sheet` |

The arrows call `SheetEditor::nudge_selection`, and a drop in the list
`SheetEditor::move_sheet_to`. Cut, Copy, Duplicate, Delete and Zoom to
Selection are enabled only while something is selected, and Paste only while
the clipboard holds viewports. A disabled action leaves its key to the text
box that has the focus.

The toolbar's and the context menu's actions have names too: `sheetUndo`,
`sheetRedo`, `sheetGenerate`, `sheetNewSheet`, `sheetTitleBlock`,
`sheetPlotSheet`, `sheetPlotAll`, `sheetAddView_<kind>` and `sheetTile_<n>`
(the menus' `sheetMenuAddView_<kind>` and `sheetMenuTile_<n>`), and
`sheetBringToFront`, `sheetSendToBack` and `sheetFillDrawingArea`.

The mouse, all in one place:

| On the canvas | Does |
|---|---|
| click a viewport | selects it alone (one of a group: that one alone, on release) |
| Ctrl-click or Shift-click a viewport | adds it to the selection or takes it out |
| drag a selected viewport | moves the whole selection, snapped; ONE step on release |
| drag a handle (one viewport selected) | resizes it, snapped; ONE step |
| Shift-drag inside a plan or key plan | pans its drawing (ONE step); without a drag it is the Shift-click above |
| drag on empty paper | a rubber band: left to right a window, right to left a crossing; Ctrl or Shift adds |
| middle drag, or Space held and a left drag | pans the paper |
| Alt while dragging | no snapping, to edges or the grid |
| double-click a viewport / empty paper | zooms to it / fits the page |
| wheel | zooms about the cursor |
| Escape | abandons a drag, else clears the selection |

The edits themselves, in `viewport_edits.rs`, take the sheet by its
position and the viewports by id:

| Function | |
|---|---|
| `move_viewports(document, sheet, ids, delta)` | the unlocked, placed ones moved by `delta` mm |
| `remove_viewports(document, sheet, ids)` | all of them, locked or not |
| `copy_viewports(set, sheet, ids)` | copies in the sheet's order, ids and all: a clipboard |
| `paste_viewports(document, sheet, viewports, offset)` | onto the front of the sheet with new ids, moved by `offset` (`paste_offset` when not given); returns the new ids |
| `duplicate_viewports(document, sheet, ids)` | copies pasted on the same sheet; returns their ids |
| `viewports_in_band`, `viewport_bounds`, `cycle_viewport` | picking, the selection's bounds, Tab's order |
| `snap_to_grid`, `snap_moving_rect`, `snap_edge` | the grid and a drag's snapping |
| `plan_paper_to_world`, `plan_world_to_paper` | a plan's paper and its world |

An id that is not on the sheet is refused with `NotFound`, naming it; an
empty list is refused with `InvalidArgument`; a repeated id counts once. A
refused edit changes nothing, and an edit that would change nothing adds no
step.

The tests are `crates/katana_cad/tests/plotting/viewport_edits.rs` and
`crates/katana_window/tests/sheet_editor/sheet_editor_editing.rs`.

## Not yet

- **Change notifications.** A sheet edit notifies the document's listeners
  like any model change, so it still rebuilds the 3D view's scene.
- **Frames and furniture.** More frames, such as a plan-sheet frame with a
  north-arrow zone. A title block file is read by
  `tools/title_frame_from_tbf.py`, a developer's tool, and its frame
  compiled in; the program itself does not read one, so a user cannot yet
  bring their own frame without a build.
- **The MGA arrow on a turned plan.** The words sit under the arrow's
  circle; on a plan turned so far that north points down the page, the "N"
  at the arrow's tip falls among them. The owner's plans on that style are
  north up, so the column is not moved for it; a turned plan that needs the
  words would need the column placed clear of the "N" (below it, or beside
  the arrow).
- **Grid north only.** Neither style shows true or magnetic north, or the
  grid convergence between them; a plan that must would need the
  convergence at the view's centre (katana_geodesy has the projection) and
  a second arrow.
- **A frame's own cells.** The converter cannot know a title block's cells
  (the scale cell, the sheet number's) from its file; the NSW frame takes
  the default's, the same layout. A frame of another layout needs its cells
  written by hand.
- **Only A3 frames.** `frame_scale_for` and `drawing_area` scale every frame
  from A3; a frame drawn for another paper would need them to use its own
  size.
- **Background plotting.** A large set is plotted on the GUI thread, a
  sheet at a time behind a progress dialog; the painter is reentrant, so
  moving it to a job is the next step.
- **Empty tiles of imagery.** A tile is kept for imagery, a point cloud or a
  mesh by its extent, so a tile over a raster's no-data corner or the gap
  in a sparse cloud is kept. Looking at the pixels and points is the next
  step, if such tiles turn up in practice.
- **Scope and filter for GENERATE.** `GENERATE fit` and `grid` lay out the
  drawing or `area=`, and do not yet take the shared
  `[SELECTION|VIEW|LAYERS ...] [WHERE ...]` grammar (`docs/cad.md`, "Scope and filter"). A tile
  is kept for anything drawn, not only what a filter matches.
- **Series.** A series is a name on each sheet, not an object of its own:
  there is no verb that renames one (each sheet is set), and nothing keeps a
  series' sheets together when one is moved. The overview's notes are laid
  out by an estimate of their words' width (the headless generator has no
  fonts), so a note may be taller than it needs; the painter only shrinks a
  note that does not fit, it does not grow one that has room. Along tiles
  are cut along one alignment; a corridor of several (a main road and its
  side streets, as the reference set's sheets 9 to 11 and 23 to 33 are)
  takes a `GENERATE along` per alignment, and tiles where two meet are not
  merged. The extent of the investigation is the drawing's own outline on its
  layer; an overview draws it because the key plan draws the drawing, not
  because it knows it.
- **The sheet notes' home.** The minimal `CustomisationSheetNote` in
  `crates/katana_cad/src/customisation_state.rs` and
  `Document::set_sheet_notes` are what the sheets read; the customisation
  format's own sheet notes (its JSON, its install, the NSW built-in's
  notes) come with the change that adds them, which takes the minimal one's
  place.
