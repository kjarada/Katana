//! A plan's north arrow: its style, and the words the MGA style prints under
//! it (docs/plotting.md, "The north arrow").
//!
//! The plain arrow is a circle and a half-filled arrowhead with an "N" at its
//! tip. The MGA style is the owner's utility plans' arrow: the same arrowhead,
//! with the grid's name under it ("MGA Zone 56") and a small mark of the
//! datum ("GDA" over "2020"). The arrow points where the world's +Y is on the
//! paper - grid north - whatever the style; the words say which grid that is.
//!
//! The grid's name is never typed in: it is read from the project's
//! coordinate system by ONE rule (north_words), the same for the window, the
//! PDF and every reply, so a plan's north arrow cannot name another zone than
//! the one its coordinates are in. A system that is not an MGA zone is
//! labelled "Grid North" with no datum mark; no zone is ever guessed.
//!
//! A view chooses its style (Viewport::north_style), or follows its sheet's
//! frame (Frame::north_style; sheet_north_style), which is plain unless the
//! frame says otherwise.

use katana_entity::{CustomisationPlotFrame, EnumName};

use crate::plotting::frame::{BUILT_IN_FRAME_ID, compiled_in_frame, frame_drawn_as_itself};
use crate::plotting::sheet_set::{Sheet, Viewport};

/// How a plan's north arrow is drawn. Stored by name ("plain", "mga"), never
/// renamed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NorthStyle {
    /// The circle, the arrowhead and its "N": the arrow every sheet had first.
    #[default]
    Plain,
    /// The arrowhead with the grid's name under it and the datum's mark.
    Mga,
}

const NORTH_STYLES: [(&str, NorthStyle); 2] =
    [("plain", NorthStyle::Plain), ("mga", NorthStyle::Mga)];

/// "plain", "mga": the names the JSON and a command line use.
impl EnumName for NorthStyle {
    fn name(self) -> &'static str {
        for (name, value) in NORTH_STYLES {
            if value == self {
                return name;
            }
        }
        "plain"
    }
}

/// The style of a stored name; None for any other text.
pub fn north_style_from(name: &str) -> Option<NorthStyle> {
    NORTH_STYLES
        .iter()
        .find(|(text, _)| *text == name)
        .map(|(_, value)| *value)
}

/// The words a refusal of northstyle= lists: the two styles, and "frame",
/// which puts a view back to its sheet's frame's style.
pub const NORTH_STYLE_CHOICES: &str = "plain, mga or frame";

/// The label of a north arrow whose grid is not an MGA zone.
pub const GRID_NORTH: &str = "Grid North";

/// The datum an MGA zone is of, as the mark under the arrow names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GdaDatum {
    Gda2020,
    Gda94,
}

impl GdaDatum {
    /// The mark's words on one line: "GDA 2020", "GDA 94".
    pub fn text(self) -> &'static str {
        match self {
            GdaDatum::Gda2020 => "GDA 2020",
            GdaDatum::Gda94 => "GDA 94",
        }
    }

    /// The mark's second line, under "GDA".
    pub fn year(self) -> &'static str {
        match self {
            GdaDatum::Gda2020 => "2020",
            GdaDatum::Gda94 => "94",
        }
    }
}

/// What the MGA style prints under the arrow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NorthWords {
    /// "MGA Zone 56", or GRID_NORTH.
    pub label: String,
    /// The datum's mark; None when the grid is not an MGA zone.
    pub datum: Option<GdaDatum>,
}

// The EPSG register's MGA zones, each code the zone plus a base: GDA2020's
// "GDA2020 / MGA zone 46" to "zone 59" are EPSG:7846 to 7859, GDA94's
// "GDA94 / MGA zone 48" to "zone 58" are EPSG:28348 to 28358 - the ranges
// project_crs.rs offers and suggests (7800 + zone, 28300 + zone).
const GDA2020_MGA: (u32, u32, u32) = (7800, 46, 59);
const GDA94_MGA: (u32, u32, u32) = (28300, 48, 58);

/// The EPSG code of a coordinate system as the project stores it
/// ("EPSG:7856", project_crs's normalise_coordinate_system), or as a person
/// types one ("epsg:7856", "7856"); None for anything else - WKT, a PROJ
/// string, local coordinates (empty) - which names no code this can read
/// without PROJ.
pub fn epsg_code_of(coordinate_system: &str) -> Option<u32> {
    let text = coordinate_system.trim();
    let digits = match text.get(..5) {
        Some(prefix) if prefix.eq_ignore_ascii_case("epsg:") => text[5..].trim_start(),
        _ => text,
    };
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// What the MGA style prints for a project in `coordinate_system`: the zone
/// and datum of an MGA system (EPSG:7856 is "MGA Zone 56" over GDA 2020,
/// EPSG:28355 "MGA Zone 55" over GDA 94), and "Grid North" with no mark for
/// any other system or none.
pub fn north_words(coordinate_system: &str) -> NorthWords {
    let zone_of = |code: u32, (base, first, last): (u32, u32, u32)| {
        code.checked_sub(base)
            .filter(|zone| (first..=last).contains(zone))
    };
    let found = epsg_code_of(coordinate_system).and_then(|code| {
        zone_of(code, GDA2020_MGA)
            .map(|zone| (zone, GdaDatum::Gda2020))
            .or_else(|| zone_of(code, GDA94_MGA).map(|zone| (zone, GdaDatum::Gda94)))
    });
    match found {
        Some((zone, datum)) => NorthWords {
            label: format!("MGA Zone {zone}"),
            datum: Some(datum),
        },
        None => NorthWords {
            label: String::from(GRID_NORTH),
            datum: None,
        },
    }
}

/// The style `sheet`'s frame gives the north arrows of its views that do not
/// choose one: the frame's own north_style, as the frame the sheet is DRAWN
/// with (resolve_sheet_frame: the default stands in for a frame the
/// customisation in use does not offer, `offered` None meaning not known);
/// plain for a sheet with no frame - an empty frame id, or portrait paper.
pub fn sheet_north_style(sheet: &Sheet, offered: Option<&[CustomisationPlotFrame]>) -> NorthStyle {
    if sheet.frame.is_empty() || !sheet.landscape {
        return NorthStyle::Plain;
    }
    let drawn = if frame_drawn_as_itself(&sheet.frame, offered) {
        sheet.frame.as_str()
    } else {
        BUILT_IN_FRAME_ID
    };
    match compiled_in_frame(drawn) {
        Some(Ok(frame)) => frame.north_style,
        _ => NorthStyle::Plain,
    }
}

/// The style `viewport`'s north arrow is drawn in on `sheet`: its own when it
/// chose one, else its sheet's frame's (sheet_north_style).
pub fn effective_north_style(
    viewport: &Viewport,
    sheet: &Sheet,
    offered: Option<&[CustomisationPlotFrame]>,
) -> NorthStyle {
    viewport
        .north_style
        .unwrap_or_else(|| sheet_north_style(sheet, offered))
}
