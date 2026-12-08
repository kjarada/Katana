# Road objects: what stands beside and crosses a road

The furniture and the structures of a road - safety barriers, guide posts,
signs, light poles, culverts, retaining and noise walls, fences and line
markings - placed along an alignment, along a line in the drawing or at
points, and made into closed 3D solids the views, the quantities and the IFC
export read. Horizontal BIM, as the owner asked on 2026-10-15 ("im only
interested in horizontal bim like roads etc, not intrested in buildings"):
nothing here is a building.

The code is `crates/katana_cad/src/road/road_objects.rs` (the kinds, the
definition, how each is made), `crates/katana_cad/src/road/road_object_mesh.rs`
(the solids), `crates/katana_cad/src/road/road_object_verbs.rs` (the `ROADOBJECT`
verbs), `crates/katana_cad/src/road/road_object_scope.rs` (the scope and filter
they take) and `crates/katana_cad/src/road/road_object_store.rs` (the Document's
members); the window's side is `crates/katana_window/src/bim/`. The road templates and
corridors beside them are `road_design.md`'s; both are made into the one
`katana_cad::bim::BimModel` (`crates/katana_cad/src/bim/bim_object.rs`), corridors first.

## A definition, made every time

An object is a DEFINITION: its kind, where it is placed, and the parameters a
person gave. The drawing keeps that, and nothing else: the solids are made
from it every time they are asked for (`katana_cad::road::road_objects::build_road_object`, and
`katana_cad::bim::bim_object::placed_objects` for every object of the drawing), from the alignment, its
design profile and the drawing's surfaces as they are now. Move a PI and the
barrier along it moves; lower the profile and the sign comes down with it.

*Rejected: keeping the meshes.* A stored mesh disagrees with its alignment the
moment the alignment is edited, and a 10 km barrier is a few hundred
kilobytes of triangles in every save. The definition is a few hundred bytes,
and making it again costs well under a millisecond for an ordinary object;
the road model's cache (`katana_cad::bim::bim_object::bim_model`, `road_design.md`) keeps the model it
made while what the objects are made from - their key, the alignments, the
surfaces they name - is unchanged: a line drawn, a template edit or a surface
no object names does not make them again.

What cannot be made is never drawn at a guessed level. `ROADOBJECT ADD`,
`SET` and `COPY` make the object before they commit it and refuse what does
not make, naming why; an object that stops making later - its alignment
shortened or deleted, its surface removed - is left out of the model and its
problem listed (`BimModel::problems`, `ROADOBJECT PROBLEMS`, `katana_road_objects`).

## The kinds

| Kind (`ROADOBJECT ADD`) | Takes its placement | IFC 4.3 | Quantities |
|---|---|---|---|
| `barrier` - W-beam, thrie-beam, F-shape, single slope, wire rope | along it | `IfcRailing` GUARDRAIL | Length, Height, Count (posts), GrossVolume (concrete) |
| `guidepost` | at points of it | `IfcSign` MARKER | Count, Height |
| `sign` - rectangle, diamond, circle, octagon, triangle; one post or two | at points of it | `IfcSign` PICTORAL | Count, Height, GrossArea (the plate) |
| `light` - pole, arm and lantern | at points of it | `IfcMember` POST, and `IfcLightFixture` POINTSOURCE for the lantern | Count (the pole's; the lantern says 1 of its own), Height |
| `culvert` - pipe or box, cells, headwalls | across it | `IfcPipeSegment` CULVERT; headwalls `IfcWall` RETAININGWALL | Length, Count (cells), GrossVolume; headwalls Width, GrossVolume |
| `wall` - retaining or noise | along it | `IfcWall` RETAININGWALL, or USERDEFINED with ObjectType NOISEBARRIER; a footing `IfcFooting` STRIP_FOOTING | Length, Height, GrossArea (the face), GrossVolume; footing Length, Width, Depth, GrossVolume |
| `fence` - posts and wires | along it | `IfcRailing` FENCE | Length, Height, Count (posts) |
| `marking` - edge, centre, lane, continuity, solid | along it | `IfcSurfaceFeature` LINEMARKING | Length (marked), GrossArea, Count (marks) |

**Totals** (an object's record, `QUANTITIES`' `total kind=`, the manager's
column: `katana_cad::road::road_objects::total_quantities`) sum the volumes, a height, width or depth
the largest, and take a Length, a Count and a GrossArea from the object itself
and not from what stands under it or hangs from it - a wall's footing
(`IfcFooting`) and a light pole's luminaire (`IfcLightFixture`). Each of those
says its own Length or Count, as IFC reads them off the element, but they
measure the same run and the same pole again: a 50 m wall is 50 m long
whatever its footing, its concrete the stem's 25 m3 and the footing's 24
together, and three poles are three, not six.

`ROADOBJECT KINDS <kind>` lists every parameter of a kind with its unit, range
and default; the dialog's pages are built from the same table
(`katana_cad::road::road_objects::parameters_of`), so a parameter added there appears on every
surface at once.

### Where the defaults come from

Every default is a published or a typical value, named in the code beside it
(`crates/katana_cad/src/road/road_objects.rs`) and said by `ROADOBJECT KINDS
<kind>`'s `source=`:

- **Barriers.** The beam rails of AASHTO M 180: a W-beam 311 mm and a
  thrie-beam 508 mm edge to edge, both 83 mm deep, drawn as plain boxes of
  that size (the corrugation left out). Tops of rail 787 mm (31 in, the
  MASH-tested Midwest Guardrail System) and 864 mm; posts 150 x 100 mm
  (W6x9) at 1.905 m (6 ft 3 in). The F-shape (AASHTO Roadside Design Guide,
  FHWA): a 76 mm reveal, the face at 55 degrees from the horizontal to
  254 mm, then 84 degrees to the top at 813 mm, on a 610 mm base - its top
  width follows from those. The single slope: 1067 mm (42 in) on a 610 mm
  base with a 203 mm top, faces 10.8 degrees from the vertical. Wire rope:
  four 19 mm ropes 100 mm apart below a top rope at 0.80 m, posts every 3 m:
  typical of the proprietary systems, whose own drawings govern.
- **Guide posts.** As AS 1742.2 sets them out; 1.0 m above the ground and
  100 mm square is typical.
- **Signs.** The plate's lower edge 1.5 m above the ground: the rural minimum
  of the MUTCD (2009), section 2A.18 (5 ft; 7 ft, 2.1 m, where there are
  pedestrians). A 900 x 600 mm plate on a 75 mm post, 3 mm thick: typical.
- **Light poles.** A 10 m mounting height and a 1.5 m outreach, typical of
  road lighting to AS/NZS 1158; the arm 80 mm square, the lantern
  600 x 300 x 150 mm.
- **Culverts.** A 900 mm reinforced concrete pipe with a 100 mm wall,
  typical of the AS/NZS 4058 sizes, a box's wall 150 mm; 600 mm of cover, a
  typical minimum under a pavement (AS/NZS 3725 governs the loads);
  headwalls 250 mm thick, 300 mm beyond the barrels each side and above.
- **Walls.** A 2.0 m retaining wall with a 250 mm stem on a 1.2 x 0.4 m strip
  footing; a 4.0 m noise wall of 200 mm panels, with no footing: typical,
  the structural design governs.
- **Fences.** 1.2 m posts 100 mm square every 3 m with three wires - drawn
  20 mm thick so they show at the distance a road is looked at from.
- **Line marking.** AS 1742.2's longitudinal lines: an edge line 150 mm;
  dividing and lane lines 100 mm, broken 3 m line and 9 m gap; continuity
  lines 150 mm, 1 m and 3 m; 3 mm of thermoplastic.

The job's own standard drawings govern every one of these; each is a
parameter a person sets.

## Placing

- `ALIGNMENT <name> station=<s> [to=<s>] [offset=<o>] [spacing=<m>]` - a
  linear kind runs from `station` to `to`; a point kind stands at `station`,
  or every `spacing` from `station` to `to` (only at whole spacings: a run of
  guide posts gets no extra post at its end, where a barrier gets an end
  post); a culvert crosses at `station`. `offset` is left of the centreline
  positive, looking along increasing station.
- `ALONG #<id> ...` or `ALONG FROM <scope> [WHERE ...]` - one object along
  each line the ids or the shared scope (`docs/cad.md`, "Scope and filter")
  take: a line, a polyline (a closed one all the way round), a curve polyline
  or an arc, chorded within the drawing's tolerance. What the scope takes
  that is not a line is counted (`skipped=`, `skippedtypes=`), and a scope
  that takes nothing is reported, not refused. A line named twice
  (`ALONG #1 #1`) is refused: one object is made along each line.
- `AT x,y[,z] ...` or `AT FROM <scope>` - a point kind at each point; a
  linear kind runs through the points in order; a culvert from the first
  (its inlet) to the second (its outlet).

**A closed line has one object at each corner.** A closed polyline is stored
with its first vertex again at the end so that a fence goes all the way
round, and a point kind placed along it without `spacing=` stands once at
each corner - not a second time where it closes, on the first. With
`spacing=` the same: where the spacing divides the whole line, the last
distance is the start again and is not stood on (40 m round, every 20 m,
makes 2 poles, at 0 and 20). A vertex that repeats the one before it (a node
edited twice) is that corner again, not another, and a line drawn out and
back to its start is closed in this sense. A point kind along a line faces
along the segment it starts; between corners that differ, so never along
nothing.

**Keys that apply to nothing are refused, not echoed.** `spacing=` is for the
point kinds along an alignment or a line - a barrier's and a fence's posts
have `postspacing=`, and at points one object stands at each point;
`crossfall=` carries the design profile out to the offset, so it is for an
object that stands on the profile (an object on a surface, or on the heights
of a line, has none to carry). A run is at most 10,000 posts, signs, poles or
marks, and a broken line's dash at least a millimetre (the least a sweep
keeps): a spacing typed as 0.001 for 0.1 would otherwise ask for a hundred
times the memory, which a million posts already took (2.3 GB, 5.7 s) to
make. A longer run is placed in lengths.

### Heights

An object stands on the ground of its placement, raised by `dz=`:

- **profile** (the default along an alignment): the design profile's level at
  the station, carried out to the offset at `crossfall=` percent - the level
  at `|offset|` is the centreline's plus `|offset| x crossfall / 100`, so a
  negative crossfall falls away from the centreline;
- **surface** (the default once `surface=` names one): the named surface of
  the drawing under each point; a linear object's line is sampled every
  metre so it follows the ground;
- **line** (the default along lines and at points): the heights the line or
  the points carry (`katana_entity::entity::heights_of`). A point with none is refused - a
  height of zero would be a guess - and the reply says to give `surface=`. An
  arc keeps a height at each end (two in `elevations`, or the one `elevation`
  both share) and rises evenly by its sweep between them, as section
  annotation reads it; each chord of it takes its fraction of the rise.

Along an alignment a linear object is sampled every metre between its key
stations and at each of them: a section swept along a 50 m radius curve so is
within 1^2 / (8 x 50) = 2.5 mm of the true offset curve.

A **culvert** is the exception to "stands on": its barrel is set by its
inverts. `invert=` and `invert2=` give them; without them each end's invert
is its ground less `cover=` less the barrel's height above its invert. Its
ends along an alignment are `length=` apart, centred on the station, square
to the alignment turned `skew=` degrees counter-clockwise, the inlet on the
right; on a straight their stations and offsets are exact, on a curve the end
is taken in the station's frame. An end's station matters to the profile
alone: on a surface a skewed end that falls before the alignment's start or
past its end stands on the surface under it, and on the profile it is refused
naming that station. Along a line or between points with
`heights=line`, the line's heights ARE the inverts, as a drainage line is
drawn at its invert.

## How an object is made

The solids (`crates/katana_cad/src/road/road_object_mesh.rs`) are closed and
outward-oriented - every edge used by two triangles, once each way
(`katana_cad::road::road_object_mesh::is_closed_mesh`) - so the IFC export writes each as a closed face
set and a volume is the divergence theorem over the triangles
(`katana_geometry::mesh::mesh_volume`, summed about the first vertex so a solid at map
coordinates keeps its digits). The winding is for the export and the volume,
not the display: the 3D view draws both faces of every triangle (it never
culls: `RenderOptions::backface_cull` is off, because a surface is
looked at from below too, and the GPU pipelines set no cull mode). A solid
that comes out with no faces, or open, is refused by the verb that places it
and listed as a problem if it appears later. The two refusals are functions of
plain data - `katana_cad::road::road_objects::shape_problem` (no part at all, or a part with no faces:
what `build_road_object` lists) and `katana_cad::road::road_objects::check_built` (a problem the model
was left with, or a part that is not closed: what every edit checks before it
stores) - because no maker gives either input any more, and a guard that no
input reaches was once disabled without a test failing; the tests hand each the
empty part and the open mesh.

- **A sweep**: a cross-section in (u across, left positive; v up) swept along
  the path. The section stays VERTICAL - a barrier stands plumb on a grade,
  it does not lean with it - and is mitred at a bend, so it keeps its width
  round a corner. Rails, concrete barriers, walls, footings, wires and line
  marks are sweeps.
  - **Past the mitre limit the joint is bevelled.** A mitre is cut at four
    times the half-width (SVG's and PostScript's miter limit), where a
    hairpin's would run to infinity, which is a turn of more than about 151
    degrees. Past it the joint is two rings, square to the leg that arrives
    and to the leg that leaves, joined side to side: each leg keeps its full
    width right up to the joint. *Rejected: shortening the mitre* (what the
    limit first did), which narrowed the section at the joint to 0.695 of its
    width at 160 degrees and let the leg taper to it - a wrong volume the
    whole length of a leg, not at the corner. The volume of a section
    symmetric about its line is still its area times the line's length, to
    the digit (the two lobes of the joint, one each side of the line, are
    equal and opposite); one that lies to a side differs from a mitre's by
    t² h (tan(θ/2) - sin θ / 2) at the joint and nowhere else, for a section
    reaching t to that side, h tall, at a turn of θ.
  - **A closed path is swept as a loop.** A path that returns to its first
    point, at the same level, has no ends: the last ring joins the first and
    the start corner is mitred like the others. Two square end faces there
    left a notch outside the corner and an overlap inside it, or - closed
    midway along a side - two coincident caps. A path that returns to its
    start at another level (a spiral's turn) has two ends, as it always had.
- **A hollow sweep**: the ring between two loops of the same corners - a pipe
  of 24 facets (a facet of a 900 mm pipe is 3.9 mm inside the circle at
  most), a box's barrel; joined as a sweep is.
- **An extrusion**: a polygon in a plane pushed along its normal - a sign's
  plate - and its special case, a vertical prism: posts, poles, guide posts,
  headwalls, lanterns.

Several closed shells may make one object (a barrier's posts and its rail;
the cells of a box culvert side by side, with no gap): the mesh is still
closed, and the IFC export judges closure on the mesh's own indices
(`docs/ifc.md`, "The body"), so shells that touch at a shared position stay one
closed face set.

**One ear clipper.** A cap, and a sign's plate, is cut by the shared
`katana_geometry::polygon::triangulate` (`crates/katana_geometry/src/polygon.rs`) in its `CollinearVertices::Keep`
mode, which uses every corner and makes every edge of the polygon an edge of a
triangle, so a cap meets the quads of the sides at each corner they use, even a
corner of no turn, and the solid closes. The default mode drops such a corner
when it meets it; a cap cut that way would leave a T-junction where the side
quads still use the corner, which is why this code first had an ear clipper of
its own (`triangulatePolygon` in `road_object_mesh.rs`). The review called that a second
clipper that would drift from the first, and it is gone: the mode was added to
the shared one. *Rejected: the default mode as it was*, which leaves the solid
open, and *rejected: keeping the private clipper with a note*, which decided a
straight corner by an exact zero where the shared one uses the angular
tolerance of `katana_math::numerics::tolerance`, and answered a polygon it could not fill with an
empty list where the shared one says why. The road code still adds nothing for
such a polygon, and the object is listed as one that could not be made into a
solid (above). A corner of no turn is cut as a triangle of no area only when no
ear with area is left, so the triangles that carry area are the ones the default
would cut; `counter_clockwise` takes the orientation from `Polyline2::signed_area`
rather than from a copy of it.

**Which way.** A barrier's rail is on the face towards its traffic:
`side=left|right`, or by default towards the centreline along an alignment
and the right of a line. A sign faces back along its placement, at the
traffic coming up it (south at a point, where nothing says which way is
along), unless `facing=` gives the direction in degrees counter-clockwise
from east. A light pole's arm reaches towards the centreline, to the left of
a line, south at a point, unless `facing=` says.

**Ids.** An object's id is its kind's word and the set's next number
(`barrier-3`), never given twice: the set keeps its next number when every
object is deleted, and when an ADD is undone - a number the drawing has handed
out stays taken, undo and redo included, because the IFC GlobalId derives from
the id and a different object must not inherit one already handed over. (An
undo to the drawing before its first object leaves the `road_objects` key
there, with no objects and the next number.) Its solids are `object/<id>` for
one, `object/<id>/<n>` for the posts, signs or poles of a run, and
`object/<id>/barrel`,
`/headwall/inlet`, `/headwall/outlet`, `/footing`, `/<n>/pole`,
`/<n>/luminaire` for the parts - the same on every run and machine, since the
IFC export derives its GlobalIds from them.

**IFC.** Each solid says its IFC 4.3 class and predefined type as the
export expects them (the table above): a noise wall is `IfcWall` USERDEFINED
with the property ObjectType NOISEBARRIER, IFC 4.3 having no noise wall type;
a wall's footing is an `IfcFooting` of its own, as IFC keeps a foundation
apart from what it carries. `facility=` names the road an object is part of
(the IfcRoad it is written in); an object with none is the site's and is part
of no road part. A line marking of the site adheres to the surface course of
whichever road lies under it (`docs/ifc.md`, "Features").

## The verbs

```
ROADOBJECT KINDS [<kind>]
ROADOBJECT LIST [JSON | <scope> [WHERE k=v ...]]
ROADOBJECT INFO <id>
ROADOBJECT ADD <kind> [key=value ...] <placement> [key=value ...] [PREVIEW]
ROADOBJECT SET <id> key=value ... [PREVIEW]
ROADOBJECT COPY <id> [station=<s>] [dx=<m>] [dy=<m>] [key=value ...] [PREVIEW]
ROADOBJECT DELETE <id> [<id> ...] | ALL | <scope> [WHERE k=v ...] [PREVIEW]
ROADOBJECT QUANTITIES [<id> ... | <scope> [WHERE k=v ...]]
ROADOBJECT PROBLEMS
```

The keys every object takes: `name=`, `layer=` (default
`road/objects/<kind>`), `colour=` (#RRGGBB or a standard colour name),
`material=`, `facility=`, and the placement's `alignment=`, `station=`, `to=`,
`offset=`, `spacing=`, `heights=`, `surface=`, `crossfall=`, `dz=`; then the
kind's own. A key given empty goes back to its default: `offset=`,
`crossfall=` and `dz=` to 0, `to=`, `spacing=`, `heights=`, `surface=` and the
kind's own to not given; `name=`, `layer=`, `colour=`, `material=` and
`facility=` to the kind's. `station=` and `alignment=` have no default - where
along which alignment is the whole of the placement - and are refused empty.
After a scope's `WHERE` every `key=value` is a condition (`katana_cad::scope_verbs::is_where_key`),
so an object's own keys stand before `ALONG` or `AT` there - as the dialog
writes them.

Every edit is ONE undo step through `Document::set_road_objects`, which in the
same step makes the layer an object names when the drawing lacks it, and the
parents of that layer (`road`, `road/objects` for `road/objects/barrier`) -
one undo takes them all away, and takes none that were there already. An `ADD`
of several lines is all or nothing. `PREVIEW` replies what would be done and
does nothing. `COPY ... station=` moves an alignment placement's start and
keeps its length, unless the copy is given a `to=`, which is its end whichever
order the keys are typed in (and is refused when it is before the new station);
`dx=`/`dy=` move a placement along a line or at points.

**Ids, all, or a scope.** `LIST`, `QUANTITIES` and `DELETE` act on ids, on all
of them (`DELETE ALL`; `QUANTITIES` with none), or on the objects a scope takes
("Scope and filter", below). An id named twice is one object (`QUANTITIES
barrier-1 barrier-1` totals one barrier). Ids and a scope are not mixed (refused
by name), a word that is neither is never ignored - `LIST` used to answer a
`LAYERS` scope with every object, and the other two read one as an id that does
not exist - and `ALL` on its own keeps the plain reply it always had, where `ALL
WHERE ...` is the drawing's scope, with the scope's record.

The replies are records, the keys in the form the options take:

```
added id=barrier-1 kind=barrier placement=alignment alignment=Main station=10 to=60 offset=3 heights=profile layer=road/objects/barrier objects=1 length=50 height=0.787 count=28
```

`LIST` leads with `roadobjects count= problems=` and gives an `object` record
each; `INFO` gives the object's record (a culvert's with its `inlet=` and
`outlet=`), a `parameter` record per key (`value=`, `given=yes|no`, `unit=`),
a `part` record per solid (`class=`, `type=`, `triangles=`, `closed=` and its
quantities) and its problems; `QUANTITIES` a `quantity` record per solid,
then a `total` per kind (see "Totals" above). A scope's record
(`katana_cad::scope_verbs::scope_record`) leads the reply of a line that took one. `INFO`, `LIST`
and `QUANTITIES` on a record they cannot read (a newer Katana's, or damaged)
say so - Unsupported, with the reason - and do not say an object is missing.

## Scope and filter

The project's rule is that any tool that reads or changes drawing data acts on
the choices of Global Modify, and `LIST`, `QUANTITIES` and `DELETE`, the manager
and `katana_road_objects` do. The words are the shared grammar (`docs/cad.md`,
"Scope and filter"), read by the one parser, `katana_cad::scope_verbs::parse_scope_words`, and
resolved by `katana_cad::road::road_object_scope::match_road_objects` (`road_object_scope.rs`) with the
pieces `katana_cad::global_modify::match_entities` is made of - the Layers scope and its check
(`check_scope_layers`, `layer_in_scope`), the layer patterns (`layer_passes_filter`),
the property conditions (`properties_pass_filter`), whether a layer is drawn
(`is_layer_drawn`) and `scope_record` - which were taken out of `match_entities` for
the purpose, so the two cannot read a scope differently. A road object is a
definition on a layer with a plan extent, not an entity, so each choice says
what it means for one:

| Word | A road object is taken when |
|---|---|
| `DRAWING` (`ALL`) | always |
| `LAYERS a,b [ONLY]` | its layer (`layer_of`) is one of those, or beneath one unless `ONLY`. A layer the drawing lacks is `NotFound`, as for entities |
| `AREA x0,y0,x1,y1` | its plan extent meets the box. The plan extent (`katana_cad::road::road_object_scope::plan_extent`) is the box round the x and y of the vertices of the solids it is made of - the ones the plan and 3D views draw, and the ones Zoom To frames |
| `VIEW [id] [EXTENTS]` | its layer is shown by the drawing and not hidden in the view and, without `EXTENTS`, its plan extent meets the view's visible area. Headless it is refused, naming `AREA` |
| `SELECTION`, or no scope word | it was placed ALONG a selected line (`source=#12`) |

**Decided: the selection takes the objects placed along a selected line, and
those only.** A road object is not an entity and cannot be selected; the one
link it keeps to an entity is the line its vertices were copied from. So
"select the line, delete the barrier along it" works, and an object placed
along an alignment or at points has no entity to select and is never taken by
`SELECTION`. *Rejected: the objects whose extent touches the selected entities'
boxes*, which for one long diagonal line is every object in its box, and `DELETE`
acts on the answer; *rejected: refusing `SELECTION`*, which loses the one case
that has an exact meaning. As everywhere in the grammar, `WHERE` with no scope
word is the selection filtered: `LIST WHERE PROP=kind:fence` takes the fences
placed along what is selected. `LIST` with no scope word at all is every
object, as it always was.

An object that is not made - its alignment shortened or deleted, its surface
removed - has no solids, so no plan extent, so it is in no `AREA` and no `VIEW`
and is not `DRAWN`; the scope's record counts what it would have taken but for
that, `unmade=4`. `LAYERS` and `DRAWING` do not ask for an extent and take it.

**The `WHERE` keys, read for a road object:**

- `LAYER=pat[,pat]` is the object's layer path, `*` and `?` wild (and `*` runs
  over a `/`: `light*` is `lighting/poles`).
- `PROP=key[:pat]` reads the keys `ROADOBJECT SET` writes, as the object has
  them (`katana_cad::road::road_object_scope::filter_properties`): `id`, `kind`, `name`, `layer`, `colour`,
  `material`, `facility`, `placement`, `alignment`, `station`, `to`, `offset`,
  `spacing`, `heights`, `surface`, `crossfall`, `dz`, `points` and `source`, then
  the kind's own keys with the value the object is made with, given or default
  (`type`, `height`, `side` ...). One of the others that the object was not given
  - `to`, `spacing`, `surface`, `name`, `facility`, `source` - is absent, not zero:
  `PROP=spacing` takes the objects that were given a spacing. The key is in
  any case, the value a pattern, a number as a reply prints it
  (`PROP=offset:-4`). So the kind of an object is `PROP=kind:barrier`, a barrier
  of one type `PROP=type:thriebeam` (a W-beam, `PROP=type:wbeam`, though no one
  typed it), and `PROP=:thriebeam` a value any key holds. Several `PROP=` are
  all to hold, as for entities: `PROP=kind:barrier PROP=type:thriebeam` is the
  thrie-beam barriers. *Rejected: a `KIND=`
  word of the shared grammar*, which would mean nothing to every other verb;
  the property already says it.
- `COLOUR=#RRGGBB` is the colour the object is drawn in; `COLOUR=ByLayer` an
  object with no `colour=` of its own, which is drawn in its kind's.
- `DRAWN` leaves out an object on a layer the drawing hides, or one that is not
  made.
- `TYPE=`, `STYLE=` and `TEXT=` are about entities, and a road object has no
  type, style or text: they are **refused**, naming the word, never ignored
  (`katana_cad::road::road_object_scope::check_filter_fits`). The manager leaves out the controls that say them, and says why under the filter.

The reply is led by the scope's record (`katana_cad::scope_verbs::scope_record`), then the verb's own
records:

```
scope=layers layers=road/objects/sign sublayers=yes matched=1
roadobjects count=1 problems=0
object id=sign-2 kind=sign placement=alignment alignment=Main station=50 offset=4 ...
```

A scope that takes nothing is reported, not refused (`matched=0`; `DELETE` then
says `deleted count=0` and leaves no undo step). `DELETE` with a scope is ONE
undo step and has `PREVIEW`, which goes last (`DELETE LAYERS road/objects/sign
PREVIEW`: before a scope it would be read as a layer). `LIST JSON` is the whole
stored set and takes no scope, since a record in front of it would make it
something else; the objects a scope takes, as data, are `katana_road_objects`
with the same words (below). A record the drawing holds but cannot read is
`Unsupported` with the reason, as for every other word.

## The drawing's record

The definitions are versioned JSON under the project metadata key
`road_objects` - the sheets' pattern (`docs/plotting.md`): the storage layer
carries a key it does not read, so a project gains road objects with no
schema change, they are saved and opened with it, and a newer version is
refused with Unsupported rather than read by guesswork (and is not
overwritten). The Document parses it once per change and shares the parsed
set with its undo steps (`Document::road_objects`).

**Surfaces and alignments they name.** A road object names the surface it
stands on and the alignment it follows, as a corridor does. `SURFACE RENAME`
carries both along in its one undo step (`corridors=` and `roadobjects=` in its
reply say how many followed), so the sign still stands on its ground and the
corridor still daylights on it. `SURFACE REMOVE` and `ALIGN DELETE` do not
refuse: an object whose surface or alignment is gone is left out of the model
and its problem listed (above), and putting the name back (or undoing)
restores it. *Rejected: a guard that refuses the removal*, as `ROADTEMPLATE
DELETE` refuses a template a corridor uses: a template is a library entry
that must stay for the corridor to be built at all, where a surface or an
alignment is a thing in the drawing that is removed on purpose, and the
problem list already says what depended on it.

```json
{
  "format": "katana-road-objects",
  "version": 1,
  "next": 4,
  "objects": [
    {
      "id": "barrier-1",
      "kind": "barrier",
      "placement": {"kind": "alignment", "alignment": "Main", "station": 10.0, "to": 60.0, "offset": 3.0},
      "parameters": {"type": "thriebeam"}
    }
  ]
}
```

**Only what was given is stored**; the rest are the kind's defaults when the
object is made. *Rejected: every default written in at `ADD`*, which would
leave a barrier whose `type=` is changed from W-beam to single slope with a
W-beam's height, and an object's numbers would not say which were chosen.
The cost: a default changed in a later version changes the objects that took
it - which is why each default names its source here.

**A line is copied, not linked.** `ALONG` copies the line's vertices and
heights into the definition and notes the entity it came from (`source=#12`).
*Rejected: following the entity*, so a barrier moves when its line is edited:
the lines an object is placed along are often working geometry, deleted or
reshaped afterwards, and a barrier that silently moved or vanished with them
would be worse than one that stays where it was placed. `ROADOBJECT SET` or a
new `ADD` moves it on purpose.

A change of the key is reported as `DocumentChange::ROAD_MODEL`, with the step,
its undo and its redo, by the road model's comparison of its metadata keys
after every command (`crates/katana_cad/src/road/road_document.rs`, `road_design.md`).
The store notified it from inside its command once; with the comparison it
went out twice, the first time before the step was on the history.

## In the window

The BIM menu (made beside Terrain, `road_design.md`) has a **Road
Objects** section from the road objects' workbench
(`crates/katana_window/src/bim/road_object_workbench.rs`): Barrier, Guide Posts, Sign,
Light Poles, Culvert, Wall, Fence and Line Marking open one placing dialog
(`roadObjectDialog`) on the kind's page, and Road Objects... opens the
manager (`roadObjectManagerDialog`). The BIM toolbar has the ones placed
most: barrier, sign, light poles, line marking and the manager. The icons
are painted in `crates/katana_window/src/bim/road_object_icons.rs` - each object as it
stands beside a road, what makes it that object in the accent - with a pen
of their own rather than the tool catalogue's, since the icon contact sheet
(`katana_make_icons`) compiles that file and has no catalogue.

**The placing dialog** (`crates/katana_window/src/bim/road_object_dialog.rs`) writes
the `ROADOBJECT ADD` line its fields describe, shown as it will run; Add hands
it to the window's executor exactly as if typed, and Preview runs it with
`PREVIEW`. The placement is along an alignment (its stations), along the
lines the shared "Apply to" and "Only those that match" controls take
(`ALONG FROM`), at points typed, or at the points the controls take. Each
page's parameters come from the kind's table, each left empty at its
default; the preview beside them draws the object those parameters make, by
the same code the drawing is made by, on a straight level road - a linear
kind seen along its line, which is its cross-section; a post, a sign or a
pole from the front; a culvert across its barrel, its headwalls as outlines
round it (filled they would hide the barrel). The crossfall field is offered
only along an alignment standing on the profile, the one place it is read.

The pages, the placement and the heights are in a scroll area
(`roadObjectBody`) and the line, Preview, Add and Close and the reply stay
below it: laid out in one piece the dialog was some 1,500 px tall and Add was
off the screen of a 1366 x 768 laptop. (The window's screen fit,
`screen_fit.rs`, scrolls any dialog that is still too tall for its screen,
buttons and all; this one asks for little.) The status says what the reply
said: "Nothing added: the scope took nothing to place on." for a scope that
takes nothing (the verb reports it and records no undo step), "Added 2 - one
undo step." for several lines, and the scope's own reason - a colour that does
not read - in place of a generic one. Each button has its own mnemonic.

**The manager** (`crates/katana_window/src/bim/road_object_manager.rs`) lists the
objects with their placement, layer, quantities and first problem; shows the
chosen one's `INFO`; and Apply (`ROADOBJECT SET`), Copy, Delete and Zoom To
(`ZOOM WINDOW` round the chosen objects' solids, 10 m across at the least)
are each the line a person would type, run through the executor. The keys
field goes with Apply and with Copy - `station=`, `dx=` and `dy=` are what move
a copy, and no other control says them - and is cleared once its line is
accepted (a refused line keeps it, to be put right). A record the drawing
holds but cannot read is said in the count ("0 road objects, 1 problems - the
drawing's road objects cannot be read ..."), not shown as an empty set.

Beside the table is a group, **Road objects by scope** (`roadObjectManagerByScope`),
with the same "Apply to" and "Only those that match" controls as Global Modify
(the shared `ScopeFilterWidget`, prefix `roadObjectManager`), starting on the
whole drawing, and three buttons that put them into a line for the executor:
**Select Matching** runs `ROADOBJECT LIST <scope>` and chooses the rows of the
objects it took (the status says `1 chosen - scope=drawing where=... matched=1`),
**Quantities** runs `ROADOBJECT QUANTITIES <scope>` and shows the answer in the
details, **Delete Matching** runs `ROADOBJECT DELETE <scope>` - one undo step. The
controls that are about entities (types, style, text) are left out, with the reason under the filter;
the property rows stay, and each row added is one more `PROP=` the objects must meet
(`road_object_manager::a_second_property_row_is_a_second_prop_word_and_both_must_hold`).
"Selected entities" has a tip saying what the selection means here. Controls that
do not read - no layer ticked, a colour that is not one - are refused in the
status, with the control's own reason, and nothing is run. Zoom To frames the
chosen objects by `plan_extent`, the same extent the scope meets.

The 3D and plan views draw the objects through `katana_cad::bim::bim_object::bim_model`, the road
model's code (`road_design.md`), each in its colour on its layer. Help >
Command Reference has a Road objects section: `HELP ROADOBJECT`'s text, read
as every family's is (`crates/katana_window/src/command_reference_dialog.rs`).

## For an agent

`katana_mcp` runs every `ROADOBJECT` line through `katana_run_commands`, and
`katana_road_objects` returns the drawing's road objects as structured data:
each definition as the drawing keeps it, the solids made of it (id, IFC class
and predefined type, layer, material, triangles, closed, quantities) and the
problems (`katana_cad::road::road_object_verbs::road_objects_report`; `docs/mcp.md`). It reads the
Document, so asking leaves no line in the history. It takes the shared scope
and filter as `katana_export` does - `scope` (`selection`, `drawing`, `area`,
`layers`), `area`, `layers`, `only`, and `where`, which alone filters the
selection - and then reports only the objects they take, with a `scope` member:
its `record` (what a `ROADOBJECT LIST <scope>` reply leads with), `matched`, and
`unmade`. A scope that takes nothing is a reply with no objects; `TYPE`, `STYLE`
and `TEXT` conditions, a layer the drawing lacks and a `layers` with no `scope`
are refused, naming what is wrong. `VIEW` is the window's and is not offered.

## Tests

- `crates/katana_cad/tests/leaf/road_object_mesh.rs` - every solid closed, at the
  volume worked out by hand: a box, a mitred corner, a sheared hollow sweep,
  an inverted T capped (28 triangles, 1.96 m3), a straight run and a repeated
  corner keeping the cap closed, a polygon that cannot be capped adding nothing
  (a bow-tie, two corners, none, one line, one point, a NaN, an infinity); a
  turn past the mitre limit keeping its full width (1 x 1 x 20) and just inside
  it staying one ring; a path doubling back;
  a hollow sweep round a hairpin; a closed square swept as a loop (80 m3,
  off-centre 36) and closed midway along a side, a triangle, and a path that
  returns at another level not a loop.
- `crates/katana_geometry/tests/cases/polygon.rs` - the shared ear clipper's `Keep` mode
  (`PolygonTriangulate.KeepingCollinearVertices*`): every corner and every edge
  used, n - 2 triangles for a run of straight corners, a clockwise polygon, a
  repeated vertex, the same ears as the default where no corner is straight, and
  a property over random polygons with straight corners; both modes refusing an
  open polygon, a bow-tie, a NaN and an infinity.
- `crates/katana_cad/tests/road_sheet_verbs/road_objects.rs` - each kind at its hand-worked place
  and size: the sign at station 50 offset 4
  (`road_objects::a_sign_at_station50_offset4_stands_on_the_profile_facing_the_traffic`),
  a barrier's length and posts, the F-shape's area from its published angles,
  the skewed culvert's ends
  (`road_objects::a_culvert_skewed_thirty_degrees_has_its_ends_where_the_skew_puts_them`),
  the lane line's marks; the refusals and the problems; the JSON's round
  trip, a newer version refused; ids never given twice, undo included; totals
  (a wall's length once, a light's poles); point objects round a closed square
  and over a repeated vertex; a culvert on a surface with an end off the
  alignment; an arc's heights; the cap on a run and the dash under a
  millimetre; `spacing=` and `crossfall=` refused where nothing reads them;
  the two guards handed their input
  (`road_objects::objects_made_of_nothing_or_of_a_part_with_no_faces_are_no_object_and_say_why`,
  `road_objects::a_built_object_with_an_open_part_or_a_problem_is_refused_before_it_is_stored`).
- `crates/katana_cad/tests/road_sheet_verbs/road_object_scope.rs` - the scope and filter through
  the interpreter, on four objects whose layers and extents are worked out in
  its header: the layers with and without sublayers, an area (corners either
  way round, one that takes nothing), a view (its hidden layer, its area, and
  `EXTENTS`; the drawing's own hidden layer), the selection (the fence placed
  along a selected line and no other object), `WHERE` by kind, type, id
  pattern, offset, spacing, colour and `DRAWN`, `TYPE=`/`STYLE=`/`TEXT=`
  refused by name, a scope that takes nothing reported by all three verbs and
  deleting nothing, `DELETE` by scope as one undo step with its preview,
  quantities of a scope, objects not made counted (`unmade=4`) and not taken,
  ids and a scope not mixed, a word after a scope refused, `LIST JSON` with no
  scope, a record the drawing cannot read; and the pieces on their own - the
  plan extent, the property keys with their values (absent is not zero), the
  filter check.
- `crates/katana_cad/tests/road_sheet_verbs/road_object_verbs.rs` - the verbs through the
  interpreter: one undo step with the layer and its parents, the RoadModel
  notification, a scope of lines all or nothing, preview, save and open; a
  wall's total, COPY's `to=` in either order, a repeated id, a word LIST does not
  take refused and not ignored, INFO on a record it cannot read, and
  `SURFACE RENAME` carrying a corridor and the objects with it.
- `crates/katana_window/tests/roads/road_object_dialogs.rs` - the line the dialog
  writes, the dialogs by object name, the menu and toolbar, the icons; the
  status for a scope that takes nothing and for several lines, the scope's own
  refusal, no two mnemonics alike, the crossfall offered only on the profile,
  the culvert preview's hole, the scroll area, the manager's unreadable record
  and Copy's keys; the manager by scope (`RoadObjectManager.*Matching*`,
  `RoadObjectManager.QuantitiesRuns...`): the shared controls starting on the
  drawing with the entity ones left out, and Select Matching, Quantities and Delete
  Matching each handing the line a person would type to the executor, the
  controls that do not read refused with nothing run.
- `crates/katana_app/tests/mcp/mcp_server.rs` - `katana_road_objects`
  (`mcp_server::the_road_objects_tool_gives_each_definition_what_was_made_of_it_and_its_problems`)
  and with the shared scope and filter
  (`mcp_server::the_road_objects_tool_takes_the_shared_scope_and_filter_and_says_what_it_took`).
- `tests/cli/road_objects_cli.cmake` - `cli.roadobject_*` through
  `katana_cli`, a save and an open in a second process among them; the
  totals, a closed line's corners, the parent layers undone, ids after an
  undo, the refusals, the renamed surface, and the scope: `LIST` by layers, by
  an area and by a filter, `QUANTITIES` by an area, `DELETE` by a layer in one
  undo step and one that takes nothing, an entity filter refused, `VIEW`
  refused headless.
- `tests/CMakeLists.txt` - `qt_the_road_objects_dialogs_place_list_and_delete_by_scope_headless`,
  the real window driven headlessly (`docs/headless.md`): a sign and a barrier
  placed through the BIM menu's placing dialog, the manager listing both, then a
  layer pattern through the shared controls chosen, its quantities shown and its
  objects deleted - each line echoed in the command log as a typed one is.

## Not done

- **Barrier ends.** No terminals, flares, transitions from one type to
  another, blockouts, or the W-beam's corrugation; a barrier's run stops
  square at its ends.
- **A culvert's ends are cut square** to its barrel, not parallel to the
  road as a skewed culvert's usually are; no wingwalls or aprons. On a curve
  a skewed end's level is taken in the station's frame.
- **Sign faces** are a flat colour: no legend or symbol is drawn on the
  plate; `code=` and `text=` are properties.
- **Line marking** is longitudinal lines only - no arrows, words or raised
  pavement markers - and says no `Host` (the pavement course it lies on is
  the corridor's, `road_design.md`).
- **No placing by clicking.** The dialog takes stations, the selection or a
  scope; a tool in the catalogue that places an object where a person clicks
  in the plan view is not written.
- **Built and run.** The first round of this work was built and run by the
  integration build (Release, clean, 9683 tests passed, every road-object test
  among them). The second round - the shared scope and filter, the one ear
  clipper, the guards' seams and the headless window test - was written by
  agents that could not build, and awaits its own integration build.
