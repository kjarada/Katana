# Headless runs: katana_cli and the window's driver

Katana runs without a display in two ways: `katana_cli`, the engine with no
GUI at all, and the desktop application `katana` driven by switches, which
builds the real window with no display - the egui window drawn by the
headless runner (`crates/katana_window/src/drive/headless.rs`) on the
CPU, with no GPU and no windowing system - acts on it as a person would and
writes a screenshot or a PDF. The second is how the window, its menus and its dialogs
are tested (`docs/testing.md`) and how a change to the look is reviewed by
someone - or a model - who cannot watch a screen. The window itself is
`docs/desktop.md`.

## katana_cli

`katana_cli` runs the same `CommandInterpreter` as the window
(`docs/cad.md`, "Command interpreter"), plus verbs of its own
(`docs/building.md`, "The command line"):

```
katana_cli                                interactive
katana_cli script.kcs                     run a script, '#' comments
katana --script script.kcs                the same script in the window, headless
katana_cli -c "RECT 0,0 30,20" -c LIST
katana_cli --help                         every verb it knows
```

Scripts and `-c` batches stop at the first failing command and exit 1, so the
tool composes with shell pipelines. A refusal is one line on stderr; a
refusal that carries a report - `UTILITY CHECK` of a schedule with errors -
prints the report after it on stdout, where a reply goes, so output kept from
stdout has it (`crates/katana_app/tests/session/session.rs`). The `cli.*` tests
(`tests/cli/CMakeLists.txt`) use it to draw, save, reopen in a SEPARATE
process and check the geometry, to confirm that invalid input fails the
process (`cli.rejects_bad_input`), and to exercise the survey-code verbs on a
code file the tests write themselves. The sheet verbs (`docs/plotting.md`,
"Sheets on the command line") are the interpreter's, so they run here too
(`cli.sheet_verbs_lay_out_edit_and_list_the_sheets`); only `PLOTSHEETS`,
which paints, needs the window. `UTILITY REPORT | VERIFY | CLEARANCE |
CHECK | DRAW | REGRADE | SCHEDULE` grades subsurface utility schedules by
AS 5488 quality level, checks them against a delivery schema, draws them into
the drawing, and does the same to what is drawn
(`docs/subsurface_utilities.md`); it is the interpreter's too, and the
`cli.utility_*` tests run it on `samples/utilities/`. `MODIFY` and the
`UTILITY` verbs take the shared scope words (`docs/cad.md`, "Scope and
filter"; every new verb on drawing data is to take them too), except that
`VIEW` is the window's plan view: headless it is refused, and `AREA
x0,y0,x1,y1` names the window instead
(`cli.utility_view_is_refused_headless_naming_area`). The window itself, run
headless with `--command`, does answer `VIEW` - it has plan views even
offscreen (`qt_modify_view_takes_what_the_plan_view_shows_headless`).

The same session is served to Claude over the Model Context Protocol by
`katana_mcp` (`docs/mcp.md`).

### Text and names

Text in the model is UTF-8 (`crates/katana_core/src/text_encoding.rs`), and two things follow
from that for `katana_cli` and `katana_mcp`, which on Windows are handed a
command line, a script and a pipe in the ANSI code page unless they ask for
more. Until this change they did not: an accented letter in a path ended the
program in a `filesystem_error` with the unsaved drawing, a letter outside the
code page was a `?` that "was not found", and a name typed with an accent
(`SURFACESTYLE NEW Pente°`, a surface renamed `terrainé`) was stored as the
one byte the code page gave it, and was an exception the first time a JSON
writer met it (`SAVE`, `SURFACE LIST JSON`, `LEADER LIST JSON`, `SURFACE
LEGEND JSON`). One rule now, applied where text arrives:

- **Arguments are read wide.** `katana_cli` and `katana_mcp` take their
  command line from `GetCommandLineW` and convert it to UTF-8
  (`katana_update::utf8_arguments`, the one reader the update helper uses too), so
  `katana_cli -c "OPEN C:/Users/Łukasz/site"` and `katana_mcp --project
  C:/Users/José/site` name the folder that was typed. Elsewhere `argv` is
  taken as given.
- **A script is a text file** (`Session::read_script`): it is decoded as every
  other text format is (`katana_core::text_encoding::decode_text`), so a byte order mark, UTF-16 and
  the Windows-1252 an ANSI editor writes read as the text they are, and a
  guess is said on stderr (`note: the script ... read as Windows-1252`). Its
  path is made with `katana_core::path_text::path_from_utf8`. `katana_run_script` reads the same
  way.
- **A path is made from text through `katana_core::path_text::path_from_utf8`**.
  In the C++ build a `std::string` handed to a function that took a
  `std::filesystem::path` was converted implicitly, as UTF-8 in libstdc++ and
  in the ANSI code page in libc++ on Windows: `OPEN` and `SAVE` did it until
  2026-11-04, and the clang check saved `SAVE "…/José-Łukasz-测/site"` into a
  folder named `JosÃ©-Åukasz-æµ‹`. Rust has no such implicit conversion: a
  path is made from text in one place, by that function.
- **A console is read wide.** Standard input that is a console is read with
  `ReadConsoleW` (the "é" typed at an OEM-850 prompt was the byte 0x82, which
  is no text in either code page), and the console's output code page is set
  to UTF-8 for the run and put back after, so a reply that names `Grüße`
  shows it. A pipe or a file is bytes and is left alone.
- **On Windows a line that is still not UTF-8 is read as Windows-1252** by
  `Session::run` - the one door for a line in the programs with no window -
  which says so on stderr once per session. The alternative was to refuse it,
  as a layer's name with a stray byte used to be; that turns away a person
  whose pipe comes from a tool that writes the ANSI page. Windows-1252 is the
  page `decode_text` falls back on. Only on Windows: elsewhere a line's bytes
  are the terminal's and the file system's, `katana_core::path_text::path_from_utf8` takes a path
  that is not UTF-8 as the narrow name it is (a file named in Latin-1 stays
  reachable), and a name that is not UTF-8 is refused by its table's door.
  An exception that still escapes a verb is reported as `error: Internal:
  ...` and fails the line; it no longer ends the process.
- **Whatever reaches the model is UTF-8, and each kind of text is checked at
  one door** with `katana_core::text_encoding::is_valid_utf8`: a surface's name, source and style at
  `SurfaceStore::add`, `rename` and `set_style`; a surface style's name and
  description at `check_surface_style` (every route to a style ends there); a
  layer's and an alignment's in their own tables. The refusal is
  `InvalidArgument` and does not echo the bytes. The window's strings are
  UTF-8 from egui and MCP's are UTF-8 from JSON, so for them the door is a
  backstop.
- **A JSON reply never throws.** The replies that write names (`SURFACE LIST
  JSON`, `SURFACE LEGEND ... JSON`, `LEADER LIST JSON`, `SURFACESTYLE LIST
  JSON`, the `katana://surface-styles` resource) are written with a byte that is
  not UTF-8 replaced, so a byte that got past the doors is U+FFFD in the
  reply and not a failure that ends the process. The style set that a SAVE
  writes is the other case: a stored value is not to be rewritten silently, so
  `Document::write_surface_state` refuses the save with the style named
  (`check_surface_style_set`) rather than write a U+FFFD into the user's project.
  A project written by an earlier build that holds a surface name the door
  now refuses (ANSI bytes, a double quote an importer let through) opens, with
  the name repaired (`SurfaceStore::nameable`) and a warning in the log.

What is tested without a console: `crates/katana_core/tests/text_encoding.rs` (the
Windows-1252 reading), `crates/katana_update/tests/contract.rs` (UTF-16 to UTF-8, the
conversion every wide argument goes through), the door tests in
`crates/katana_terrain/tests/geo_terrain/surface_store.rs`, `crates/katana_cad/tests/document/surface_style.rs`
and `crates/katana_cad/tests/terrain_utility_verbs/surface_verbs.rs`, and the `cli.non_ascii_*` /
`cli.ansi_lines_*` / `cli.mcp_opens_a_non_ascii_*` tests
(`tests/cli/text_cli.cmake`), which start the real programs from a
folder named with an accented letter, a letter in no Western code page and a
Han character. The one part not driven is the console's own line read
(`ReadConsoleW` in `main.rs`): ctest has no console.

## katana with --screenshot and --plot

```sh
timeout 120 <programs>/katana \
    <copy-of-project> [files to import] --screenshot out.png [steps...]
timeout 120 <programs>/katana \
    <copy-of-project> --plot out.pdf [--fit | --scale N] [--paper A3] [--landscape | --portrait] [--dpi N]
timeout 120 <programs>/katana \
    <copy-of-project> --plot-sheets out.pdf|folder [--sheets 1,3-5] [--format pdf|pdfs|png|tiff] \
    [--plot-style colour|grey|mono] [--dpi N] [--line-weight-scale F]
```

`<programs>` is cargo's release folder - in WSL
`~/katana-build/<checkout>/cargo/release`, the folder the CMake test runner's
`KATANA_PROGRAMS` names (`docs/building.md`). No display is needed: a
headless run opens no window and asks for no GPU.

Either switch makes the run HEADLESS (`MainWindow::set_headless`): the window
is not shown to anyone, and it never opens a modal box ("A headless session
never opens a modal box", below). Always open a COPY of a project: opening
can back up or migrate the project directory in place.

**`--screenshot out.png`** lays the real main window out and grabs it to a
PNG, headlessly. It exists so that the LOOK can be reviewed - in a pull
request, or by a model that cannot watch a screen - the way `--plot` lets its
output be reviewed. The first screenshot found three things no test would
have: alignment station labels printing over one another where key stations
bunch up (a label is now skipped when it would land within 70 px of the last,
while the tick is always drawn - the tick is the information, the label only
names it); Zoom Extents ignoring alignments, which are drawn but are not
entities; and the command log opening at a third of the window's height. The
`qt_screenshot_headless` test builds the whole window - theme, toolbars, every
icon, the sample with its hatch and alignment - and checks a PNG of plausible
size comes out. It protects construction, not appearance: LOOK at the PNG.
A headless window is always the window as built, 1360 x 860 at the
platform's text size: it neither reads nor writes the place, layout, text
size and toolbar choices an interactive session keeps
(`MainWindow::restore_session`, `docs/desktop.md`, "How the window starts"),
so a screenshot is the same on every machine and a test leaves no settings
behind. The same goes for the customisation: a headless run reads no
per-user place for one ("The customisation a run starts with", below).

**`--plot out.pdf`** plots the drawing and exits (`docs/cad.md`, "Plotting to
PDF"). `--fit` (the default) picks the first standard scale at which the
drawing fits; `--scale N` plots at 1:N; `--paper` is A0 to A4; `--dpi` sets
the resolution. The dialog, the window's `PLOT` verb and the switch share
`plot_drawing_to_pdf`, so the `qt_plot_headless` test exercises the code the menu
does; it also runs a `PLOT` script in each plot style and weight and checks
the inks each prints (`docs/desktop.md`, "Plot to PDF and view images").

**`--plot-sheets out.pdf`** plots the project's sheets and exits
(`docs/plotting.md`, "Plot styles and output"); a project with no sheets
plots one fitted to the drawing, and what the sheet checks find on the
sheets plotted is logged to stderr first. Each switch not given comes from
the sheet set's page setup, except the format, which is one PDF unless
`--format` says otherwise. `--sheets` chooses the sheets (`1,3-5`, sheet
ids; all by default); `--format pdfs`, `png` or `tiff` writes a file a sheet
into the FOLDER given to `--plot-sheets`, named by the page setup's
file-name pattern; `--plot-style` prints in `colour`, `grey` or `mono`;
`--dpi` is the resolution of a raster and of a PDF's 3D snapshot (300 by
default); `--line-weight-scale` multiplies every line weight (0.1 to 5).
Every file written is printed on stdout, a path a line. The File menu's Plot
dialog and the switch share `plot_sheets` in
`crates/katana_window/src/plotting/plot_output.rs`. `--plot` takes `--plot-style` and
`--line-weight-scale` too.

**`--sheets-json out.json`** writes the
project's sheets as the JSON the project stores them in, and exits; `-`
writes it to stdout. Given together, the JSON is written first. Without
`--screenshot`, the `--command` lines run BEFORE either is written, and when
one of those two is asked for, a line that is refused fails the run (exit 1,
naming it) and nothing is written. A line that plots with problems (an image
missing, a section with nothing to cut) still counts as carried out.
`--sheets-json` is not written by a `--screenshot` run. So one run can lay the
sheets out with the sheet verbs, keep them, report them and plot them - the
way an agent drives the sheets (`docs/plotting.md`, "Sheets on the command
line"):

```sh
<programs>/katana <copy-of-project> \
    --command "GENERATE grid scale=500 keyplan=on" --command SAVE \
    --sheets-json sheets.json --plot-sheets sheets.pdf
```

The `qt_sheets_headless` test runs that (`tools/check_sheets_headless.cmake`),
plots one sheet with the window's `PLOTSHEETS` verb, reads the saved copy back
with `--sheets-json -`, and checks that a refused line fails the run.

The headless window draws with egui's own fonts and reads no system font,
so a screenshot's text may differ from a real display's; judge fonts on a
real screen.

## The switches

The program driver parses them (`katana_window::drive::run::read_switches`,
`crates/katana_window/src/drive/run.rs`; the steps' switches are
`StepKind::from_switch` in `crates/katana_window/src/drive/steps.rs`), and
its module comment is the reference; `crates/katana_window/src/bin/katana/main.rs`
is the program around it. Arguments that are not switches are opened (a directory) or
imported (anything else), in order, before any step runs.

| Switch | What it does |
|---|---|
| `--screenshot PNG` | grab the target at the end - the window, or the dialog, dock or panel the steps made the target |
| `--plot PDF` with `--fit`, `--scale N`, `--paper A0..A4`, `--landscape`, `--portrait`, `--dpi N` | plot the drawing to a PDF and exit |
| `--plot-sheets PDF` | plot every sheet of the project to one PDF, a page a sheet, and exit; a project with no sheets plots one fitted to the drawing (`sheet_painter::plot_sheets_to_pdf`). What the sheet checks find is logged to stderr first (`docs/plotting.md`, "The sheet painter", "Preflight checks") |
| `--plot-sheets` with `--sheets 1,3-5` | plot only those sheets (positions from 1, ranges, sheet ids), in that order |
| `--plot-sheets` with `--format pdf\|pdfs\|png\|tiff` | one PDF (the default), or a PDF, PNG or TIFF a sheet in the FOLDER given to `--plot-sheets`, named by the page setup's pattern; each file written is printed on stdout |
| `--plot-style colour\|grey\|mono`, `--line-weight-scale F` | with `--plot-sheets` or `--plot`: print in colour, greyscale or monochrome, every line weight times F (0.1 to 5) |
| `--dpi N` with `--plot-sheets` | the resolution of a PNG or TIFF and of a PDF's 3D snapshot (the page setup's, 300 by default) |
| `--sheets-json FILE` | write the project's sheets as JSON (`-`: to stdout) and exit; before `--plot-sheets` when both are given |
| `--customise FILE...` | load Katana customisation files (`docs/customisation.md`) - every path until the next switch - before anything is opened: ONE line, `CUSTOMISE "<file>" ...`, through the window's one executor, merged into what the session started with, all or nothing, and answered with the verb's records (`loaded file= ...`). Each path is made absolute first, so a file called as one of the verb's keywords (`reset`, `json`) is still a file. A refused line fails a run that only writes or runs a script batch, as a refused `--command` does, before any step runs (`qt_a_refused_customise_switch_stops_a_batch_run_before_its_script_headless`, `qt_a_refused_customise_switch_fails_a_batch_run_headless`); a screenshot run goes on (`qt_a_refused_customise_switch_leaves_a_screenshot_run_going_headless`). The style libraries and survey code files of another program, which the switch once took, are refused as not a Katana customisation file |
| `--action NAME` | trigger the menu item with that control name after the imports, as a click does; repeatable, in order, before the steps |
| `--select-all` | select every entity on an unlocked layer before the actions run |
| `--toggle-layer NAME` | flip the layer's visibility box through the layer panel and refuse to go on if the document and the panel disagree afterwards (`desktop.md`, "Panels refresh on the event loop") |
| `--style-manager` | open the styles and linetypes manager and grab it |
| `--layer-manager` | open the Layers dialog and grab it; Format > Layers is non-modal, so `--dialog formatLayers` reaches the same dialog as a step |
| `--attributes [ID]` | open the attribute manager (Edit > Attributes, still modal in a person's session) on entity ID and grab it |
| `--dataset-info FILE`, `--import-options FILE` | build GIS > Dataset Information or the GIS import dialog for FILE and grab it; for a DXF, a DWG or a .12da the import dialog is File > Import's placement step (`docs/interop.md`, "Placing an import"). With steps, it is the target they start on, so `--fill vectorImportWhere=...`, `--press vectorImportPreview` and `--report vectorImportMatchCount` drive it (`qt_vector_import_dialog_previews_its_line_headless`). Its Import and Close (which read Cancel until 2026-11-16) are `<dialog>Run` and `<dialog>Cancel` (`vectorImportRun`, `rasterImportRun`, `pointCloudImportRun`); a pressed Run imports as the menu's accepted dialog does, through `MainWindow::finish_import` (`qt_vector_import_dialog_imports_what_its_filter_takes_headless`) |
| `--check-shortcuts` | fail the run when a key reaches more than one thing (`desktop.md`, "Every key reaches one thing") |
| `--check-menus` | fail the run when a menu item, in any submenu, has no icon or no status tip, or when two different items show one icon - two commands, or a submenu and one of its items - listing each (`menu gap: the icon Section is shown by 2 items: ...`). Not counted as different: the same words for another object (Dock Left of each toolbar), a numbered list's entries, a disabled placeholder, the View > Toolbars items (each its bar's first button) and the Window menu's open views (each its kind's icon) (`desktop.md`, "Every menu item has an icon and says what it does") |
| `--check-toolbars` | measure every icon-only button with a menu on a toolbar or in a dock's title bar (the tool families, Undo, Redo, each view's kind switcher) from its own rendering - where it draws its icon, and what its menu adds - print a `toolbar button` or `title bar button` line for each, and fail the run, with a `menu sign clash:` line, when a menu's sign is drawn over the icon or not at all (`tools::menu_sign_clashes`; `desktop.md`, "Tool families on the toolbars"). It measures once the `--action` switches and the steps have run, so a `--trigger viewToolBarIconsLarge` or a `--command` starting a tool is measured; on a scaled screen it judges in device pixels, and each line says so |
| `--check-toolbar-fit WxH[,WxH...]` | resize the window to each size and fail the run, with a `toolbar fit clash:` line, when a toolbar along the top has an action behind its extension arrow (`MainWindow::tool_bar_fit`); print a `toolbar fit` line for each size, with the width each row of toolbars needs beside the width it has. Then, at the narrowest size, restore the layouts an older build saved - Surface Edit and BIM on the second row, neither of them, a toolbar the person hid - and hold the window to the same (`MainWindow::restore_layout`; `desktop.md`, "Fitting the screen"). With no sizes after it - none, or another switch - it fails at once (exit 2, "--check-toolbar-fit needs sizes like 1366x768, a comma between"): it once took the next switch for its sizes and, with no `--screenshot` left, opened the window and waited |
| `--check-session-restore` | before the window is first shown, restore into it what an older build saved - a layout of version 1 with Surface Edit and BIM beside GIS, in a window left maximised - as a session starts (`layout::restore_session`), then show it; fail the run when a toolbar is in no area or Surface Edit and BIM are not on a row of their own, and print a `session restore:` line. A start from such a session crashed until 2026-10-21 (`desktop.md`, "Fitting the screen") |
| `--script FILE` | run a `katana_cli` script (`.kcs`) in the window, a step among the others: the window's `SCRIPT` verb through its one executor, each line its own undo step, stopping at the first refused (`desktop.md`, "Run Script"). A script that stops fails the run, exit 1. Without `--screenshot`, `--plot` or `--plot-sheets` the run is a batch, as `katana_cli`'s is: never shown, over when its steps are, and failed by the first step refused |
| `--update-health TX` | not for a person: the update helper starts the version it has just put in place with it, to learn whether that version starts. The window is built - headless, never shown - the marker `healthy-<TX>` is written in the update state folder on the event loop's first idle turn, and the run exits 0 (1 when the marker could not be written). TX is taken only when it is a transaction id as the helper makes them; anything else ends the run with exit 2 and writes nothing. Every other switch beside it is ignored ("Updates in a headless run", below) |
| the steps | below |

## The customisation a run starts with

The window starts with a customisation - linestyles, symbols and survey codes
- before it opens anything (`MainWindow::load_default_customisation`,
`katana_cad::customisation_host::start_customisation`; `docs/desktop.md`, "How the window starts"), and
two environment variables say which. The window reads them once, at start-up.
(The seam is cad's own, `katana_cad::customisation_host::built_in_customisation`, so every front end that
hands a host over reads it the same way: `katana_cli` and `katana_mcp` do,
through their session (`crates/katana_app/src/session.rs`).)

| Variable | What it says |
|---|---|
| `KATANA_BUILTIN_CUSTOMISATION` | the seam (`crates/katana_cad/src/customisation_host.rs`), tried in this order: unset, the built-in is the DEFAULT customisation compiled into the program (Katana Standard), when the build has one; `none`, there is no built-in for this run; a built-in's NAME (`NSW`, `Katana Standard`; any letter case), that compiled-in built-in is the built-in of this run; otherwise a path, THAT Katana customisation file is the built-in (a file in the working folder called like a built-in is given as `./name`). One that does not read is said - a word that is no built-in's name also lists the names there are - and the run has no built-in, never the compiled-in one in its place |
| `KATANA_CUSTOMISATION` | the kept customisation file: what `CUSTOMISE KEEP` writes and the next start reads in the place of the built-in. Unset, a headless run has none, and `KEEP` and `REVERT` are refused naming the variable. It is the ONLY way a headless run reads or writes one: it looks in no per-user place, so that it is the same run on every machine. (An interactive window with the variable unset keeps its own in the per-user place: `docs/desktop.md`, "How the window starts") |

The start-up line says what was installed, on stderr with the rest of the
log: `Customisation: <name>, N definitions (M symbols) and K survey code
rules, built in.` or `..., kept.` The name is the customisation's own - Katana
Standard by default, NSW when the seam names it or a kept copy of it starts. A
run with nothing to install says nothing. `CUSTOMISE BUILTIN` lists the
built-ins the program has and chooses among them (`docs/customisation.md`, "The
verbs").

**File > Settings in a headless run.** The dialog is opened by its action and
driven by its fields, as any dialog is: `@fileSettings` (it opens non-modal,
so the run goes on), then
`settingsImportPath=<file>|!settingsImport|?settingsStatus` to load a file -
Browse opens no file dialog and says to fill the field -
`settingsExportPath=<file>|!settingsExport` to write the session,
`settingsAutoCodes=off` to untick a box, which runs its `CUSTOMISE SET` line
as a click does, and `!settingsReset`, `!settingsKeep`, `!settingsRevert`. A built-in is
chosen by its name as the combo `settingsBuiltIn` lists it - the default
carries ` (default)` - and `!settingsBuiltInUse` runs `CUSTOMISE BUILTIN`;
`?settingsActiveBuiltIn` says which the session is. The row is hidden, and
the fill refused, in a build that compiled in only one.
Each press echoes nothing on stderr but what its line answers; the status box
(`?settingsStatus`) holds the line and the answer together
(`qt_settings_imports_sets_and_exports_by_the_customise_lines_headless`).
What Settings changes is KEPT only where `KATANA_CUSTOMISATION` names a file:
`qt_an_import_made_in_settings_is_kept_headless` and the three tests after
it run four windows, one after another, on one such file in the test's own
folder (`docs/desktop.md`, "Settings"). The built-ins are held the same way,
on a fresh kept file and with the seam naming `Katana Standard`: a built-in
chosen in Settings is kept (`qt_an_alternate_built_in_chosen_in_settings_is_kept_headless`),
the next window comes up as it and says nothing of another built-in
(`qt_the_window_after_a_kept_alternate_starts_with_it_headless`), and choosing
the default again sets the file aside
(`qt_choosing_the_default_in_settings_sets_the_kept_alternate_aside_headless`) so that the
window after that starts with the default
(`qt_after_the_default_is_chosen_in_settings_the_next_window_starts_with_it_headless`).
They are registered where the build compiled in both Katana Standard and NSW, as
are the two windows that save a project under NSW and open it under the default, where
the log's warning names the built-in and the verb that makes it the session
(`qt_a_project_saved_with_an_alternate_built_in_records_its_name_headless`,
`qt_opening_it_under_the_default_names_the_built_in_and_the_verb_headless`) and the
three `katana_cli` runs that do the same
(`cli.a_project_saved_with_an_alternate_built_in_records_its_name`,
`cli.opening_it_under_the_default_names_the_built_in_and_the_verb_that_loads_it`,
`cli.the_verb_the_warning_names_loads_the_built_in_the_project_was_drawn_with`).

**Every program test says what it starts with.** A default build has the
tracked customisation compiled in and a build whose
`KATANA_BUILTIN_CUSTOMISATION` names no file has none, and a test that did not
say would be two tests. Two parts, which share nothing:

- **The scan**, at configure time (`tests/CMakeLists.txt`,
  `katana_say_what_every_program_test_starts_with`), gives every
  `qt_..._headless` and `cli.` test, in whichever directory it is
  registered, `KATANA_BUILTIN_CUSTOMISATION=none` and unsets
  `KATANA_CUSTOMISATION` - unless the test sets that variable itself, as the
  tests of the built-in and of the kept customisation do, naming a small
  committed fixture in `tests/data/customisation`
  (`qt_the_window_starts_with_its_built_in_customisation_and_reset_returns_to_it_headless`,
  `qt_a_kept_customisation_is_what_the_next_window_starts_with_headless`).
  It is deferred to the end of the TOP directory, so a directory added after
  `tests/` is reached too. The `cli.` tests carry their
  environment on a `cmake -E env` command line, which the scan cannot read
  and need not: the test property is set on the process that line starts
  from, so a variable named there still wins.
- **The check**, at test time
  (`every_program_test_says_which_built_in_customisation_it_starts_with`,
  `tools/check_program_tests.cmake`), reads what ctest itself will run -
  `ctest --show-only=json-v1`, every directory's tests with the properties
  they really have - and names every test whose COMMAND names `katana`,
  `katana_cli` or `katana_mcp` and which does not give the variable a value:
  in `ENVIRONMENT`, as `set:` in `ENVIRONMENT_MODIFICATION`, or on its own
  `cmake -E env` line. An empty value, `unset:`, `reset:` and that line's own
  `--unset=` do not say. It goes by the command, not the name, so a program
  test registered under another name is named and fails the suite until it
  says.
  `the_program_test_check_names_a_test_left_to_the_machines_customisation`
  runs the check on a hand-written listing (`tests/program_test_fixtures`)
  with five tests in it that it must name.
- **The same check for the kept file**
  (`every_program_test_says_which_kept_customisation_it_starts_with`, since
  2026-10-07). Until then only the built-in's variable was asked about: the
  scan's unsetting of `KATANA_CUSTOMISATION` could be dropped with nothing
  failing, and every program test would have started with whatever file the
  person running the suite keeps. What "says" is differs, which is why it is
  a test of its own (`-DUNSET_SAYS=ON`): no kept file is a state a program is
  the same in on every machine, so `unset:`, an empty value and `--unset=` on
  a `cmake -E env` line say as much as a file does. `reset:`, which gives the
  caller's value back, does not, and nor does a test that never names the
  variable.
  `the_program_test_check_names_a_test_left_to_the_callers_kept_customisation`
  runs it on a listing of its own (`listing_kept.json`) with four tests it
  must name. *Rejected: one run of the script over both variables* - the
  listing would be read once, but one test would then fail for two reasons
  and its name could say neither; a run is under five seconds.

The two were one function, which set the variable on its own list of tests
and then named those of that list without it - so nothing the scan missed
could be named, and the test could not fail. A test of another directory is
reached with `set_property(TEST ... DIRECTORY ...)`, which needs CMake 3.28.
With an older one `tests/CMakeLists.txt` does what it can and says so (it
refused to configure at all until 2026-10-07): the scan is deferred to the
end of `tests/` and reaches that directory's own program tests, the `cli.`
tests and the window checks of other directories are left to the caller's
environment, and neither check is registered - each would name them at every
run, for a reason nobody running the suite can mend. One
`message(STATUS ...)` says all of that as the tree is configured. (The top
`CMakeLists.txt` declares 3.24.) There is
no older CMake on the machines this was written on: the degraded path was
run with the scan's own text in a throwaway project that sets
`CMAKE_VERSION` to 3.27 first. Rejected: one line in each test's own
properties - nearly four hundred tests, and the next one added would forget
it. What the check cannot see is a program started from inside a script or a
test executable without being named on the command line; there is none.

The `cli.` tests are held by the same variable: `katana_cli` starts its
session through `katana_cad::customisation_host::start_customisation` and reads the seam
(`crates/katana_app/src/session.rs`).

## The steps: driving dialogs, docks and the command line

The steps run in the order given, with frames drawn between them until the
window is idle (the headless runner's idle rule), as between two things a
person does, so what one step sets going has happened before the next.
Everything is found by its NAME - the control name each action, field,
button and tab records as it is drawn (`crates/katana_window/src/drive/registry.rs`;
the names are the C++ window's object names, kept, so every script and test
written against it still finds its controls) - which is why every control
gets one. In a test they are one
`-DDRIVE=` list of `tools/check_screenshot.cmake`, a step per sigil:

| Switch | `-DDRIVE` step | What it does |
|---|---|---|
| `--dialog NAME` (first called `--survey-dialog`, still accepted) | `@NAME` | triggers action NAME as a click does and makes the dialog it opened the target: the dialog named by the action's data (the Format managers carry `styleManagerDialog`, `symbolLibraryDialog`, `surveyCodeManagerDialog`, `textStyleManagerDialog`, `labelStyleManagerDialog`, `dimensionStyleManagerDialog`; Annotate > Edit Text carries `textEditDialog`; File > Project Coordinate System carries `projectCrsDialog`; the Annotate menu's `annotateLeaders` carries `leaderManagerDialog`; the seven Subsurface Utilities items all carry `utilityDialog`; File > Settings carries `settingsDialog`; Help > Check for Updates carries `updateDialog`), else NAME + `Dialog` (the Survey dialogs, `formatLayersDialog`); says on stderr what opened, and whether it is modal. NAME may also be the DIALOG's own name when no action is called that - `@updateDialog` - and the first action whose data names that dialog is then the one triggered (`qt_the_update_dialog_opens_by_its_name_and_says_a_build_tree_cannot_update_headless`) |
| `--survey-dock ACTION` | `#ACTION` | shows the dock that action shows and makes it the target; at the end its status line is printed |
| `--panel NAME` | `%NAME` | makes the window's own dock, toolbar or menu NAME the target; a menu is opened under its title, so a grab shows what it offers. A popup a step opened - a window of its own, shown - is a panel too: a view bar's Layers popup, whose box is the view's ghost switch (`%View2\|!ViewLayersButton\|%ViewLayersPopup\|!ViewLayersShowSelection`, `qt_the_layers_popups_box_turns_a_views_ghosts_off_headless`); it could not be reached before |
| `--fill FIELD=TEXT` | `FIELD=TEXT` | a line or text box (`\n` a line break), a choice by its text (an editable one takes a name it does not list, as typing does), a spin or check box, a tab brought to the front by its text (`managerTabs=Linetypes`), or a list, grid or tree row selected by its text - the whole row where the view selects rows, as a click does. A disabled field is refused, as `--press` refuses a disabled button: a person cannot type into it and the line does not read it (`qt_fill_of_a_disabled_field_is_refused_headless`) |
| `--press BUTTON` | `!BUTTON` | clicks it - a radio button too, which is how one is chosen (`!utilitySourceDrawing`); a disabled button fails the run, and so does one its owner has hidden - a view bar's tool it had no room for, or a Link its kind has none of - which a press once clicked though nobody could see it (`qt_a_press_of_a_hidden_bar_tool_is_refused_headless`) |
| `--command TEXT` | `>TEXT` | runs TEXT as if typed on the command line - make styles and a selection, or start a tool by its alias and answer its prompts; without `--screenshot` the commands run before `--sheets-json` and the plots, and a refused one fails a run that writes one of them |
| `--enter` | `>` alone | Enter on an empty command line (an empty argument does not survive a CMake list) |
| `--run-line TEXT` | `<TEXT` | runs TEXT through the window's one executor, as a dialog runs the line it built (`MainWindow::run_verb_line`, `desktop.md`, "One executor: the command runner"): never a running tool's answer; prints `--run-line TEXT: ok=yes` or `ok=no`, then a `  reply: ` or `  error: ` line for each line it logged - what the dialog gets back. Without `--screenshot` it runs with the `--command` lines, and a refused one fails a run that writes |
| `--report NAME` | `?NAME` | prints on stderr what the target's widget NAME shows - a label's text (without its markup; as written when the label's text is plain, so a word in angle brackets that it shows is reported: every label was read as markup until 2026-10-07, and `CUSTOMISE <file>` lost its `<file>` in the report while the screen had it, `qt_the_import_wizards_options_note_names_the_customise_line_headless`), a field's, a list's rows, a button's accessible name and, when it can be checked, whether it is (`%View2\|?ViewLinkButton` prints `ViewLinkButton: Linked, checked`, `qt_linked_plan_views_zoom_together_headless`) - or, for one of the window's actions, its text and whether it is checked (which tool the menus show running); for one of the window's menus (`formatMenu`), its title and every item with the status tip it shows, without opening it - its OWN items: a submenu is one item, by its title, and is asked by its own object name (`?fileImportMenu`, `?fileExportMenu`, the two of File; `qt_file_keeps_every_import_and_export_in_two_submenus_and_settings_above_quit_headless`), and the section titles between items are not listed; failing all of those, any of the window's own widgets, so what a dialog did to the window is read with the dialog still the target (`?FrameStatsLabel` after the utilities dialog framed the views, `qt_utility_dialog_headless`). A plan view is `PlanView<id>`, as its dock is `View<id>`: painted afresh, it prints what it drew - `PlanView2: drawn=1 ghosts=1 grips=0`, the entities, the selection's ghosts on layers it hides, and the grips it offers - which a screenshot shows only to a person (`qt_a_selection_shows_as_a_ghost_where_the_view_hides_its_layer_headless`); when it drew meshes as their faces it goes on with `meshes=N mesh_triangles=N mesh_covered=N`, the meshes with a face in view, their faces in view and the pixels the faces lit (`docs/plan_view.md`, "Meshes in plan"); when it drew one of the drawing's surfaces it goes on with what of them - `surfaces=N triangles=N edges=N tinted=N contours=N labels=N covered=N legends=N`, the surfaces drawn, their triangles in view, edges stroked and triangles tinted, contour runs, labels, the pixels their faces cover and the legends (`docs/surface_display.md`, `qt_a_surface_is_drawn_in_plan_in_its_style_headless`) and, for each part of a style it could not draw, a trailing ` problem="ground (style Fine): contours: an interval of 0.000500 crosses this surface's triangles more than 4000000 times; not drawn - set a larger interval"` (`PlanPaintStats::surface_problems`; the window's log says the same once, and a plot or a sheet reports it too: `docs/surface_display.md`, "In plan") A 3D or elevation view is `RenderView<id>`, as its dock is `View<id>`: painted afresh, it prints how many of its pixels are not its background and where its camera is, by the keys a view's record uses - `RenderView2: painted=27324 target=85.375,68.69...,31.85... distance=483.19... azimuth=-135 elevation=35.26... projection=perspective` - which a screenshot shows only to a person; when it stacked legends for the surfaces drawn in a style (`docs/surface_display.md`, "In 3D"), it goes on with `legends=N` and a `legend="surface - style"` for each, in the order drawn (`qt_the_3d_view_stacks_a_legend_for_each_styled_surface_headless`) |
| `--trigger NAME` | `*NAME` | triggers menu item NAME in its turn among the steps (`--action` runs before them all) |
| `--export-options FILE` | `^FILE` | opens the dialog of File > Export > Export Drawing for FILE, in its turn, and makes it the target - what the menu opens once its file dialog has answered, which a headless run never opens. A step rather than a switch, so the `--command` lines before it have made the drawing whose layers and scope it offers (`qt_vector_export_dialog_writes_what_its_filter_takes_headless`) |
| `--wheel "NAME X,Y N"` | `~NAME X,Y N` | turns the mouse wheel N notches - positive away from the person, which zooms in; negative, out - over widget NAME at X,Y in its logical pixels, NAME found as `--report` finds one. Each notch is a wheel event of its own, sent to the widget under that point (a 3D view's GPU child, where it has one) with the event loop run after it, as a person's wheel reaches the view; so a 3D view's zoom is driven in the real window, `~RenderView2 160,330 10|?RenderView2` (`qt_the_3d_views_wheel_keeps_zooming_into_the_ground_under_the_cursor_headless`). A step that is not three words, no such widget, a point outside it or no notches ends the run |
| `--hover X,Y` | `~X,Y` (a `~` then a widget name is the wheel's) | moves the pointer to model point X,Y in the plan view Enter goes to (the one running a tool, else the active one), as a real mouse move: a tool's preview follows it. Prints the pointer record (below) |
| `--click X,Y[,shift\|,ctrl]` | `+X,Y[,shift\|,ctrl]` | the same, then a left press and release there with the key held: a tool's pick or point, or with no tool a grip picked up (plain) or made hot (`,shift`) as a person's click does. Prints the record as the view shows it after the click |

What the target is at the end is what `--screenshot` grabs; steps that were
all commands leave the window. A dialog that deletes itself when a step
closes it (Generate Sheets and Page Setup in the Sheets editor, whose frames
are dropped on close, `DialogFrame::deletes_on_close`) leaves the window the target: the run says `<NAME> has closed: the
window is grabbed`, and a later `--fill` or `--press` meant for it is refused
naming it (`qt_a_dialog_that_deletes_itself_on_close_leaves_the_window_the_target_headless`,
`qt_a_step_for_a_dialog_that_has_closed_is_refused_headless`). The target was
once a raw pointer, and such a run crashed at the grab after every step had
passed. A step that cannot be taken - an unknown
dialog or widget, a fill of a choice the dialog does not offer, a press of a
disabled button - ends the run with exit 1 and a sentence on stderr, never a
crash and never a silent no-op. The names a dialog's fields carry are listed
in its module (`crates/katana_window/src/survey/survey_dialogs.rs`, `survey_import_wizard.rs`,
`survey_points_ui.rs`, `crates/katana_window/src/ifc_dialogs.rs`, the managers' own).
File > Export IFC, for one, is `@fileExportIfc|ifcExportFile=out.ifc|!ifcExportPreview|?ifcExportClasses|!ifcExportExport`:
the preview's table printed, then the file written
(`qt_ifc_export_dialog_previews_each_class_and_writes_the_file_headless`). A
dialog that another dialog's button opened has no action to be named by, and
is a panel once it is shown: the definition editor is
`@formatSymbols|!symbolNew|%definitionEditorDialog|definitionName=TEST Post|...|!definitionSave`,
and `%symbolLibraryDialog` then makes the library the target again
(`qt_a_symbol_made_in_the_definition_editor_is_listed_by_the_symbol_library_headless`;
`docs/desktop.md`, "The definition editor"). The
IFC dialogs, which run lines, echo each on stderr as "> <line>" before its
reply (`MainWindow::run_ifc_command`), so a test reads which line a press ran.

A headless run echoes its command log to stderr, which is where a test reads
what a command REPORTED.

**Toolbars and torn-off menus.** Every move a person makes with a toolbar's
grip or a menu's tear-off line is an action a `*` step triggers
(`docs/desktop.md`, "Toolbars that dock and float, menus that tear off"):
`*viewToolBarDockDrawRight`, `*viewToolBarDockGISFloat`,
`*viewToolBarsReset`, a precise place
`*viewToolBarPlace:SurveyToolBar:bottom:0` or
`*viewToolBarPlace:GISToolBar:float:500,320,160`; a menu torn off
`*viewMenuTearOffViewMenu` (or `%viewMenu|!tearOffViewMenu`, the line
pressed as a click does), its panel docked `*viewMenuPanelDockViewMenuLeft`,
placed `*viewMenuPanelPlace:viewMenu:float:600,200,260,400`, closed
`*viewMenuPanelCloseViewMenu`, and a band's breadth
`*viewMenuBand:left:300`. A torn-off menu's panel is a dock, `%viewMenuTornOff`
makes it the target, and its items are pressed by their action names
(`!viewGrid`). `?toolBarLayout` prints every toolbar's place in order and
every torn-off menu's; `?DrawToolBar` one toolbar's
(`place=right:1 at=0 shown=yes drawn=1282,143,39,663` after `*viewToolBarDockDrawRight`: a column of its own beside Modify's); `?viewMenuTornOff` a
torn-off menu's (`place=left items=31 drawn=...`). A layout a headless run
makes is not saved: it neither reads nor writes the settings file.

**The window's own panels.** Layers, Properties, the command line, Reference
Data, Surfaces, Vertices and the survey points float and minimise by their
title bars (`docs/desktop.md`, "The window's own panels float and
minimise"), and by a `*` step each: `*viewPanelFloatLayersDock`,
`*viewPanelDockLayersDock`, `*viewPanelMinimisePropertiesDock`,
`*viewPanelRestorePropertiesDock`, and a precise rectangle
`*viewPanelPlace:CommandLineDock:float:400,300,600,150` - the panel named by
its dock (`LayersDock`, `PropertiesDock`, `CommandLineDock`,
`ReferenceDataDock`, `SurfacesDock`, `VerticesDock`, `SurveyPointsDock`). A
floating panel is the same dock target (`%LayersDock`), its eight sizing
edges and corners are the controls `LayersDockResizeLeft` and its seven
siblings (the dock's name, Resize, then Top, Right, Bottom, TopLeft, TopRight,
BottomLeft or BottomRight), and a minimised one's button in the status
bar's tray is `%MinimisedToolBar|!RestoreLayersDock`. `?windowPanels` prints
where each is: `LayersDock=float:63,167,240,312 PropertiesDock=docked;minimised
... SurfacesDock=docked;hidden`. The floating panels lie over one another in
an order the window keeps, the one floated, pressed or put back last on top:
`?windowPanelOrder` prints their docks from the lowest to the one on top
(`LayersDock PropertiesDock`), or `none` when no panel floats, and a Float
step for a panel that floats already (`*viewPanelFloatLayersDock`), or a
Place step, brings it over the others - a run's way to do what a press on
the panel does. A place's four numbers are whole ones a 32-bit integer
holds; a step with any other (`nan`, `1.5`) is refused as a name the window
does not know, and a corner or a size past 8388608 points is brought to
it. Vertices and the survey points are hidden until their own actions show
them (`*actionVerticesPanel`, `*surveyPointManager`), and a Float or Place
step shows one as well. The order is read by
`qt_the_windows_floating_panels_are_in_the_order_last_brought_up_headless`.

**The pointer.** A headless run has no mouse, and a tool's preview and its
picks follow one: before the pointer steps a run could start Insert Vertex
but never show where a vertex would go, and a pick step (a vertex, a
segment) refused every typed coordinate it was not written to take. `~` and
`+` (`MainWindow::pointer_at`, `ViewWorkspace::pointer_at`,
`viewport_widget::pointer_at`) paint the view so its transform is the one on
screen, map the model point to a pixel through it, send the view a real mouse
move - and for `+` a press and a release - and paint again. The view cannot
tell them from a person's mouse, so they drive the same code: snapping, the
grips, the tool's pick. Each prints one line, numbers exact
(`format_exact_real`), what the view then drew of the running tool's preview
by role (`crates/katana_window/src/drawing/feedback_painter.rs`) - `enter` counts where Enter,
not a click, would add:

    pointer: action=hover x=110.3 y=50 tool=draw.vertex.insert expects=point shapes=0 markers=0 target=1 added=1 removed=0 enter=0 focus=4 refused=no caption="new vertex between 1 and 2 · 15.000 from 1" prompt="Insert Vertex: Click on polyline 2 where the new vertex goes"

It is a reply record like every verb's (`docs/cad.md`): the roles' keys are
their names (`FeedbackRole::name`), and the caption and the prompt
are written by `katana_core::text::reply_quoted`, so `katana_core::text::read_reply_record` reads the
line back whole. Quoted by hand, Move Vertex's caption - which ends in a
bearing, `0°00'00"` - closed its value early and the line was no record at
all; it is written `0°00'00\"` now
(`qt_pointer_record_quotes_a_bearing_as_a_reply_does_headless`,
`vertex_tool_hover::the_pointer_record_reads_back_as_one_record_with_a_bearing_in_its_caption`).

The counts are of what is ON SCREEN: an Added vertex the painter leaves out
beside a Removed one (a fillet a few pixels across) is not counted, nor a
focus square thinned out of a dense string - `added=2` once stood over a
picture with no disc in it. A `+` the tool took is recorded as the view
then shows it: the caption is what the click did, and `refused=no`, until
the pointer moves off (`ToolHost::feedback`).

`tool=none` and zero counts with no tool running. A point outside the view
fails the run (exit 1, "is outside the view ... zoom to it first"), as a
spec that is not `x,y[,shift|ctrl]` does. The pointer's model point comes
back from its pixel within a few units in the last place, so what a click
made from it - a vertex put on a line - is matched to ten decimals, not
exactly (`qt_insert_vertex_puts_it_on_the_line_headless`). A person reads
the PNG for the look; the record is what a test asserts
(`qt_pointer_steps_hover_and_click_the_plan_view_headless`,
`qt_insert_vertex_shows_where_the_vertex_goes_headless`,
`qt_insert_vertex_beside_the_vertex_clicked_first_headless`,
`qt_insert_vertex_beyond_a_chosen_corner_shows_enter_not_a_refusal_headless`,
`qt_insert_vertex_refuses_a_choice_edited_since_headless`,
`qt_insert_vertex_is_answered_with_what_it_did_headless`,
`qt_delete_vertex_takes_the_chosen_vertex_headless`,
`qt_delete_vertex_previews_the_click_not_the_chosen_vertex_headless`).
A headless run's pointer never leaves the view - there is no step for
that - so a tool started after a `~` step previews where the pointer is;
in the window, the pointer leaving the view for a menu takes the preview
away (`plan_view_tools::no_preview_is_drawn_while_the_pointer_is_outside_the_view`).

The views are reached by their verbs (`docs/cad.md`, "The window's views:
VIEWS and ZOOM"), so a run sets up linked views as a person would and reads
back where each one is: `>VIEWS OPEN plan|>VIEWS LINK 1,2|>ZOOM CENTRE 50,40
SCALE 8 view=1|>VIEWS` prints the ZOOM's record with the line of the view that
followed it, then every view's record; `%View2` then makes that view's dock
the target, so the grab is the view with its bar
(`qt_linked_plan_views_zoom_together_headless`,
`qt_unlinking_one_of_two_views_unlinks_both_headless`). A dock is named
`View` and its id, the id a record's `view=` gives. `ZOOM SELECTION view=2`
frames the selection in view 2 and says what the scope took
(`qt_zoom_to_selection_moves_the_linked_views_headless`); a view that shows
none of it stays where it is and its record says `shown=0 moved=no`, which a
press of its bar's button reads back
(`%View2|!ViewZoomSelectionButton|>VIEWS`,
`qt_a_plan_views_zoom_to_selection_moves_nothing_it_does_not_show_headless`); and View > Zoom
To is driven by its own names - `@viewZoomTo|!zoomToScopeDrawing|zoomToFilterLayer=design|?zoomToLine|!zoomToRun|?zoomToStatus`
(`qt_zoom_to_dialog_runs_its_line_headless`).

## check_screenshot.cmake: the test side

Every `qt_*_headless` test in `tests/CMakeLists.txt` (and in `tests/geo/headless/`,
`tests/update/headless/` and `tests/interop/`) runs
`tools/check_screenshot.cmake` (or `tools/check_plot.cmake` for the plot,
`tools/check_sheets_headless.cmake` for the sheets) with `cmake -P`. The script COPIES the project it is given before opening it,
runs `katana` (the cargo-built program, `-DAPP`) with the switches its
variables ask for, and checks the result.
Its variables:

| Variable | Switch or check |
|---|---|
| `-DAPP`, `-DPROJECT`, `-DOUTPUT` | the program (the runner passes `${KATANA_PROGRAM_katana}`), the project to copy, the PNG to write (required) |
| `-DIMPORT=<file>` | a file to import first. It is put before every switch, `--customise` above all, which takes each path up to the next switch: after it, the file was read as one more customisation file, the one `CUSTOMISE` line loaded nothing, and nothing was imported (`qt_a_customisation_folder_and_an_import_file_are_both_taken_headless`) |
| `-DCUSTOMISE_DIR=<dir>` | `--customise` with every `*.customisation.json` in it, in name order - one `CUSTOMISE` line; a directory that holds none is reported and the run goes on, so give an `-DEXPECT` naming what must have loaded (`qt_customisation_headless`) |
| `-DTOGGLE_LAYER`, `-DSTYLE_MANAGER=ON`, `-DLAYER_MANAGER=ON`, `-DATTRIBUTES=<id>`, `-DDATASET_INFO`, `-DIMPORT_OPTIONS`, `-DSELECT_ALL=ON`, `-DCHECK_SHORTCUTS=ON`, `-DCHECK_MENUS=ON`, `-DCHECK_TOOLBARS=ON`, `-DCHECK_TOOLBAR_FIT=WxH,...`, `-DCHECK_SESSION_RESTORE=ON` | the switches of the same names |
| `-DACTIONS=a,b` | `--action` for each, commas because a CMake list does not survive `cmake -D` |
| `-DDIALOG=NAME` (or `-DSURVEY_DIALOG`) with `-DFILL=f=t\|f=t` and `-DPRESS=a,b` | one dialog, filled and pressed |
| `-DSCRIPT=<file.kcs>` | `--script`, before the `-DDRIVE` steps, so they can list what it made |
| `-DIMAGE_SIZE=<file>\|<width>\|<height>` | the run must write a PNG of exactly that size (a `SNAPSHOT`'s), read from its header; the file is removed first |
| `-DDRIVE=<step>\|<step>...` | the steps, by sigil, `\|` between them |
| `-DEXPECT=<regex>` | what the run printed must match |
| `-DFORBID=<regex>` | what the run printed must match NOTHING, after the run's own paths are replaced by `<path>` |
| `-DREFUSED=<regex>` | the run must be REFUSED - exit 1, never a crash - and print a match |
| `-DCOMPARE=<reference>\|<file>...` | every file the run writes must hold exactly the reference's text, line ends aside; the files are removed first |

`-DREFUSED` is how a test shows something is NOT offered: pressing a disabled
button, or filling a choice the dialog does not have, fails the run instead
of doing nothing. Give it a regex that names what came before the refusal as
well, so that a run stopped earlier for another reason cannot pass.

`-DFORBID` is how a test holds what the application SAYS to a vocabulary:
the Format menu and the customisation log name no other program, none of its
file suffixes, and neither of the two menu items that loaded them
(`qt_the_format_menu_and_the_customisation_log_name_no_other_program_headless`,
`-DFORBID=12[dD]|...`). It is matched after the run's own paths - the copy, the
output, the project, the customisation folder, the work folder, the
application's folder and the checkout - are replaced by `<path>`, so where a
checkout or worktree sits cannot fail it; the rest of a line that holds a path
is still read, and a failure prints the text that was checked. Pair it with an
`-DEXPECT`, so that a run which printed nothing cannot pass for one that said
nothing wrong. `docs/survey.md` has the survey import wizard's use of these.

Before any of `-DEXPECT`, `-DREFUSED` and `-DFORBID` is matched, the script
drops the whole lines in which a platform layer says it could not do a
window-management request - "This plugin does not support
propagateSizeHints()", `raise()`, `lower()`, window opacity or masks, keyboard
or mouse grabs. The C++ window's toolkit printed them on Linux, between two
report lines an `-DEXPECT` pairs, and failed four checks that passed on
Windows; the Rust window's headless runner has no platform layer and prints
none, and the rule stays so that no check can depend on one. Dropping only
those whole lines keeps every check able to say that two reports are
adjacent; loosening the checks to `.*` between the lines was rejected for
that reason. A note that can matter to a check - no device, no fonts - is not
in the list and is still matched.

A PNG must also be of plausible size (a window that painted only its
background compresses to a few kilobytes), and PDF and PNG headers are
compared as hex: CMake's plain `file(READ ... LIMIT 4)` returned `%PDF` plus a
newline on this platform and failed a good file.

## Updates in a headless run

Katana updates itself from the window (`docs/desktop.md`, "Help > Check for
Updates"). A headless run takes no part in that unless it is told to, so
that it is the same run on every machine and no test reaches a server by
starting the window:

- **No automatic check.** `UpdateWorkbench::start` is called by `main()` only
  for a window that is shown, and does nothing in a headless one.
- **No per-user state.** The UPDATE verbs are given the headless window's
  surface (`crates/katana_app/src/update_verbs.rs`, `HeadlessWindow`), whose context
  has no state folder: nothing is read from or written to the update folder
  of whoever runs the suite - not when the last check was, not a skipped
  version, not how the last update ended, which an interactive start shows
  once and clears. Settings > Updates says so, shows its box off and
  disabled, and has Save disabled: a headless run writes no credential store
  (`qt_settings_has_an_updates_page_that_says_what_a_check_sends_headless`,
  `qt_a_headless_run_saves_no_access_token_headless`). Its buttons that run
  a line still build it, and the verbs refuse for this surface every line
  that reads or changes what Katana keeps for one user: `!settingsUpdateUnblock`
  - "Offer the version that was put back again" - hands the executor
  `UPDATE BLOCKED CLEAR` and no other line, and `?settingsStatus` then shows
  the refusal, `reason=headless`
  (`qt_settings_offers_again_a_version_that_was_put_back_by_its_line_headless`,
  which reports the whole command log to show that one line and no second).
  It is held to the disk: the window's update checks are all given ONE state
  folder, removed before the first of them, and after the last of them it
  must not be there at all
  (`update_headless_checks_leave_no_update_state_folder_behind`, the cleanup
  of a fixture every one of them requires).
- **No dialog unless asked.** `@updateDialog` - or `@helpCheckForUpdates`,
  the menu item - opens it, and opening it checks nothing. A development
  copy, which is every build tree, is told it cannot update, from its own
  install record; an installed copy says what version it is and waits for
  `!updateCheckNow`. The dialog's sentences are `?updateStateText` and
  `?updateDetailText`, and a button its state does not show is hidden, so a
  press of it fails the run
  (`qt_a_copy_that_cannot_update_is_offered_no_check_in_the_update_dialog_headless`).
- **`UPDATE CHECK` and `UPDATE STATUS` when typed.** `>UPDATE CHECK` waits
  for its job, as a geoprocessing line does, so its reply is logged before
  the next step, and a dialog opened after it shows what the answer made of
  the view; in a build tree both answer without asking any server
  (`qt_a_typed_update_status_says_a_build_tree_is_a_development_copy_headless`,
  `qt_a_typed_update_check_is_run_as_a_job_and_its_answer_is_what_the_dialog_shows_headless`:
  `update=unsupported`, `reason=development_tree`, then the dialog's
  sentence).
- **A word typed after `UPDATE TOKEN` is shown nowhere.** No line takes an
  access token; one typed all the same is echoed as `***`, and what the verbs
  say back to it is logged without the word, in any case
  (`qt_a_token_typed_after_update_token_is_shown_nowhere_in_the_log_headless`:
  the whole command log is reported, and the word must be in nothing the run
  prints).
- **`UPDATE DOWNLOAD CONFIRM` and `UPDATE APPLY CONFIRM` reply
  `reason=headless`.** They are handed to the verbs as they are, which
  refuse them for this surface: a headless run never downloads and never
  replaces the program
  (`qt_a_typed_update_download_and_apply_say_a_headless_run_does_neither_headless`).
- **Release notes** open no browser: the address is logged, `notes_url=...`.
- **A start confirms nothing.** An interactive window of an installed copy
  settles, on its first idle turn, an update whose helper died before it was
  told that the new version starts (`docs/desktop.md`, "An update that was
  never said to start"). That writes per-user state, so a headless run never
  does it - the health run below included, which is the question and not the
  answer.

**A run given `--command` is not headless, and is still shown no box when an
update cannot be started.** `katana --command "UPDATE APPLY CONFIRM"` - with
no `--screenshot`, no plot and no `--script` - is a window a person may use:
shown, with the automatic check, and it does download and apply. When its
apply was prepared the window closes, and `main()` starts the update helper
as its last act. A helper that cannot be started is said on stderr, always:
"the update could not be started: ...", and the run ends with exit 1, the
release still downloaded. A window nobody drove says it in a message box as
well, since nobody reads a GUI program's stderr; a run that was given a line
to run - `--command`, `--enter` or `--run-line` - is shown none, because
whoever started it may not be there to close it, and it would wait for ever
(`crates/katana_window/src/bin/katana/main.rs`). Which runs are shown none is a function of the
steps the run was given, and tested (`update_failure_is_boxed`,
`update_decisions::an_update_that_could_not_be_started_is_boxed_only_in_a_window_nobody_drove`); `main()`'s
own path - stderr, exit 1, the box - is reached by no test (`docs/desktop.md`,
"Not done" under "Help > Check for Updates").

Two things every run does about updates, headless or not, both before the
window exists:

**`katana_update::recover`, first in `main()`.** The program looks whether an update
of the install it was started from was interrupted - a crash, a power cut -
and has the install put back before it goes on
(`crates/katana_update/src/recover.rs`). With nothing interrupted, which is
every start but that one, it is a listing of one folder, and of none in a
copy that has never updated: a build tree. This is not a per-user matter: an
install half swapped is no state for any run to start from. And it writes
no per-user state, whichever program starts it. Where a recovery is needed
the program runs the update helper as `katana_updater --recover <R>`, R
being the install folder; started so, the helper is given no state folder
and writes nothing per user - no `last.json`, no `state.json`, no
`cleanup.list`, no health marker. Recovery's only record is in the install
itself, `R/.update/recovery.log`: a line for each run that found something
to put right, and one for each record of the interrupted update's journal
that the rollback would not follow. The calling program READS the update
state folder, to find the copy of the helper the interrupted update ran from
(`run-<tx>/` there: it is outside the install, so it still runs when the
install's own `bin/` is half swapped), and that is all it does there. It
makes, changes and deletes nothing in that folder - no `cleanup.list` is
begun, and the copy it ran is left where it was
(`helper_swap::recovery_started_the_way_a_headless_program_starts_it_writes_the_recovery_log_and_no_per_user_state`
compares the folder before and after, entry by entry and byte by byte).
That copy is removed at the next start of an interactive window of the
installed copy, which learns of it from the install's own `recovery.log`;
no headless run removes it (`docs/update.md`, "Recovery"). A
recovery that fails is said on stderr with the command that puts the install
right by hand, and the run goes on.

**`--update-health TX`.** How the helper asks a version it has just put in
place whether it starts (`crates/katana_update/src/apply.rs`, step 7). The run
is headless and its window is never shown; the marker `healthy-<TX>` goes to
the update state folder (`crates/katana_update/src/state.rs`) - the one thing a
headless run writes to a per-user place, and the reason the switch exists.
Then it EXITS: the helper waits for that exit, and starts Katana again itself
as a person would (`docs/desktop.md`, "Help > Check for Updates", "the health
run exits"). `KATANA_UPDATE_STATE_DIR` names the state folder for a test
(`qt_the_health_run_writes_its_marker_and_exits_headless`, between a test
that empties the folder and one that reads the marker; a TX that is no id is
refused, `qt_a_health_run_given_no_transaction_id_is_refused_headless`).

The checks are `tests/update/headless/update_window.cmake`. The window's
checks are given one update state folder of the tests' own - which none of
them may make - the health run another, and every run no
`KATANA_UPDATE_TOKEN`, so that nothing of the person running the suite is
read.

## A headless session never opens a modal box

A modal box in a headless run is a hang until the test's timeout. So
`MainWindow::set_headless` turns every question into a sentence:

- the "far from the current drawing" question keeps survey coordinates and
  says so, and every "Import failed" box (`warn_user`) becomes a line in the
  log - a scripted import of a missing file used to sit on a warning box until
  the harness killed it;
- a question the window would have to ask - discard unsaved changes, discard
  the code manager's unapplied edits - is REFUSED and said rather than
  answered: a scripted `QUIT` with unapplied code edits, or `NEW` after an
  edit, fails, and the script can Apply or Revert, `SAVE` or `UNDO` first
  (`desktop.md`, "Failure modes");
- File > Open, Save As (and Save of a drawing with no project), Import Any
  File and Export Drawing open no file dialog and name the line that does the
  same - `OPEN <directory>`, `SAVE <directory>`,
  `IMPORT <file> [LOCAL | ALONGSIDE | OFFSET=dE,dN]`, `EXPORT <file>` - since
  `--trigger` reaches them by their control names
  (`MainWindow::refuse_file_dialog`,
  `qt_the_file_items_name_their_verbs_in_a_headless_run_headless`); Export of
  an empty drawing says so in the log, not in a box. The GIS menu's Import
  Vector Data, Import Raster, Import Point Cloud and Dataset Information ask
  for a file first as well, and were not guarded until 2026-10-07: each now
  names `IMPORT <file>` with its own kind's words, or `INFO <file>`
  (`qt_the_gis_items_that_ask_for_a_file_name_their_verbs_in_a_headless_run_headless`),
  and its dialog is still reached with `--import-options` or
  `--dataset-info`. Format > Load
  Customisation and Replace Loaded Customisation were two more: they are no
  menu items any more, and a `--trigger` of either fails the run as the name
  of no menu item (`qt_load_customisation_is_no_menu_item_headless`,
  `qt_replace_customisation_is_no_menu_item_headless`) - a customisation file
  is the `CUSTOMISE` line, `--customise`, or File > Settings > Import (its
  Import path field and button, driven as `settingsImportPath` and
  `settingsImport`);
- File > Run Script's Browse opens no file dialog and says to fill
  `scriptPath` instead; a script's run shows no progress dialog, and the
  person's Recent Scripts list is left alone;
- GIS > Convert Point Cloud to COPC opens no file dialog and names the verb
  that asks nothing, `COPC <source> <destination.copc.laz>`
  (`qt_copc_typed_on_the_windows_command_line_converts_the_cloud_headless`);
- the Sheets editor (`SheetEditor::set_headless`, set by File > Sheets) opens
  no file dialog either: an image view's Browse names `VIEW SET id
  file="path"`, and Sheet Set's Save, Load and Append name `SHEETS SAVE`,
  `LOAD` and `APPEND`; Load's "Replace the sheets?" is never asked. Its
  Generate Sheets and Page Setup open without waiting, so
  `*fileSheets|@sheetGenerate` and `@sheetPageSetup` fill them by their
  control names (`qt_generate_sheets_runs_the_line_it_shows_headless`,
  `qt_sheet_set_menu_runs_its_lines_headless`); a dialog goes when it
  closes, so a step after its OK names a new target (`%sheetToolBar`);
- Edit > Attributes, still modal, logs that it is modal and names the
  switch that grabs it (`--attributes`) instead of opening; Format > Layers
  is non-modal and opens as any manager does;
- the Format workbench tells each manager (`CustomisationServices::headless`),
  so the symbol library and the code manager open no file dialog and the code
  manager's close asks nothing, and Purge Unused does not ask.

## Not done

- **A grab can show a 3D view as it was before the last commands.** A run
  that makes a surface (`SURFACE FROM ...` opens the 3D view) and then draws
  contours (`CONTOUR SURFACE ...`) grabs a 3D view without the contours,
  though the plan view beside it has them; with `--report RenderView2` before
  the grab, which paints the view afresh, they are there (0.4.0, 2026-11-30,
  found retaking the front page's pictures, which use that step). Whether a
  person's window is behind in the same way until the view is touched is not
  checked. A test would grab such a run and count the view's contour ink.
- No headless run reaches the update dialog's states past "cannot update":
  every run here starts from a build tree, which is a development copy and
  never asks a server, downloads or applies. Those states, and what the
  window decides from a check's answer, the update folder and the last
  result, are the window tests' (`crates/katana_window/tests/update/update_dialog.rs`,
  `UpdateDialog` and `UpdateDecisions`), and the way from a check to a swap is
  the update system's own end-to-end tests'.
- No step presses a key, into a view or as an action's shortcut (`&KEY` was
  proposed for a view's own keys: Delete on a hot vertex, Ctrl held over a
  grip). Enter reaches a view through `>` alone. The view's keys are tested
  on a bare view (`crates/katana_window/tests/plan_view/`), and the whole
  way from a key through the window's shortcut pass to an action or to the
  view - Delete on a hot vertex among them - in
  `crates/katana_window/tests/main_window/keyboard_shortcuts.rs`, with real
  key events sent to the window through this runner's own frames
  (`desktop.md`, "A key reaches its action"); no process test presses one.
- No step drags: `+` is a press and a release at one point. A grip drag is
  a click to pick the grip up and a second click to put it down.
- A `--fill` of a list selects the row, as a click on its text does, but never
  ticks a checkable row: the shared scope widget's "The checked layers" list
  (`vectorExportLayers`, `globalModifyLayers`) cannot be ticked by a step. A
  run reaches the same export through the filter's layer field
  (`vectorExportFilterLayer=other`) or types the `LAYERS` line with
  `--run-line`. A `ROW=on` form of `--fill` for checkable rows would close it.
- A script or a pipe in a non-Western ANSI code page (Shift-JIS, Windows-1251)
  is read as Windows-1252, which is wrong for it: the `note:` says so, and the
  fix is to save the script as UTF-8. Reading it in the machine's own code
  page (`GetACP`) would be right on Windows and wrong for a script moved from
  another machine, so it was not guessed.
- **Not every path is known to keep a non-ASCII name whole.** Rust has no
  implicit text-to-path conversion, so the C++'s failure (a narrow string
  made a path in the ANSI code page, found in 32 C++ files on 2026-11-04)
  cannot recur as it was; but a path turned into text with
  `to_string_lossy`, to hand a file name to GDAL, PDAL or a message, loses a
  name that is not valid Unicode, where `katana_core::path_text::path_to_utf8`
  keeps it. Where to look, not re-checked since the port:
  `crates/katana_interop/src/import.rs`, `crates/katana_interop/src/terrain_io.rs`
  and `crates/katana_interop/src/archive12d.rs` (whose zip member names may be
  code page 437, and whose referenced file names, written on Windows, may be
  Windows-1252). Each reader wants a test that opens a file under a folder
  named as the `cli.non_ascii_*` tests' is. This is to be checked on the
  Windows build, which is being brought up.
