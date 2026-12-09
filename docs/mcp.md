# Claude and Katana: the MCP server

`katana_mcp` serves the Katana engine over the Model Context Protocol (MCP), so
that Claude - in Claude Desktop, Claude Code or any other MCP client - can run
an engineering project in Katana: open a project, draw and edit it, run the
survey calculations, lay out alignments and parcels, apply survey codes,
grade, check and draw located buried services by AS 5488 quality level - from
a schedule, or from the lines and points a survey or an import left in the
drawing (`UTILITY DRAW <scope> METHOD ...`) - and grade again, report, check
and write back as a schedule what is drawn (`UTILITY REPORT`, `VERIFY`,
`CLEARANCE`, `CHECK`, `DRAW`, `REGRADE`, `SCHEDULE`,
`docs/subsurface_utilities.md`), make the whole plan set of what is drawn in
one line (`UTILITY PLANSET`, whose steps the session runs in order; the
photograph is the window's and is left out here, said so in a `note`), change what a scope and a filter
take (`MODIFY`, `docs/cad.md`, "Scope and filter"), import and export, and
save it. The tool that runs commands names each `UTILITY` action and the
scope words in its description, since that is what a client reads first.
The window can then open the same project.

It is the session `katana_cli` runs (`crates/katana_app/src/session.rs`), served to a
client instead of typed. Every tool that changes anything is a shape over the
command line's verbs, so there is one implementation of each, pinned by the
`cli.*` tests, and Claude can do nothing that a person at `katana_cli` could
not. Every change is one undoable command, as it is when typed. (Six tools
run no line and change nothing: `katana_status`, `katana_customisation`,
`katana_road_objects`, `katana_leaders` and `katana_survey_job` read the
Document for what no reply holds as structure, and
`katana_check_update` asks whether a newer Katana has been released -
"Updates", below.)

The session starts with the customisation `katana_cli` starts with - the
kept file the environment variable `KATANA_CUSTOMISATION` names, else the
program's built-in one - and says which in the client's log
(`docs/customisation.md`, "What katana_cli and katana_mcp start with").

## Connecting a client

A client starts `katana_mcp` itself and talks to it over its standard streams;
nobody runs it by hand. `--project <directory>` opens that project when the
session starts.

**Claude Code**, from a terminal:

```sh
claude mcp add katana -- C:/path/to/Katana/bin/katana_mcp.exe
claude mcp add katana -- C:/path/to/Katana/bin/katana_mcp.exe --project C:/work/site-copy
```

**Claude Desktop**, in `claude_desktop_config.json` (Settings > Developer >
Edit Config), then restart Claude Desktop:

```json
{
  "mcpServers": {
    "katana": {
      "command": "C:/path/to/Katana/bin/katana_mcp.exe",
      "args": ["--project", "C:/work/site-copy"]
    }
  }
}
```

The path is `<build>/bin/katana_mcp.exe` in a build tree, or `bin/` of the bundle;
both find their runtime libraries beside themselves (`docs/building.md`). The
build tree's copy is fine for trying it out.

Then ask for the work in plain words - "open C:/work/site-copy, put the kerb
lines on a layer of their own and give me the parcel areas", "draw a 30 by 20
lot at 1000,2000 and label its bearings" - and Claude chooses the commands.

## Tools

| Tool | What it does | Runs |
|---|---|---|
| `katana_run_commands` | a list of commands, in order; stops at the first failure unless `stop_on_error` is false | each line |
| `katana_run_script` | a `.kcs` script file, as `katana_cli script.kcs` runs it: the path is UTF-8 from the JSON, and the file is decoded as a text file is (a byte order mark, UTF-16 or Windows-1252 read as the text they are; `docs/headless.md`, "Text and names") | each line of the file |
| `katana_help` | the command reference | `HELP` and the session's own verbs |
| `katana_status` | project, unsaved changes, entity, layer and alignment counts, current layer and style, selection, undo depth | nothing: read from the Document by `katana_cad::document_status::document_status`, as `STATUS` and `STATUS JSON` read it |
| `katana_new_project` | a new, empty drawing | `NEW` |
| `katana_open_project` | open a project directory | `OPEN "<path>"` |
| `katana_save_project` | save in place, or as a project at `path` | `SAVE` / `SAVE "<path>"` |
| `katana_list_entities` | every entity with its id, layer and measurements | `LIST` |
| `katana_describe_entity` | one entity in full | `INFO #<id>` |
| `katana_leaders` | the drawing's leaders, each with what its note says now - read off the entity its tip is on and the drawing's surfaces and alignments - its template, the preset it is and what it reads; and the presets, the surfaces and the alignments; `ids`, or a `scope` (`selection`, `drawing`, `area` with `area`, `layers` with `scope_layers` and `only`) with `scope_where` conditions - the shared grammar, `matched` counting the leaders it took, a scope that takes none giving none - and `target` narrow it (`docs/annotation.md`, "Scope and filter") | nothing: read from the Document, the object `LEADER LIST JSON` prints (`katana_cad::annotation::leader_presets::leaders_json_of`), with a `scope` member `{record, matched}` when a scope chose the leaders |
| `katana_import` | DXF, DWG (`docs/dwg.md`), MicroStation V7 DGN (natively, `docs/dgn.md`; a V8 design refused by name), GIS vector, raster and point-cloud files; the options of "I3 and I4" below (layers, where, sql, a scope, clip, fields, crs, a raster's band, a cloud's budget, preview ...); `placement` moves what a DXF, DWG, DGN, vector file or .12da archive holds as one piece: `local` (its lower-left corner to 0,0; also `local: true`), `alongside` (onto the drawing's lower-left corner) or `offset` (by `offset_east`, `offset_north`); `keep` by default; anything but keep is refused for rasters and clouds (`docs/interop.md`, "Placing an import"). `structuredContent.records` holds the reply's records as objects - `imported`, `placed`, `reference`, `surface`, `tally`, `warning` - numbers as numbers and `bounds` as `[x0, y0, x1, y1]` | `IMPORT "<path>" [LOCAL \| ALONGSIDE \| OFFSET=dE,dN]` |
| `katana_export` | DXF, DWG - `release` the DWG release written, R2018 when absent (`docs/dwg.md`) - MicroStation V7 DGN (on `seed`, the design it is written on, else GDAL's seed design; `level` records say which layer each level holds, `docs/dgn.md`), GIS vector formats and .12da archives (with the drawing's surfaces); the shared scope and EXPORT's options ("I3 and I4" below); with a .las or .laz path and `cloud` (an id or name), a reference point cloud as held (`docs/interop.md`, "The GIS menu"); `structuredContent.records` holds the `exported` record, then the `scope` record and any `warning` | `EXPORT "<path>" [<scope>] [<options>]`, `EXPORT "<path>" CLOUD <id\|name>` |
| `katana_undo` | undo, or with `redo` redo, `steps` steps | `UNDO n` / `REDO n` |
| `katana_customisation` | the session's customisation as structured data: `part` is `summary`, `codes`, `definitions` or `problems`, with `filter`, `name`, `offset` and `limit` ("The customisation", below) | nothing: read from the Document, through `cad` and the customisation format's own writer |
| `katana_road_objects` | the drawing's road objects - barriers, guide posts, signs, light poles, culverts, walls, fences, line markings - as structured data: each definition as the drawing keeps it, the solids made of it (id, IFC class and predefined type, layer, material, triangles, whether closed, quantities) and the problems ("Road objects", below) | `scope` (`selection`, `drawing`, `area`, `layers`), `area`, `layers`, `only`, `where` - the shared scope and filter, as `katana_export` takes them; none: every object. Read from the Document by `katana_cad::road::road_object_verbs::road_objects_report`; placing and editing them is `katana_run_commands`' `ROADOBJECT` lines |
| `katana_check_update` | whether a newer Katana has been released, and this copy's update status; read-only, and the one thing of the update system an agent has ("Updates", below) | no session line: the verbs' own `UPDATE CHECK` and `UPDATE STATUS` (`crates/katana_app/src/update_verbs.rs`), for the surface `UpdateSurface::Mcp` |
| `katana_survey_job` | the drawing's survey jobs, a job's observations by id with what the reduction made of each, and its residuals, as structured data: `part` is `jobs`, `observations` (with `job`, and `setup` or `target`) or `residuals` (with `job`, and `worst`) ("Survey jobs", below) | nothing: read from the Document by `katana_app::survey_job_verbs::job_observations` and `katana_app::survey_job_verbs::job_residuals`, what `SURVEY OBSERVATIONS` and `SURVEY RESIDUALS` print; leaving one out is `katana_run_commands`' `SURVEY EXCLUDE` |

Two tools were broken in every build with the GIS module until 2026-09-26,
and are pinned now by `mcp_server::describe_entity_describes_the_entity_it_names` and
`mcp_server::import_local_moves_a_quoted_paths_data_to_the_origin`:
`katana_describe_entity` sends `INFO <id>`, which the session read as
`INFO <file>` before the interpreter could see it; and `katana_import` with
`local: true` sends `IMPORT "<path>" LOCAL`, from which the session took the
`LOCAL` and left the quotes on the path. Both front ends now read an `INFO`
id and an `IMPORT` argument with the interpreter's own functions
(`CommandInterpreter::is_entity_id`, `CommandInterpreter::import_argument`).
`INFO 12` is still a file when one is called 12, so the tool sends `INFO #12`,
which is always the entity: with a file called `1` or `#1` in the server's
working directory (a mistyped shell `2>1` makes the first), it once answered
"no importer reads files named ''"
(`mcp_server::describe_entity_names_the_entity_whatever_files_the_working_directory_holds`).
The tool's description of `local` said it imported "in the drawing's own
coordinates rather than reprojecting"; it moves the data, and says so.

Selecting by kind is a line too, since 2026-11-03: `SELECT DRAWING WHERE
TYPE=leader` (any scope and filter of the shared grammar) answers
`scope=drawing where="TYPE=leader" matched=774 selected=774 types=leader:774`,
and the edit verbs after it act on what it selected - the server's
instructions say so, so an agent need not open `HELP` to find it
(`docs/cad.md`, "Select by kind";
`mcp_server::an_agent_selects_the_leaders_by_kind_and_recolours_only_them`).

Leaders are made with `katana_run_commands` - `LEADER #12 20,20 preset=surface
surface=ground` says how far point 12 is above the ground, `preset=level` its
level, `preset=cutfill` the cut or fill, `preset=name` its name, `preset=station
alignment=MC01` its station and offset - and read with `katana_leaders`, whose
description lists the presets and the values a template may name, so an
agent needs no `HELP` first. It reads the Document, as `katana_status` does:
a read is no line in the session's history
(`mcp_server::the_leaders_tool_gives_what_each_leader_says_and_the_presets`). It takes the shared
scope and filter under the names `katana_import` uses (`scope`, `area`,
`scope_layers`, `only`, `scope_where`) and says how many leaders the scope took
(`mcp_server::the_leaders_tool_takes_a_scope_and_filter_and_says_how_many_leaders_it_took`).
Every condition of a scope's list - `scope_where` here, `where` on the tools
that take a scope so - must hold, and `PROP=` may be in it more than once,
each one more property condition, as on the command line (`docs/cad.md`,
"Scope and filter"): `["PROP=string:15", "PROP=code:EU"]` takes what carries
both, and the reply's record says `where="PROP=string:15 PROP=code:EU"`
(`mcp_server::two_property_conditions_in_a_scope_take_only_what_meets_both`).
Leader records from `katana_leaders` and `LEADER LIST JSON` may also include
`landing_angle`, in radians, when a leader carries an explicit
landing direction. Its absence retains the usual direction inferred from
the leader geometry.

Labelling data from its attributes is the window's Attribute Template tab (Annotate > Leader Manager...) in
lines, and `katana_leaders`' description says so: `LEADER ATTRIBUTES <scope>`
lists every value a template can name across the entities the scope takes,
with counts and an example; `LEADER FOR <scope> template="..." PREVIEW` says
what each leader would say and makes nothing; without `PREVIEW` it makes them
in one step; `LABELSTYLE NEW name kind=point text="..."` keeps the template by
name and `labelstyle=name` makes leaders that read it (`docs/annotation.md`,
"Attribute leaders"). `spread=on` on `LEADER FOR`, or `LEADER SPREAD
<scope>`, keeps the notes apart and off the drawing's words (texts,
dimensions' figures, labels) and linework, names by `still=` the ones it
could not clear of notes, words and leader lines, so an agent moves them
(`LEADER SET id vertex=N at=x,y`), and counts by `online=` those left only
across linework, with nowhere clear of it;
`viewrotation=deg` measures them as a turned sheet's plan draws them
("Keeping notes apart").

The same records include `points` (the complete ordered `[x,y]` array),
`textStyle`, `paper_height`, `arrow_size` and `landing`. Inspect these before
moving a bend or note; index 0 is the arrow tip and the final point is the
note end. Edits use the shared command tool, with normal undo:

```json
{"commands":["LEADER SET 12 vertex=1 at=25,18 callout=box landingangle=180","LEADER LIST 12 JSON"]}
```

`at=` without `vertex=` moves the note end. `landingangle=auto` restores
automatic direction; numeric command values are degrees, while the report's
`landing_angle` is radians. An attached tip cannot be silently detached by a
coordinate edit. Frame and appearance edits also take the shared scope and
filter, for example `LEADER SET SELECTION callout=box`; an absolute point
edit requires exactly one matched leader.

An entity's attributes are read a level at a time through
`katana_run_commands` with `PROP TREE` (`docs/cad.md`, "Properties as a tree:
PROP TREE"): `katana_describe_entity` sends `INFO`, which prints every
property, and a surveyed string with thirty attributes on each of a
thousand vertices is thirty thousand lines of it. `PROP TREE`, on the
selection or any scope, answers the top of the tree - `Asset`,
`vertex` with how many names and values are beneath each - and `PROP TREE
UNDER vertex/3` one vertex's, in pages (`FROM`, `LIMIT`), as the window's
Properties panel reads them. No tool of its own was added: the verb's
records are already the structured answer, and a tool would be a second
spelling of it.

A delimited point file (CSV, TXT) is read and imported by the same verbs
given its column layout and unit, `SURVEY IMPORT <file> LAYOUT <template>
UNIT metres`, and the drawing's survey points are written to one by `SURVEY
EXPORT <file>`, both through `katana_run_commands` (`docs/survey.md`, "Point
files on the command line: LAYOUT, UNIT and SURVEY EXPORT").

A survey field file - any format the survey import reads, the opcode field
file (`.fld`) and the Sokkia SDR file (`.sdr`,
`mcp_server::an_agent_reads_and_imports_a_sokkia_sdr_file`) among them - is read and
imported the same way:
`SURVEY READ <file>` answers what the reader made of it in records (`survey`,
`content`, `declared`, each `warning` with its record), and `SURVEY IMPORT
<file>` imports it as a survey job, one undo step, answering with the job and
the reduction's warnings (`docs/survey.md`, "The opcode field file (.fld)"),
and with a `resection` record for each setup the reduction positioned by
resection: the setup, its point, the points it was computed `from`, its
northing, easting and height, their one-sigma precision (a priori, scaled by
the variance factor only where the resection's global test fails above), its
redundancy (plan + heights), how many of its residuals were `flagged`, its
geometry's `dilution` and whether that is `weak`, how many `checks` after the
file's resection block checked it, the `file_offset` from coordinates the file
gave for the station (or `none`), the setup it was `radiated_from` before its
own block resected it and the `radiation_offset` from there (or `none`), and
an `unapplied_scale_factor` where it fitted ground distances to grid
coordinates (or `none`). A setup that was not resected - its observations fit
two positions alike, or do not fix it - is in the warnings, with why. After
it, one
`resection_residual` record per residual the outlier test flagged or
rejected - the observation, its residual and `unit` (`rad` or `m`), its
a-priori `sigma`, `standardised` value and `state` - so an agent sees which,
however many other warnings come first
(`cli.survey_import_free_station_field_file`,
`cli.survey_import_resection_field_file`; `docs/survey.md`, "The reduction's
resection").
The import takes every reduction option of the wizard's Reduction step
through `SETTINGS <file>` and `SET <key>=<value> ...`, the settings' own text
form, and answers which settings it ran with (`settings`, and a `setting`
record for each that is not a default). A file that gives no coordinates is
imported by holding a point of the drawing: `FORWARD` puts a named point
there, and `SET control=<id>;drawing;fixed;0;fixed;0;fixed;0` holds it
(`mcp_server::an_agent_imports_a_file_with_no_coordinates_holding_a_point_of_the_drawing`;
`docs/survey.md`, "The reduction settings of SURVEY IMPORT"). The reply then
says where each point was held (`held`, with the drawing's entity) and what
the adjustment made of the data (`reduction`, and an `adjustment` record of
each run: its observations, unknowns and redundancy, variance factor, global
test, and the outliers flagged and rejected), so an agent is told of a
network whose global test failed as a person is; an id the drawing has at
two places is refused, naming both. The command tool's description names
these verbs, so an agent finds them from the tool list
(`mcp_server::the_command_tool_names_the_survey_field_file_verbs`). No tool of its
own: the lines are the whole of it, and the reply's records are the
structured answer.
`CRS SET` takes a WKT as the agent sends it, quotes and all
(`mcp_server::an_agent_imports_a_field_file_and_sets_the_system_by_its_wkt`); it once lost
them and refused every WKT whose names hold a blank.

`SURVEY IMPORT` also codes and strings what it draws, in that one undo step,
wherever survey codes are loaded: the points go to the layers and styles
their codes give them and are joined into lines, unless `CODES off` or
`LINEWORK off` says not to for the one line, or the customisation's two
switches do for every import. The reply says what was done in two more
records, after the reduction's warnings and before the `resection` records:
`coded points= matched= unmatched_codes= layers= styles=`, then an
`unmatched_code` record for each code no rule answers (the first ten, then
`unmatched_codes_more=`), and `linework lines= unplaced= layers= styles=`,
each counting the layers and styles its own step made. A step that did not
run answers `coded none reason=<word>` or `linework none reason=<word>` -
`off`, `no-survey-codes`, `no-codes-in-file`, `no-rule-matches` or
`no-points` - and none of them fails the line (`docs/survey.md`, "SURVEY
IMPORT codes and strings what it draws"). Points already in the drawing are
strung by `LINEWORK [<scope>] [WHERE k=v ...] [PROPERTY <name>] [ORDER
number|entity] [CHORD <length>] [PREVIEW]`, a verb of the shared interpreter
that answers in records as well and leaves out, counted, the points their
survey job has strung and the lines the drawing already holds
(`docs/survey_coding.md`, "`LINEWORK` on the command line"; `HELP LINEWORK`).
The command tool's description names the two words and `LINEWORK` with its
grammar - `PROPERTY` and `CHORD` among it, since the verb took them on
2026-10-07 - so an agent finds them from the tool list alone
(`mcp_server::the_command_tool_names_the_survey_field_file_verbs`).

The annotation styles are read and changed through `katana_run_commands`
with the verbs the window's managers send (`docs/annotation.md`): `DIMSTYLE
INFO name` answers one record of every field, the layers that name the style
and what a dimension of ten reads as, and `DIMSTYLE SET name field value
[field value ...]` changes several fields as one undo step
(`mcp_server::dimension_styles_are_set_in_one_step_and_read_back_as_a_record`). A text is
edited as the window's Edit Text edits it, several keys in one `TEXTEDIT`
with `\n` for a line break, and `katana_describe_entity` reads it back with
the break written the same way
(`mcp_server::a_text_is_edited_in_one_step_and_described_with_its_line_breaks`). The label
rules tab's Preview is `AUTOLABEL PREVIEW` of the rules named, which answers
the counts and a `rule=NAME labels=N` record a rule, and `LABELSTYLE VALUES
kind` lists what a template may say
(`mcp_server::chosen_label_rules_are_previewed_by_name_with_a_count_for_each`).

Paper-based library linestyles and symbols have a separate **per-plan-view
style scale**, not `ANNOSCALE` or camera zoom (`docs/plan_view.md`, "Paper
style scale"). After a desktop view has recorded its scale and saved the
project, open that project and run, through `katana_run_commands`:

```json
{"commands":["VIEWS SCALE LIST","VIEWS SCALE 1 1:500","VIEWS SCALE 1","SAVE"]}
```

Use the actual id from the list, not a guessed `1`. A fixed scale replies
`view=1 kind=plan paper_scale=500 changed=yes`; `VIEWS SCALE 1 AUTO` restores
fixed screen sizing. Each changed assignment is one normal undo step,
reachable through `katana_undo` or `UNDO`; an unchanged value records no
step. The project keeps versioned JSON and the window applies the assignment
when that view id exists. This changes neither the entities nor annotation
or plot scales. MCP and CLI have no live views: only previously saved plan
view assignments may be named here, and a new session lists `views=0`.
An unknown id, zero, non-finite or out-of-range denominator is refused with
the specific error and no edit. `crates/katana_app/tests/session/view_scale.rs` exercises the
MCP result records, undo and the refusal to invent a view.

Each tool that runs commands answers with a transcript (`> command`, then what
it printed and any error or warning) and, to clients of MCP 2025-06-18 or later,
the same as structured content: each command's `ok`, `output` and `messages`,
and `status`, the drawing's state after the call. `isError` is true when a
command failed, so the model sees the failure and the reason.

An argument a tool does not declare is refused before anything runs, naming
it and the arguments the tool takes. Every schema says
`additionalProperties: false`, but a client need not check it, and the
server used to ignore such an argument: `{"split": true}` given to
`katana_export` (whose word is `split_by_layer`) wrote one layer where the
agent had asked for one per drawing layer, and said nothing
(`mcp_server::an_argument_the_tool_does_not_declare_is_refused_by_name_and_nothing_runs`).

The help (`katana://help`), the status (`katana://status`) and the
customisation (`katana://customisation`, "The customisation" below) are also
resources, for a client that attaches context rather than calling tools. The
status - the tool's text and structured content, and the resource - is the
interpreter's `STATUS` and `STATUS JSON` (`docs/cad.md`, "STATUS"), so an
agent driving the window or `katana_cli` reads the same record. The
drawing's surface display styles (`katana://surface-styles`) are the fourth:
`SURFACESTYLE LIST JSON`, read from the Document as the customisation is, so
reading them leaves no line in the session's history - every style, what it
shows in plan and in 3D, its colours, contours, ramp, bands and stops, and
which is the default (`docs/terrain.md`, "Surfaces in the drawing"). When the
project's own styles could not be read - a newer Katana wrote them, or they
are damaged - the built-ins only stand in, and the resource says so with
`"standing_in": {"code", "message"}` and `"editable"` (`katana_cad::terrain::surface_verbs::surface_styles_report`,
as `SURFACESTYLE LIST JSON` does); an agent
changes them with SURFACESTYLE lines through `katana_run_commands`
(`mcp_server::the_surface_styles_are_a_resource_as_surface_style_list_json_says_them`). With
the GIS module, `katana://formats` is the fifth: `FORMATS JSON`, every format
this GDAL reads and writes (`katana_formats`, below).

The road model (`katana://road-model`, since 2026-10-15) is `ROADMODEL JSON`
(`katana_cad::road::road_verbs::road_model_json`, `docs/road_design.md`): every 3D object of every
corridor and every placed road object - its id, kind, IFC class and
predefined type, facility and part, material, colour, layer, triangle count
and box, quantities and properties, but not its mesh - and every problem that
kept something from being built. Read from the Document, as the status is,
so reading it leaves no line in the history; the verbs that make and edit
the road model reach the server through `katana_run_commands` like any other
(`mcp_server::the_road_model_is_a_resource_as_road_model_json_gives_it`).

Annotation needs no tool of its own: its verbs reply in `key=value` records
(`docs/annotation.md`, "The verbs"), which come back in each command's
`output`. `LABEL LAYOUT` names every label piece that found no room on a
line of its own (`label=4 piece=0 suppressed=yes`), so an agent can select it
or pin it elsewhere with `LABEL SET id at=x,y`, as the window's Label Layout
Report does (`mcp_server::label_layout_names_the_labels_with_no_room_so_an_agent_can_move_them`).

## The customisation

A session's customisation is what turns field codes into a drawing: the
linestyle and symbol definitions, the survey code rules, the colours and the
settings (`docs/customisation.md`). An agent reads it as data with one tool
and one resource, and changes it with the `CUSTOMISE` lines every front end
runs.

### Reading: katana_customisation and katana://customisation

| In | Out |
|---|---|
| `{part: "summary"}` | cad's report as one object, with no `part` or `total` beside its members: `name`, `origin`, `kept`, `description`, `notice`, `basedOn`, `builtIn`, `builtIns`, `sources` (each with its notice), `counts`, `automation`, `linework`, `colours`, `labelStyles`, `sheetNotes`, `problems` (counted), `coverage`, `missing`, `start` - what `CUSTOMISE JSON` prints (`docs/customisation.md`, "The replies") |
| `{part: "codes", filter?, offset?, limit?}` | `{part, total, offset, limit, codes: [{index, key, sets, ...}]}`: one object a survey code rule |
| `{part: "definitions", filter?, offset?, limit?}` | `{part, total, offset, limit, definitions: [{name, kind, group, units, atVertices, from}]}` |
| `{part: "definitions", name}` | the same with the ONE definition of that name, whole: those six members and everything else its file holds, `strokes` included |
| `{part: "problems", filter?, offset?, limit?}` | `{part, total, offset, limit, rules, cannotApply, warnings, problems: [{index, key, sets, severity, kind, message}]}`: the lint `CODE CHECK` prints |

- **The summary is one object, and the only part with no envelope.** It is
  `katana_cad::customisation_report::customisation_json` whole: no `part`, `total`, `offset` or `limit`
  stands beside cad's members, and the three lists alone are `{part, total,
  offset, limit, <part>: [...]}`. The tool's description says so, since a
  client that looked for `part` in every reply found none in this one.
  *Rejected: adding `part: "summary"` beside cad's members, or putting the
  object inside the lists' envelope.* The tool, the resource and `CUSTOMISE
  JSON` would then give three different objects for one report, and a member
  cad adds later could meet one of the tool's own under the same name. A
  caller knows which part it asked for.
- **`labelStyles` and `sheetNotes` say what the customisation offers a plan**
  (`docs/customisation.md`, "Label styles and sheet notes"):
  `[{name, kind}]` and `[{name, title, emphasis, lines}]`, in its order. The
  styles are used by name once they are in the drawing
  (`LEADER ... labelstyle=<name>`), and an install puts there each the
  drawing lacks; a
  note's words are a line away, `CUSTOMISE NOTE <name>` through
  `katana_run_commands`, a record a line of its text (`line text=...`), and
  `CUSTOMISE NOTES` lists them as records. The summary names them and does
  not hold the text: a note of the AS 5488 classification is seventeen
  paragraphs, and a summary is read whole at every call.
  `mcp_server::the_summary_names_the_label_styles_and_notes_and_a_line_reads_a_note`
  holds it.
- **`builtIns` lists the built-in customisations the program has**, so that an
  agent can see what `CUSTOMISE BUILTIN <name>` would choose from:
  `[{name, description, source, default, active, definitions, codes, rules}]`,
  the default first, with `problem` on one that did not read. `default` marks the
  built-in of the run (`builtIn` names it), `active` the one the session is - none
  for a kept or edited copy, whose `basedOn` says which it came from - and
  `source` the file it was compiled in from. It is the list `CUSTOMISE BUILTIN` and
  Settings show (`katana_cad::customisation_host::built_in_choices`); `mcp_server::the_customisation_summary_lists_the_built_ins_the_program_has`
  holds it. To choose one, an agent runs the line through `katana_run_commands`.
  A name in `missing` that is also a `name` here (a project saved while NSW
  was the session, opened under the default) is no file to `CUSTOMISE`: the same
  line, `CUSTOMISE BUILTIN <name>`, loads it. The window's and `katana_cli`'s
  warnings say so in words (`katana_cad::customisation_host::built_in_advice_for`); a client of `katana_mcp`
  never reads standard error, so it reads the two lists side by side.
- **`start` is what went wrong when the session started**:
  `{problems: [sentence], keptFromAnotherBuiltIn}`. A kept file that did not
  read - and what started in its place - and a built-in that did not read are
  `problems`; a kept customisation made from another built-in than the program
  has is the flag. Both are also printed once at the start, on standard
  error, which is the client's log and never reaches the agent: one whose
  kept file had been refused read `origin: builtIn` in the summary and
  nothing of why. It is always there, `[]` and `false` when the start had
  nothing to say, and it is of the START - a load or an edit since does not
  change it (`docs/customisation.md`, "What katana_cli and katana_mcp start
  with").
- **A rule and a definition are the objects a file holds, and one member
  more.** Each is written by the Katana customisation format's own writer
  (`katana_entity::customisation::customisation_to_json`, `katana_entity::customisation::definition_to_json`) and read back as
  JSON, so a member is spelt here exactly as `docs/customisation.md`, "The
  members", spells it. The tool has no words of its own for what a
  customisation holds. A member at its default is left out, as in a file.
  *Rejected: building the objects from the model by hand*, which is a second
  writer of every member the format has one for, and would go on saying an
  old word after the format's table changed.
  **`index` (a rule) and `kind` (a definition) are the tool's own and no
  file's.** A file says a rule's place by its order in `codes` and a
  definition's kind by the list it is in, `linestyles` or `symbols`, and its
  reader is strict: an entry copied into a file whole is refused for that
  member (`codes[0] "WM*": unknown member "index"`). With it taken off, a
  rule, or a definition read whole by `name`, is an entry of a file and loads.
  An entry of the definitions LIST is not: it has no strokes, and merged in
  it would put a definition that draws nothing in the place of the one of
  its name.
- **`index` is a rule's identity.** It is its place in the map, which is its
  precedence and what `CODE EXPLAIN` and `CODE CHECK` cite it by ("rule #57");
  an issue of `problems` carries the `index` of its rule, so the two lists
  join.
- **A definition's list entry says six things for every definition** - `kind`
  is `linestyle` or `symbol`, by the list of its file it sits in; `units` and
  `atVertices` are said even where a file leaves them at their default;
  `from` is the customisation it came from - and never its strokes. A
  library is tens of thousands of strokes; they come only for the one
  definition `name` picks, matched as it is written.
- **The lists are paged.** `total` is how many entries `filter` took,
  `offset` and `limit` choose the page (100 unless said, at most 1,000), and
  an offset past the end is an empty page. `filter` is a substring with
  letter case ignored: of a rule's key, comment or layer; of a definition's
  name or group; of an issue's key, kind or message. `rules`, `cannotApply`
  and `warnings` count the whole lint, whatever the filter - the three
  numbers the summary's `problems` has, by the same names.
- **An argument that says nothing for the part is refused**, as an
  undeclared one is: a `filter` on the summary, a `name` with `codes`, a
  `filter` beside a `name`. Ignored, the call would answer something other
  than what was asked.
- **The text is the same object**, for a client older than structured
  content.
- **It reads the Document, not a line.** The verbs that list a customisation
  reply in text made for a person - a line a code, not an object a rule -
  and a read sent through a line would sit in the command history of a
  session it never changed. `katana://customisation` is the summary, the same
  function (`katana_cad::customisation_report::customisation_json`), as `katana://status` is the status.

`mcp_server::the_customisation_summary_is_cads_report_as_a_tool_and_as_a_resource`,
`mcp_server::the_codes_part_gives_each_rule_as_its_file_holds_it_filtered_and_paged`,
`mcp_server::the_definitions_part_lists_each_definition_and_gives_strokes_only_for_the_one_named`
and `mcp_server::the_problems_part_is_the_rules_lint_an_object_an_issue` pin them, on the
three files of `tests/data/customisation` and on what their text holds.
`mcp_server::a_rule_or_a_definition_the_tool_gave_loads_back_once_the_tools_own_member_is_taken_off`
loads a rule and a definition back both ways, refused with the tool's member
and read back the same without it. The two tests of `start` run a PROGRAM's
session, as `katana_mcp` has one, with the two start-up variables set:
`mcp_server::what_went_wrong_when_the_session_started_is_in_the_summary_and_the_resource`
(the kept file holds a rule copied from the tool, `index` and all) and
`mcp_server::a_kept_customisation_made_from_another_built_in_is_said_in_the_summary`.

### Changing: export, edit the JSON, load it back

There is no tool that edits a rule or a definition, and none is wanted
(`docs/customisation.md`, "The verbs: decisions, and what was rejected": the
file is the one door for an edit). An agent edits a customisation as a person
with an editor does, through `katana_run_commands`:

1. `CUSTOMISE EXPORT "<file>"` writes the session as ONE Katana customisation
   file, in JSON, a rule and a stroke a line. With `CODES`, `LINESTYLES`,
   `SYMBOLS` or `ONLY <definition>...` it writes that part alone.
2. The agent changes the JSON: a rule's `layer`, a new entry in `codes`, a
   definition's strokes. The format is strict - a member it does not know, or
   a value of the wrong kind, is refused naming the entry - so a mistake is a
   refusal that says where, not a rule silently dropped. An entry taken from
   `katana_customisation` goes in without the tool's own member, `index` or
   `kind` ("Reading", above).
3. `CUSTOMISE REPLACE "<file>"` loads it in the place of what is loaded, or
   `CUSTOMISE "<file>"` MERGES it: a definition takes the place of the one of
   its name, and the rules a file gives a key in a section take the place of
   that key's rules there. So a file holding only what changes - two rules,
   one symbol - is an edit, and nothing else in the session moves.

`CUSTOMISE REMOVE` deletes definitions and `CUSTOMISE REMOVE CODE` a key's
rules (a merge cannot delete), `CUSTOMISE SET` sets the two automation
switches and the linework codes, and `CUSTOMISE` alone, or the tool above,
says what the session holds afterwards. A load is all or nothing: one file
that does not read, or one thing refused in one, loads none of them, and the
reply lists every reason. A survey code file (`.mapfile`) or a style library
(`.4d`) of another program is not a Katana customisation file and is refused
as that.

A change lasts the session. `CUSTOMISE KEEP` makes it what the next start
gives, and is refused unless the server was started with
`KATANA_CUSTOMISATION` naming the file to keep it in: an agent trying a
customisation must not be rewriting its user's by accident. A kept file that
does not read at the next start is not what starts - the built-in is - and
the summary's `start.problems` says so and why.

`mcp_server::a_customisation_is_edited_by_exporting_it_changing_the_json_and_loading_it_back`
runs the round trip: it exports, moves one rule to another layer in the JSON,
loads the file back and reads the rule with the tool. `katana_run_commands`'
description names the lines, and `katana_customisation`'s says that it only
reads and where an edit goes
(`mcp_server::the_tool_list_says_how_a_customisation_is_loaded_written_and_read`).

## Road objects

The barriers, guide posts, signs, light poles, culverts, walls, fences and
line markings of `docs/road_objects.md` are placed and edited by the
`ROADOBJECT` lines `katana_run_commands` runs (`ROADOBJECT KINDS <kind>`
lists a kind's keys, units, ranges and defaults; `HELP ROADOBJECT` every
word). `katana_road_objects` reads them back as structured data, from the
Document, so asking leaves no line in the history: `objects` holds each
definition as the drawing keeps it (`id`, `kind`, `placement`, the
`parameters` given) with `made` - the solids made of it, each with `id`,
`ifc_class`, `predefined_type`, `layer`, `material`, `triangles`, `closed`
and `quantities` by their IFC names (`Length`, `Height`, `Count`,
`GrossArea`, `GrossVolume` ...) - and its `problems`; `problems` holds every
object's, each with its `source`. A tool rather than a resource, so an agent
is told of it in the tool list it reads first.
`mcp_server::the_road_objects_tool_gives_each_definition_what_was_made_of_it_and_its_problems`
places a barrier, reads it, deletes its alignment and reads the problem.

The tool takes the shared scope and filter (`docs/road_objects.md`, "Scope and
filter"), written as `katana_export` writes them (`scope_argument_words`, the one
reading of those arguments): `scope` is `selection`, `drawing`, `area` (with
`area`, `[x0, y0, x1, y1]`) or `layers` (with `layers` and `only`), an `area`
alone is the scope, and `where` is a list of conditions - `["PROP=kind:barrier",
"LAYER=road/objects/*"]` - which alone filter the selection, as `WHERE` alone does
on the command line. With any of them only the objects they take are reported,
and the structured content gains `scope`: `record` (the scope's record, as
`ROADOBJECT LIST <scope>` leads its reply with it), `matched`, and `unmade` (the
objects the scope would take but for not being made, which have no plan extent).
A scope that takes nothing is a reply with no objects. A layer the drawing lacks,
a `TYPE`, `STYLE` or `TEXT` condition (an entity's, refused for a road object by
name) and `layers` without `scope` are refused. `VIEW` is the window's and is not
offered; `area` says the same without one.
`mcp_server::the_road_objects_tool_takes_the_shared_scope_and_filter_and_says_what_it_took`
places a barrier and a sign and takes them by layer, by area, by filter on the
drawing and by filter on the (empty) selection.

## Survey jobs

A survey job is a field file `SURVEY IMPORT` brought in, kept with its
settings so it can be reduced again (`docs/survey.md`, "Leaving out an
observation"). An agent reaches its observations through two doors, which
say the same facts because one function computes them:

- the lines, through `katana_run_commands`: `SURVEY JOBS`, `SURVEY
  OBSERVATIONS <job> [SETUP <name>] [TARGET <point>]`, `SURVEY EXCLUDE <job>
  <id> ... [HANDEDITS keep|overwrite|refuse]`, `SURVEY INCLUDE`, `SURVEY
  READJUST <job> [SET <key>=<value> ...]` and `SURVEY RESIDUALS <job> [WORST
  <n>]`, replying in records as at `katana_cli`; the tool's description names
  them;
- `katana_survey_job` (`crates/katana_app/src/mcp/survey_job.rs`), which reads
  the Document and gives them as JSON: `part` `jobs` - each job's `id`,
  `file`, `format`, `setups`, `observations`, `points`, `excluded`, `method`,
  `layer`; `observations` with `job` - `setups` (the names), `observations`
  (all of the file's), `excluded`, `listed` and `rows`, each with `id`
  (`<setup>.<number>`), `setup`, `at`, `target`, `kind`, `values` (a list,
  in `unit`), `face`, `pointing`, `record`, `excluded`, `state`, and `reason`,
  `face_spread` and `residual` (`{residual, sigma, standardised, state}`)
  where there are any; `residuals` with `job` - `kind` (`radiation`,
  `traverse` or `network`), `method`, the totals, `adjustments`,
  `face_pairs` (with `ratio`, the worst spread over its tolerance),
  `misclosures`, `residuals` and `points`, each list worst first and cut to
  `worst` when given.

The members are the records' keys, so what an agent reads in the JSON it
finds again in a reply. A tool and not only the lines because an agent
choosing which reading to leave out wants the values as numbers and the
spread beside each, not text to take apart; and a resource was not added
beside it, as the customisation has one, because a job's listing takes
arguments (which job, which setup) that a resource's address would have to
carry. It reads only: the job's stored file is read again and reduced with its
settings, as the Survey Jobs dialog's Preview does, and a read is no line in
the session's history. Leaving an observation out changes the drawing and is
an undo step, so it is a line.

`mcp_server::an_agent_reads_a_jobs_observations_and_leaves_the_bad_one_out`
imports `tests/surveyio/data/fld/exclusion.fld`, finds the face-right reading
whose pair is 36" apart by its `face_spread`, leaves it out with `SURVEY
EXCLUDE` and reads it back as excluded, and the radiation job's face pair with
nothing left to check; `mcp_server::the_survey_job_tool_refuses_what_it_cannot_answer`
holds the refusals - a part it has not, a job the drawing has not, a missing
or a stray argument, `worst` below 1, a setup the job has not - and that the
tool list names the tool and the command tool the lines.

## Geoprocessing tools

GDAL's algorithm framework (`docs/geoprocessing.md`) as tools, in
`crates/katana_app/src/geo/mcp_geo_tools.rs`, with the GIS module only. They are
built from the same helpers as the tools above (`crates/katana_app/src/mcp/tools.rs`:
`Tool`, `ToolReply`, `ToolRefusal`, `object_schema`, `hints`, `one_line`),
which moved there from `mcp_server.rs` unchanged so that a tool in another
file is the same kind of thing. One subsection per geoprocessing package;
each adds its tools in its own block of `mcp_geo_tools.rs`.

### F0: katana_gdal_catalogue, katana_gdal_describe, katana_gdal_run

| Tool | In | Out |
|---|---|---|
| `katana_gdal_catalogue` | `{filter?, schemas?}`: a group (`raster`, `vector grid`) or words to look for | `{gdal_version, algorithms: [{path, name, description, aliases, policy, url, container, arguments_schema?, inputs_schema?}]}`; the schemas only when 20 or fewer are listed |
| `katana_gdal_describe` | `{algorithm}`: `"raster hillshade"`, aliases taken | `{algorithm, arguments: [{name, short_name, aliases, type, required, positional, category, default, choices, min: {value, inclusive}, max, count: {min, max}, dataset: {kinds, accepts, update, sources}, depends_on, exclusion_group, dependency_group, input, output, description}], arguments_schema, inputs_schema, gdal_usage}` |
| `katana_gdal_run` | `{algorithm, arguments?, tokens?, inputs?, output?, confirm?, overwrite?, preview?}` | `{ok, line, algorithm, inputs, scope: [{arg, matched, used, points, lines, polygons, skipped: {reason: n}}], outputs: [{arg, kind, target, layer?, created?, id?, name?, raster?: {width, height}, file?}], text?, return_code?, warnings, cancelled, seconds}` |

- **Read-only tools read the bridge.** `katana_gdal_catalogue` and
  `katana_gdal_describe` change nothing, so they read the bridge directly;
  a line would add nothing. Their schemas are generated from the argument
  specs GDAL declares (`crates/katana_app/src/geo/schema.rs`). An algorithm's
  `arguments_schema` is the JSON Schema of `katana_gdal_run`'s `arguments`,
  and its `inputs_schema` that of its `inputs`. Each input is offered only
  the sources its kinds read (`dataset.sources`): a raster input no drawing
  scope, a vector input no raster or surface, a file to every input
  (`geo_executor::the_inputs_schema_offers_only_the_sources_an_argument_reads`). A
  source of another kind given anyway is refused by the GDAL verb's binder
  before anything runs, as it is on the command line and in the window
  (`mcp_server::gdal_run_refuses_a_source_the_input_does_not_read`).
- **`katana_gdal_run` builds a line.** It builds the GDAL line a person would
  type and runs it through the Session:
  - `arguments` become GDAL's `--name=value` words; a dataset argument there
    is refused, since datasets are `inputs`;
  - `tokens` are GDAL's own words, as they are;
  - each input becomes a FROM clause; a source is `{scope: "selection" |
    "drawing" | "area" | "layers", area?, layers?, only?, where?}`, written
    by the shared `katana_cad::scope_verbs::format_scope_words`, or `{raster}`, `{surface, cell?}`,
    `{file, layer?}`; `{where}` without `scope` is the selection, filtered,
    as `WHERE` alone reads on the command line, and is written `SELECTION
    WHERE ...` (so is `katana_export`'s `where` without `scope`);
  - `output` becomes the TO clause: `{layer}`, `{reference}`,
    `{file, format?, overwrite?}` or `{surface}`.

  The text echoes the line (`> GDAL ...`) with the records the command line
  prints; the structured content is those records, read back by
  `katana_app::geo::replies::parse_records`, so an agent reads what the scope matched and what was
  made without parsing text.
- **Confirm algorithms are gated.** An algorithm whose policy is confirm - it
  changes or removes existing data: vsi delete, dataset rename, raster edit
  ... - is refused unless `confirm: true`. The verb refuses it again without
  CONFIRM. The tool's hints are destructive and open-world, since a FILE
  source may be a URL.
- **So are a pipeline's steps and words.** A pipeline is a Safe leaf, but a
  pipeline with an `update` step writes into a dataset already there: it
  needs `confirm: true` too, however `tokens` quote it. GDAL's own words
  that change an existing dataset (`--overwrite`, `--append`, `--update`,
  `--upsert`, `--overwrite-layer`, `--add`, `--resume`), in a pipeline
  or not, need `overwrite: true`, which adds OVERWRITE to the line; the verb
  refuses both again (`docs/geoprocessing.md`, "Safety").

`mcp_server::gdal_run_refuses_a_pipeline_that_changes_existing_data_unless_told_to`,
`mcp_server::gdal_catalogue_lists_hillshade`,
`mcp_server::gdal_describe_gives_a_schema_with_bounds`,
`mcp_server::gdal_run_builds_the_line_and_returns_outputs`,
`mcp_server::gdal_run_refuses_a_confirm_algorithm_without_confirm` and
`mcp_server::gdal_run_refuses_an_argument_the_algorithm_has_not` pin them.

### T0: katana_terrain_list

| Tool | Arguments | Structured content |
|---|---|---|
| `katana_terrain_list` | `{}` | `{surfaces: [{name, triangles, points, bounds: [x0, y0, x1, y1], zmin, zmax, plan_area, source, style, visible}], rasters: [{id, name, role, width, height, cell, crs, nodata, source, derived_from}]}` |

It runs `SURFACE LIST JSON` through the Session, as the command line would,
and hands its JSON back: the surfaces a terrain verb reads as `SURFACE
<name>` and the rasters it reads as `RASTER <id|name>` (`docs/terrain.md`,
"Surfaces on every front end"). A raster's `cell` is null unless its cells
are square and unrotated; `nodata` is null until the reference-layer work
reads it. A surface's `style` is the display style it is drawn in - the
drawing's default when it has none of its own - and `visible` whether the
views draw it. The surfaces are the drawing's, saved with the project and
undone like any edit (`docs/terrain.md`, "Surfaces in the drawing").
Read-only and idempotent. Surfaces are made with `SURFACE FROM` through
`katana_run_commands`, or by `katana_gdal_run` with `output: {surface}`, and
renamed, restyled, shown, hidden and copied with the SURFACE words the
interpreter runs. `mcp_server::terrain_list_gives_the_sessions_surfaces_and_rasters`
pins it, the style and the shown flag with it, and the three undo steps
that made and changed the surface.

### T1: CONTOUR through katana_run_commands

No tool of its own: `CONTOUR` is a session line, so `katana_run_commands`
runs it exactly as the window's Terrain > Analysis > Contours does, and its
reply is the verb's records (`contours method= cell= levels= count= major=
minor= layer= smoothed=`, the scope's `areas used= skipped.open=`). What an
agent needs to choose a source is `katana_terrain_list`'s. A tool would only
restate the verb's options as a schema, and the plan gives CONTOUR none
(`docs/terrain.md`, "Contours").
`mcp_server::contours_of_a_surface_are_drawn_through_the_command_tool` pins it.

### T2: RASTER SHADE through katana_run_commands

The same: `RASTER SHADE` is a session line, and its reply carries the
`ramp` and `legend value= r= g= b=` records an agent needs to describe the
picture. The picture is a derived reference raster, which
`katana_terrain_list` then lists with `role: "derived"` and the line in
`derived_from`.
`mcp_server::a_shading_made_through_the_command_tool_is_listed_as_a_derived_raster` pins
it.

### T3: RASTER SLOPE and RASTER ASPECT through katana_run_commands

The same again: the lines run through `katana_run_commands`, and the reply's
`class name= from= to= unit= area= polygons=` records are the per-class area
report an agent reads; the areas are one undo step (`UNDO` takes them all).
The slope raster is listed by `katana_terrain_list` like any derived raster.
`mcp_server::slope_classes_made_through_the_command_tool_are_one_undo_step` pins it.

### T4: RASTER ZONAL, RASTER SAMPLE and DRAPE through katana_run_commands

No tool of their own, as the plan gives them none: the lines run through
`katana_run_commands`, and their replies are the records an agent reads -
`zone entity=<id> mean= count= ...` per zone, `sample at=x,y z=` (or
`ground=no`, never 0) per point, and the drape's `drape method= entities=
vertices= off=`. ZONAL and DRAPE change the drawing in place, one undo step
each. `mcp_server::statistics_by_area_through_the_command_tool_are_written_on_the_lot`
pins it.

### T5: RASTER VIEWSHED and LOS through katana_run_commands

The same: the lines run through `katana_run_commands`. The viewshed's
reply carries `observer at= visible_cells=` per observer and the summary's
`visible_cells=` and `area=`, and the viewshed itself is a derived raster
`katana_terrain_list` lists; LOS answers with one `sight visible= ...
clearance= blocked_at=` record.
`mcp_server::a_line_of_sight_through_the_command_tool_says_whether_the_target_is_seen`
pins it.

### Volumes through katana_run_commands

No tool of its own: `VOLUME` and `SURFACE DIFFERENCE` / `ENVELOPE` are
session lines (`docs/volumes.md`), so `katana_run_commands` runs them as the
window's Terrain > Volumes does, and the replies are the records an agent
reads - `volume method= cut= fill= net= area=` with the method's own keys,
`polygon index= ...` per polygon with EACH, `section station= ... mass=` per
section along an alignment. Along an alignment the total says whether the
curvature correction was made (`curvature=on|off`, the verb's `curvature=`) and,
when it was, how far it moved each total (`curvature.cut= curvature.fill=`, signed);
a section that ends a panel on a curve adds `radius= turn=left|right` and the same
two keys for that panel. A reach that sweeps one stretch's ground twice, across a
curve or beside another stretch, is an `InvalidArgument` error naming the stations.
A tool would restate the verbs' options as a
schema and add nothing the records do not carry. The surfaces to name are
`katana_terrain_list`'s.
`mcp_server::a_volume_between_two_surfaces_is_measured_through_the_command_tool` pins it.

### Surface edits through katana_run_commands

`SURFACE EDIT`, `MERGE`, `PASTE`, `CLIP` and `OFFSET` (`docs/surface_editing.md`)
are the interpreter's lines, so `katana_run_commands` runs them as the window's
Edit Surface tools and dialogs do, each one undo step, the reply a `surface
name= operation= triangles_before= ...` record. No tool of their own: what an
agent reads to choose and check a surface is `katana_terrain_list`'s, which
sees the edited surface.
`mcp_server::a_surface_edit_through_the_command_tool_is_what_the_terrain_list_reads` pins it.

### V5: katana_gis_query

| Tool | In | Out |
|---|---|---|
| `katana_gis_query` | `{sql, scope?, area?, layers?, only?, where?, dialect?}`: one SELECT; the scope `drawing` (the default), `selection`, `area` or `layers`, with the shared filter; `sqlite` (the default, Spatialite's `ST_` functions) or `ogrsql` | `{ok, line, columns, column_types, rows: [{column: value}], matched, used}` |

An agent's question of the drawing in one call - "the easement area per
owner" - answered as typed JSON (`crates/katana_app/src/geo/sql_mcp.rs`,
`docs/geoprocessing.md` "V5"). It builds the line a person would type,
`GIS SQL "<sql>" <scope> dialect=<d>`, runs it through the Session, and reads
the `column` and `row` records back: each cell is typed by its column's type
(`integer` and `real` as numbers, `boolean` as true or false), and a column a
row has no cell for is null. The tables are `points`, `lines` and `polygons`
with `katana_id`, `layer`, `style`, `colour`, `type` and every property; the
geometry column is `geometry`. Only a SELECT runs, and it changes nothing
(read-only hint). A double-quoted identifier is written as a
`[bracketed]` one, which SQLite reads alike and a command line can carry.
`gis_query_mcp::gis_query_returns_rows_as_json` and
`gis_query_mcp::a_statement_that_is_not_a_select_is_refused` (in `tests/geo`) pin it.

### I2: katana_formats

- **`katana_formats`** lists the formats this build of GDAL reads and
  writes, from its own registry (`docs/interop.md`, "Formats"): each
  driver's name - what EXPORT's and GDAL's format arguments take - its
  description, the kinds of data it holds, reads and writes, its extensions,
  whether it opens `/vsi` paths, its connection prefix and GDAL's page for
  it. `kind` (`raster` | `vector`), `capability` (`read` | `write`) and
  `filter` (words each of which the name, description or an extension
  holds) narrow the list. `driver` gives that one driver's open, creation
  and layer-creation options instead: each option's name, type, default,
  choices, bounds and description. Read-only, as `katana_gdal_catalogue` is.
- **The resource `katana://formats`** is `FORMATS JSON`: every format, the
  same objects the tool returns.

The tool and the resource are built from the verb's own chooser and records
(`crates/katana_app/src/geo/formats_verbs.rs`), so `FORMATS`, the tool and the
resource cannot come to differ. The text is the verb's records; the
structured content is `{gdal_version, formats: [...]}`, or the driver's
`{format, open_options, creation_options, layer_creation_options}`. An
unknown driver, or a `kind` or `capability` that is neither word, is
refused. `mcp_server::formats_returns_structured_drivers` pins it, and
`mcp_server::the_help_and_status_are_resources` counts it among the resources: six
with the GIS module and five without, each one more than before
`katana://road-model` was added, two more than before
`katana://surface-styles` was and three more than before
`katana://customisation` was.

### D1: katana_dataset_info

| In | Out |
|---|---|
| `{path, layer?, stats?, check?, json?}`: a file, a folder, a `/vsi` path or a URL | `{ok, line, records: [{record: "dataset" \| "raster" \| "band" \| "overview" \| "subdataset" \| "layer" \| "field" \| "pointcloud" \| "found" \| "check" \| "problem" \| "warning", ...fields}], gdal?}` |

- **It is the INFO line.** The tool builds `INFO "<path>" [LAYER <name>]
  [STATS] [CHECK]`, runs it through the Session and hands back its records as
  objects (`katana_app::geo::gis_records::records_json`): numbers as numbers, `yes`/`no` as booleans,
  `bounds` as `[x0, y0, x1, y1]` and any other comma list of numbers as an
  array (a scope's `area`, a grid's `cell` of `4,3`), an empty value as null
  - absent, not zero. A record's `record` is every word before its first
  `key=`: IFC's `ifc exported file=...` is `{"record": "ifc exported",
  "file": ...}`, where one word made it `ifc` with a field `exported file`
  (`gis_records::a_kind_is_every_word_before_the_first_key_and_a_number_list_is_an_array`,
  `mcp_server::an_ifc_exports_record_is_its_whole_kind_with_its_fields`). A list that is
  not all numbers (`stats=mean,min`) stays a string: its words are the
  verb's, and splitting some lists and not others on the kind of item would
  be a second rule.
- **`json: true` adds GDAL's own description** as `gdal`, from `INFO ...
  JSON`: `raster info`, `vector info` and, for a multidimensional format,
  `mdim info`, verbatim.
- **It reads, and writes nothing**: `stats` computes the bands' statistics
  without leaving an `.aux.xml` beside the file. Its hints are read-only and
  open-world, since a path may be a URL.

`mcp_server::dataset_info_returns_records_and_gdals_json` pins it; the records are
`docs/interop.md`'s ("Dataset information").

### D2: katana_references

| In | Out |
|---|---|
| `{action?: "list" \| "show" \| "hide" \| "remove" \| "info" \| "opacity" \| "color" \| "rename" \| "overviews" \| "restore", id?: integer \| string, value?: number \| string, confirm?}` | `{ok, line, records: [...], references: [{record: "reference", id, kind, name, visible, opacity?, color?, ...}], missing: [...]}` |

- **It is the REFS line** (`docs/interop.md`, "Reference layers"): built
  from the action, the layer's id or name and the value, run through the
  Session, its records handed back as objects - then `REFS JSON`, so every
  reply carries the layers as they are after it, each with the id the next
  call names it by.
- **Overviews need `confirm: true`**: they are written beside the raster's
  file. The tool refuses without it, and the verb refuses a line without
  CONFIRM.
- **`restore`** reads again the layers the project records, as opening it
  does; `missing` lists those whose files could not be read.

`mcp_server::references_acts_on_a_layer_by_id_or_name_and_lists_them_after` pins it.

### I3 and I4: katana_import and katana_export options

`katana_import` takes IMPORT's options (`docs/interop.md`, "Import
options") as arguments and builds the line a person would type, run through
the Session like any other; the structured reply's `commands` shows it.

| Argument | Word |
|---|---|
| `layers` [names] | `layers=a,b` |
| `where` | `where="..."` (OGR SQL WHERE, applied by the driver) |
| `sql`, `dialect` | `sql="SELECT ..."`, `dialect=ogrsql\|sqlite` |
| `scope` (selection, drawing, area, layers), `area` [x0, y0, x1, y1], `scope_layers`, `only`, `scope_where` [conditions] | the shared scope words; `area` alone is `AREA` |
| `clip` | `clip` |
| `fields` [names], `attributes: false` | `fields=a,b`, `attributes=no` |
| `target_layer`, `max_features` | `target=`, `max=` |
| `open_options` ["KEY=VALUE"] | `oo=KEY=VALUE` each, checked against the driver's list |
| `crs` (project, adopt), `source_crs` | `crs=`, `srs=` |
| `band`, `subdataset`, `max_pixels`, `name` | a raster's `band=`, `subdataset=`, `maxpixels=`, `name=` |
| `budget`, `classes`, `resolution`, `name` | a cloud's `budget=`, `class=`, `resolution=`, `name=` |
| `preview` | `PREVIEW`: the `import ... preview=yes features= of=` record, nothing imported |

- The scope's own conditions are `scope_where`, not `where`: `where` is the
  file's attribute filter, which the plan's contract named first.
- A value holding a double quote or a line break is refused: no line can
  carry one (in SQLite, write an identifier as `[name]`).
- The scope in JSON is read by the one reader, `katana_app::mcp::tools::scope_words_of`, which
  `katana_gdal_run` and `katana_gis_query` now share.

`mcp_server::import_takes_its_filter_scope_and_preview_arguments_as_the_words_a_person_types`
pins the lines and records.

`katana_export` takes EXPORT's scope and options (`docs/interop.md`,
"Export options") likewise:

| Argument | Word |
|---|---|
| `scope` (selection, drawing, area, layers), `area`, `layers`, `only`, `where` [conditions] | the shared scope words; none is the whole drawing |
| `layer_name` | `layername=` |
| `split_by_layer` | `split=layer` |
| `append` | `append` |
| `crs` (project, native, a code) | `crs=` |
| `creation_options`, `layer_creation_options` ["KEY=VALUE"] | `co=`, `lco=` each, checked against the driver's lists |
| `text` (points, skip) | `text=` |
| `curve`, `properties` | `curve=`, `properties=yes\|no` |
| `seed` (a .dgn's) | `seed=`: the MicroStation V7 design the .dgn is written on, its working units kept (`docs/dgn.md`); refused for any other file |
| `preview` | `PREVIEW`: the `export ... preview=yes entities=` record, nothing written |

Here `layers` and `where` are the scope's (katana_export has no file to
filter); `structuredContent.records[0]` is still the `exported` record, the
`scope` record after it.
`mcp_server::export_takes_the_shared_scope_and_its_options_as_the_words_a_person_types` pins
them.

## Updates

Katana updates itself from signed releases: a person asks in the window (Help
> Check for Updates) or with `katana_cli`, the files that changed are
downloaded, and a helper program swaps them in after the program has closed
and puts every one back if the new version does not start. The verbs are
`UPDATE CHECK`, `STATUS`, `DOWNLOAD CONFIRM`, `APPLY CONFIRM`, `SKIP`,
`BLOCKED CLEAR`, `SET AUTO` and `TOKEN STATUS | CLEAR`; their grammar, their
replies and what each front end may run are written once, in
`crates/katana_app/src/update_verbs.rs`, and `HELP UPDATE` prints them.

**An agent checks and reports, and nothing more.** `katana_mcp` has one tool
for all of it:

| Tool | Arguments | Structured content |
|---|---|---|
| `katana_check_update` | `{}` | `{check: {update, installed, latest?, files?, download_bytes?, notes_url?, information?, reason?, detail?, warnings?}, status: {installed, target, kind, staged, skipped, auto, last_check, token, last, warnings?}}` |

- **`check`** is `UPDATE CHECK`'s record: `update` is `available`, `current`,
  `unreachable` (the feed could not be read or did not verify: `reason` is the
  token - `offline`, `http_404`, `bad_signature` ... - and `detail` the
  failure's own sentence) or `unsupported` (this copy cannot update:
  `development_tree`, `disabled_build`, `no_network`, `install_record`).
  `UPDATE CHECK`'s fifth answer, `blocked` - this very release was installed
  here before, did not start and was put back - is never given by this tool:
  the list of such releases is kept per user, and the tool reads nothing per
  user ("It keeps nothing per user", below). `files` is
  `"<changed>/<total>"` and `download_bytes` a number, both only for
  `available`, where the installed files were hashed to say what would be
  fetched; `information` is `old` when the release's own expiry has passed.
- **`status`** is `UPDATE STATUS`'s record: the installed version, the
  `target` the copy was packaged for (`none` for a development copy), `kind`
  (`installer`, `archive` or `development`), and `staged`, `skipped`, `auto`,
  `last_check`, `token` (`present` or `absent`, never the token) and `last`.
  A copy whose own install record does not read has no word in `kind`: the
  record says `target=none kind=development` and `warnings` says that the
  record could not be read, and why; its `check` is
  `update=unsupported reason=install_record`.
- The text is the two records as the command line prints them, one a line. A
  value in the object is the record's own text, a number where it is one.
  `isError` is for a line that could not be run at all: a feed that cannot be
  read is an answer.

What is decided here, and why:

- **Read-only, and it says it reaches the network.** Its hints are read-only
  and open-world. It asks the release feed for two small files (a signature
  and a manifest) and sends nothing of the drawing: the program's version and
  platform are its user agent. A development copy - every build tree - asks
  nobody: it has no release to compare with, and answers
  `update=unsupported reason=development_tree`
  (`mcp_server::the_update_tool_answers_with_the_check_and_status_records_of_this_copy`).
- **One thing more is sent in one case, and the tool's description says so.**
  When the environment variable `KATANA_UPDATE_TOKEN` of the server's run
  holds an access token and the public address answers that there is no such
  release - what a private release repository answers - the check asks
  `api.github.com` instead and sends the token there, and to no other host
  (`crates/katana_update/src/feed.rs`, "the private-repository route"). A
  client is told this in the description before it lets the tool run; without
  the variable no token exists for this surface and nothing but the user
  agent is sent.
- **It keeps nothing per user.** The surface `UpdateSurface::Mcp` is given no
  update state folder and no credential store but the environment variable
  `KATANA_UPDATE_TOKEN` of its own run. So the check is not recorded, and
  `staged`, `skipped`, `auto`, `last_check` and `last` are what a copy with
  nothing kept says (`none`, `none`, `on`, `never`, `none`). What a person
  decided about a release is not applied either: a version they skipped in
  the window is still reported `available` here, and so is a release that
  was installed on this machine, did not start and was put back. The window
  and `katana_cli` answer `update=blocked` for that one and offer it no
  more until `UPDATE BLOCKED CLEAR`; that answer, and the sentence that
  names the line, never reach an agent. So `available` from this tool means
  that the feed holds a release above this copy, not that the window will
  offer it to this person, and an agent that reports it should say so
  (`update_verbs::katana_mcps_surface_reports_a_release_this_person_set_aside_as_available`).
  The same call answers the same on every machine, which is what "read-only"
  has to mean for a server a client starts unattended
  (`update_verbs::katana_mcps_surface_checks_and_reports_and_is_refused_everything_else`,
  `update_verbs::the_check_update_tool_gives_the_two_records_as_text_and_as_objects`).
  What the copy *is* is another matter and is read for every surface: on
  Windows `kind` is `installer` when the folder the per-user installer
  recorded - a registry value of that user - is this copy's folder, and
  `archive` otherwise. That is the install's record of itself, read and never
  written; nothing a person chose is read with it.
- **An agent never downloads and never applies.** Applying replaces the
  programs of the install, `katana_mcp` among them, and the client that
  started this server holds it open: the swap would wait for it and give up,
  or the agent would be replacing the program it is speaking through. So
  those are a person's lines, in the window or in `katana_cli`, and the
  verbs refuse every line but `CHECK` and `STATUS` for this surface, naming
  the tool and who does run the line.
- **`UPDATE` lines are refused in the tools that run lines** -
  `katana_run_commands` and `katana_run_script` - whatever the line, `UPDATE
  CHECK` and `UPDATE STATUS` included, with `Unsupported: UPDATE lines are
  not run by katana_mcp` and the tool's name, as the window's own verbs are
  refused by name. The server marks its session as an agent's when it is
  made (`Session::set_update_surface`), so no line reaches the verbs from here
  (`mcp_server::an_update_line_is_refused_in_every_tool_that_runs_lines_naming_the_update_tool`).
  Rejected: letting the two read-only lines through. `katana_run_commands`
  tells its client that it reaches no network (its open-world hint is false),
  and a client that trusts the hint lets it run unattended; one line that
  asked a server would make the hint false for every call. A tool of its own
  carries its own hint
  (`mcp_server::the_update_tool_is_listed_read_only_and_open_world_and_the_tools_that_run_lines_are_not`).
  `HELP UPDATE` is a `HELP` line and is answered like any other.
- **An interrupted update is put back before the server reads anything.**
  The first thing `katana_mcp`'s `main()` does, as `katana_cli`'s does, is
  `recover_interrupted_update` (`crates/katana_app/src/session.rs`): when an update of
  the install was cut short - a crash, a power cut - the install is put back
  before a file of it is read (`crates/katana_update/src/recover.rs`). With
  nothing interrupted, which is every start but that one, it is the listing
  of one folder, and nothing at all in a build tree. What it has to say goes
  to stderr, the server's log, never to the protocol's stream.

`katana_cli` runs every line, and its tests are of a build tree
(`tests/cli/update_cli.cmake`): `UPDATE STATUS` says `kind=development`
(`cli.update_status_in_a_build_tree_says_the_copy_is_a_development_one`),
`UPDATE CHECK` says `update=unsupported` without asking any server
(`cli.update_check_in_a_build_tree_is_unsupported_and_asks_no_server`), a
`DOWNLOAD` or an `APPLY` without its `CONFIRM` is refused saying what the
line with it does
(`cli.update_download_without_confirm_is_refused_saying_what_confirm_does`),
and `UPDATE APPLY CONFIRM` must be the last line of a run - the run ends,
the session with it, and only then is the helper started, which starts
nothing again afterwards
(`cli.update_apply_confirm_that_is_not_the_last_line_is_refused`,
`cli.update_apply_confirm_followed_only_by_notes_and_a_quit_is_the_last_line`).
Which line that is, is read with the verbs' own splitter
(`update_verbs::the_last_line_rule_reads_a_line_as_the_verbs_do`). Typed or piped on
standard input, where the next line cannot be looked at without waiting for
it, the session ends with the line and `katana_cli` says on stderr that
nothing after it is run. `UPDATE BLOCKED CLEAR` is tested in the real program
too (`tests/cli/update_blocked.cmake`): against a state file written by
hand with two releases blocked, it prints `blocked=none`, the file is read
back with an empty list, and the version skipped, the switch and the time of
the last check are as they were
(`cli.update_blocked_clear_says_none_and_keeps_the_other_settings`,
`cli.update_blocked_clear_left_the_state_file_with_an_empty_list`); with
another word after `BLOCKED`, or none, the line is refused saying the one
line there is
(`cli.update_blocked_without_clear_is_refused_saying_the_one_line_there_is`).
Those runs keep their state in a folder of the build tree
(`KATANA_UPDATE_STATE_DIR`), never in the per-user one.

The verbs themselves are run for real over a fake feed, a scratch install
and the signed fixtures of the release tools in
`crates/katana_app/tests/session/update_verbs.rs`. A build tree is never updated, so what
`katana_cli` does with an installed copy is tested there too, through the
session it runs: `Session::set_update_context_source` hands the session the
scratch install where it would read the running program's
(`update_verbs::katana_clis_session_prints_a_downloads_progress_once_and_keeps_the_prepared_apply_to_be_taken`:
each progress line printed once, the request handed over once, this process
as the one the helper waits for, nothing to start again). A prepared apply
that is not launched - a later one took its place, the session ended without
its front end taking it, or the helper could not be started - has the
helper's copy listed for the sweep the next start makes, so it does not stay
behind (`abandon_apply`,
`update_verbs::a_session_gives_up_a_prepared_apply_that_a_later_one_replaces_or_that_nobody_took`).

Two refusals of `UPDATE APPLY CONFIRM` have a way out that the refusal names,
and both are tested there:

- **A release that was put back here is not applied again until a person says
  so.** One start that was too slow for the health check is enough to block a
  release that is sound, so the block is not for good: `UPDATE BLOCKED CLEAR`
  (in the window, Settings > Updates) empties the list, the next `UPDATE
  CHECK` offers the release again, and `UPDATE APPLY CONFIRM` hands back the
  request for the release that was already downloaded
  (`update_verbs::blocked_clear_empties_the_list_and_the_next_check_offers_the_release_again`,
  `update_verbs::after_blocked_clear_apply_confirm_returns_the_request_for_the_release_that_was_put_back`).
  It clears the whole list and takes no sequence: the feed offers one
  release, the newest, so there is no second one to choose. Nothing clears
  the list by itself: a release that does not start on this machine is not
  tried again with nobody having asked. The line is refused for a headless
  window and for `katana_mcp` as `UPDATE SKIP` is: it changes what one user
  keeps.
- **A Katana that was started as administrator installs no update.** The
  helper runs from a copy in the per-user update folder, which the same
  person's ordinary programs can write; started from a process that holds the
  elevated half of a split token it would run with administrator rights from
  there. So the line is refused, `reason=elevated`, before that copy is made,
  and the release stays downloaded for Katana started the ordinary way
  (`update_verbs::apply_is_refused_in_a_katana_started_as_administrator_before_any_helper_is_copied`).
  A machine with that protection turned off, and the built-in administrator
  account, have one token and no unelevated half to interfere, and are not
  refused (`crates/katana_update/src/process.rs`, `process_is_elevated`). It is
  the last of the line's own refusals, so a build tree says
  `reason=development_tree` from an administrator's prompt as from any other
  (`update_verbs::the_other_refusals_of_apply_are_said_before_the_one_for_an_administrators_session`),
  and `UPDATE DOWNLOAD CONFIRM` is not refused
  (`update_verbs::a_katana_started_as_administrator_still_checks_and_downloads`).

## What the server adds to the command line

Three rules that a typed command does not have, because a model is not a person
watching the window:

* **Unsaved work is not discarded silently.** `NEW` and `OPEN` - through their
  tools or typed in a batch - are refused while the drawing has unsaved changes,
  unless the call says `discard_unsaved_changes: true`. The refusal names the
  way out: save first, or say so.
* **One line is one command.** A command with a line break in it is refused
  rather than run as two, and a path with a double quote in it is refused
  rather than cut short at the quote (the interpreter's quoted words have no
  escape).
* **`QUIT` is not a command here.** The client ends the session by closing it;
  a `QUIT` in a batch is reported and skipped.
* **The window's own verbs are refused by name.** `PLOT`, `PLOTSHEETS`,
  `SNAPSHOT`, `ONLINE`, `SCRIPT`, `GRID` and `EXAGGERATION` run only in the
  desktop window (its painter is the window's canvas; its online workbench keeps the
  provider keys; a script is `katana_run_script`'s here; the grid and the
  exaggeration are how its views draw), and so do `VIEWS` and `ZOOM`, which
  act on its views (`docs/cad.md`, "The window's views: VIEWS and ZOOM").
  The exception is `VIEWS SCALE`: it edits the saved assignments by explicit
  view id, as described above, and creates no live view. For the other operations,
  the interpreter refuses those two itself, having no views here, as it
  refuses `ROADMODEL SHOW`, the one word of the road model's verb that is the
  window's (it switches whether the window's views draw the model;
  `docs/road_design.md`, "In the window"). The
  session answers each with `Unsupported: <VERB> is the desktop window's` and
  where to run it instead - in `katana_cli` too - where it once said "unknown
  command", which a model cannot tell from a typo (`GRID` and `EXAGGERATION`
  did until 2026-09-30); `katana_run_commands`' description says so as well
  (`mcp_server::the_windows_own_verbs_are_refused_saying_where_they_run`, a `cli.` test
  for each verb in `tests/cli/CMakeLists.txt`, and
  `cli.a_window_verb_in_a_batch_fails_it`). An agent that needs linked views
  drives the window with `katana --command "VIEWS LINK 1,2"`
  (`docs/headless.md`).

* **`UPDATE` lines are refused by name too**, naming `katana_check_update`:
  an agent asks whether a newer Katana exists through that tool, and
  downloads and installs nothing ("Updates", above).

IFC 4.3 is reached as the window's IFC dialogs reach it, by lines: `EXPORT
<file.ifc> ... PREVIEW` for the class each object would become, `EXPORT`,
`INFO` and `IMPORT` with every choice the dialogs offer, and `IFC RULES` for a
project's rules to start from (`docs/ifc.md`, "Using it"). Their replies are
`key=value` records ("Replies" there), which an agent reads as it reads any
other verb's (`mcp_server::an_agent_previews_exports_describes_and_imports_ifc_by_the_dialogs_lines`).
The road model - corridors and road objects as `IfcRoad`, its parts and their
elements - goes out with the drawing, and `NOROADMODEL` leaves it out, as the
export dialog's "Road model" box does; a reply that carried one has a `road
elements= skipped= roads= parts=` record, and what the model could not build
is among its warnings (`docs/ifc.md`, "Road model";
`mcp_server::an_agent_leaves_the_road_model_out_of_an_ifc_export_by_its_word`, which
previews a corridor both ways). No tool of
its own: the line is the whole of it, and the road model's own data is the
road verbs' to report.

Nothing is written to disk until a `SAVE`. Opening a project can back it up or
migrate it in place (`docs/headless.md`), so point Claude at a copy of a
project that matters.

## How it is built

* `crates/katana_app/src/session.rs` - the session both front ends share: the
  Document, its `CommandInterpreter`, and the verbs above `katana_cad`
  (`IMPORT`, `EXPORT`, `INFO <file>`, `REFS`, `COPC` and the
  geoprocessing verbs through the executor in `crates/katana_app/src/geo/`, the one
  the window runs; `SURVEY`; the DXF `IMPORT` and `EXPORT` of
  `dxf_verbs.rs`). When it starts it builds the customisation's
  host and starts the Document with it.
  `CODE` was here until 2026-09-26 and is the interpreter's now, with `CODE
  LIST` and `CODE CHECK` (once a verb of their own, `MAPFILE`), so the window
  has them too (`docs/cad.md`); `CUSTOMISE` was here, with a parser and a
  loader of its own, until 2026-10-06, and is the interpreter's family now
  (`docs/customisation.md`, "The verbs"). It was
  `katana_cli`'s `main.rs`; `crates/katana_app/src/bin/katana_cli/main.rs` is now only the command
  line's argument handling.
* `crates/katana_app/src/mcp/server.rs` - `Server::handle`: one JSON-RPC message in,
  its reply out, and the tools. It has no I/O of its own, which is what lets
  `crates/katana_app/tests/mcp/mcp_server.rs` drive it message by message.
* `crates/katana_app/src/mcp/customisation.rs` - `katana_customisation`, built from
  the helpers of `crates/katana_app/src/mcp/tools.rs` as the geoprocessing tools
  are.
* `crates/katana_app/src/update_verbs.rs` - the `UPDATE` verbs, over the update
  engine (`crates/katana_update/src/`): one function runs a line for the context
  it is handed, so `katana_cli`, the window and `katana_check_update` run the
  same code, and the tests run it on a fake feed. `server.rs` builds the
  tool's reply from the two records (`check_update_reply`, declared in
  `crates/katana_app/src/mcp/tools.rs`).
* `crates/katana_app/src/bin/katana_mcp/main.rs` - the process: the stdio transport
  (newline-delimited JSON-RPC 2.0) and `--project`; before either, an
  interrupted update of the install is put back ("Updates", above).

**stdout belongs to the protocol.** A single stray line on it - a warning a
verb prints, a library's `printf` - and the client reads a message that is not
JSON and drops the connection. So each command runs with its output and its errors captured into the
reply, and, below that, `main.rs` duplicates standard output for the protocol (a copy a program the server starts does not inherit) and points descriptor 1 itself at stderr
before the session is created: whatever else writes to "stdout" lands in the
client's log of the server. The test
`mcp_server::nothing_a_command_prints_leaks_onto_the_real_streams` pins the first half.

**Protocol.** The server speaks MCP 2025-06-18 and agrees to 2025-03-26 or
2024-11-05 when a client asks for one (`LATEST_PROTOCOL_VERSION`); structured
content is sent only from 2025-06-18, where it was introduced. It answers
`initialize` and `ping`, the tool methods (list and call), the resource
methods (list, read and the empty templates list) and the empty prompt list,
answers a
JSON-RPC batch member by member, never answers a notification, and replies to
anything else with the JSON-RPC error the specification names.

## Not done yet

* **The update tool does not say what the person keeps.** It reads no
  per-user setting, so it cannot tell an agent that a version was skipped,
  that a release is already downloaded, or how the last update ended; the
  window and `katana_cli` say those (`UPDATE STATUS`). Reading them would
  make the tool's answer depend on whose machine the server runs on, and
  nothing an agent may do follows from them while it neither downloads nor
  applies.
* **`UPDATE CHECK` does not say that the install folder cannot be written.**
  A copy unpacked where its user may not write is offered a release like any
  other; the helper refuses at the swap (`last=refused:root_not_writable` in
  `UPDATE STATUS` afterwards), after the download. Asking the file system
  beforehand, without writing into the install, is not written.
* **`katana_cli`'s start of the helper has no test.** Everything up to the
  prepared request is tested through the session
  (`crates/katana_app/tests/session/update_verbs.rs`); the few lines of `main()` after the
  session has ended - `katana_update::apply::launch_apply`, and the note on stderr when the
  line was typed or piped - run only in an installed copy, and the shipped
  programs cannot be given the test keys an installed copy in a test would
  need (`crates/katana_update/src/trust.rs`).
* **Two programs that change the update settings at the same instant can
  lose one change.** A setting is changed by reading the state file and
  writing it back, and `UPDATE CHECK` records its time the same way, into
  the state as it is at the moment of writing - so nothing kept during the
  seconds it spends hashing the installed files is undone. Between that
  reading and the writing there are still some microseconds in which another
  program's change is lost. Closing them needs a lock on the state file,
  which the engine does not have; and no test holds the two programs at that
  point, so the rule is kept by the code's shape and not by a test.
* **The window is not driven.** The server runs its own session on project
  files; it does not reach into a running `katana` window. To see the result,
  save and open the project in the window. A bridge into the window (the same
  server behind a local socket, acting on `MainWindow`'s document) is the
  natural next step.
* **No pictures, no plots, no online data.** A tool that plots the drawing
  with the window's headless `--plot` or `--screenshot` (`docs/headless.md`)
  and returns the image would let Claude check its own work by eye; `PLOT`,
  `PLOTSHEETS` and `SNAPSHOT` need a painter the session has not got (the window's canvas),
  and `ONLINE` the window's key store and job runner. Moving the online verbs
  behind a service the session can call, and giving the server a plot and a
  picture tool that run the window headless, is the work that closes this.
  `SNAPSHOT` covers the plan and 3D views; the whole window, which
  `--screenshot` grabs, has no verb.
* **Only what the command line has.** Terrain surfaces, corridors, grading
  and sections exist in `katana_cad` but have no command-line verbs yet, so
  no tools either; each verb added to the interpreter or the session
  reaches Claude with no change here. The sheets have their verbs
  (`docs/plotting.md`, "Sheets on the command line"), so an agent lays out,
  saves, loads and appends sheet sets through `katana_run_commands` with the
  lines the Sheets editor's dialogs and Sheet Set menu run - a set of several
  series too: north-up tiles along an alignment in a series
  (`GENERATE along series=utilities hidden=drainage`) and each series'
  overview before it (`GENERATE overview series=utilities`), whose reply
  gives the round scale its key plan comes to (`docs/plotting.md`, "Series
  and their overviews").
