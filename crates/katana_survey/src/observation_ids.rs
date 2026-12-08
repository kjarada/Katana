//! Every observation of a survey file named, so that a person and an agent can
//! point at one - "leave out 1.7, the face-right reading to 101" - and the
//! reduction can leave it out (ReductionSettings::excluded_observations).
//!
//! An id is `<setup>.<number>`: the setup's place among the file's setups,
//! counted from 1, and the observation's place among that setup's, counted from
//! 1, both in the order the reader handed them over, which is the file's. An
//! observation that belongs to no setup (a levelling run, a GNSS vector) is
//! `0.<number>`, numbered among those. Both numbers come from the file alone, so
//! the same file read again by the same reader gives every observation the id
//! it had (docs/survey.md, "Leaving out an observation").
//!
//! Rejected: an id built from the setup's name and the target ("GB14/KJ01/3").
//! A reader names a second occupation of a point "GB14 (2)", with a blank and
//! brackets that a command line has to quote and a settings line has to
//! escape, and a target shot on both faces several times needs the place
//! number anyway. Two whole numbers are one word everywhere, and SURVEY
//! OBSERVATIONS lists each with its setup and target, so the person never has
//! to work one out.

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::fmt;

use crate::data_model::{
    Face, Observation, SurveyProject, SurveyStation, observation_kind_name, observation_pointing,
    observation_source,
};
use crate::reduction_report::ReductionReport;

/// An observation's name: `setup.number` (see the module's head).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ObservationId {
    /// The setup's place among the file's setups, from 1; 0 for an observation
    /// that belongs to no setup.
    pub setup: usize,
    /// The observation's place among its setup's (or among those of no setup),
    /// from 1.
    pub number: usize,
}

impl ObservationId {
    pub fn new(setup: usize, number: usize) -> Self {
        Self { setup, number }
    }

    /// The id `text` writes - two whole numbers with a dot between, the second
    /// at least 1 - or None. No sign, no blank and no exponent: an id is typed
    /// as SURVEY OBSERVATIONS lists it.
    pub fn parse(text: &str) -> Option<Self> {
        let (setup, number) = text.split_once('.')?;
        let whole = |digits: &str| -> Option<usize> {
            if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            digits.parse().ok()
        };
        let id = Self::new(whole(setup)?, whole(number)?);
        (id.number != 0).then_some(id)
    }
}

impl fmt::Display for ObservationId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}", self.setup, self.number)
    }
}

/// One observation of a project with its id, and the setup it was taken from.
#[derive(Clone, Copy, Debug)]
pub struct NamedObservation<'a> {
    pub id: ObservationId,
    /// None for an observation that belongs to no setup.
    pub station: Option<&'a SurveyStation>,
    pub observation: &'a Observation,
}

/// Every observation of `project` with its id: each setup's in order, then
/// those of no setup.
pub fn named_observations(project: &SurveyProject) -> Vec<NamedObservation<'_>> {
    let mut named = Vec::with_capacity(
        project.observations.len()
            + project
                .stations
                .iter()
                .map(|station| station.observations.len())
                .sum::<usize>(),
    );
    for (s, station) in project.stations.iter().enumerate() {
        for (o, observation) in station.observations.iter().enumerate() {
            named.push(NamedObservation {
                id: ObservationId::new(s + 1, o + 1),
                station: Some(station),
                observation,
            });
        }
    }
    for (o, observation) in project.observations.iter().enumerate() {
        named.push(NamedObservation {
            id: ObservationId::new(0, o + 1),
            station: None,
            observation,
        });
    }
    named
}

/// The observation `id` names in `project`, or None.
pub fn find_observation(project: &SurveyProject, id: ObservationId) -> Option<NamedObservation<'_>> {
    let at = id.number.checked_sub(1)?;
    if id.setup == 0 {
        return project.observations.get(at).map(|observation| NamedObservation {
            id,
            station: None,
            observation,
        });
    }
    let station = project.stations.get(id.setup - 1)?;
    station.observations.get(at).map(|observation| NamedObservation {
        id,
        station: Some(station),
        observation,
    })
}

/// `project` without the observations `excluded` names. Every setup stays, in
/// its place and with its backsight, even one left with nothing: a setup that
/// went would renumber the setups after it, and the setup is the person's to
/// remove, not the reduction's. An id the project does not have takes nothing.
/// Built field by field, so a field the project gains is a compile error here
/// rather than a field silently dropped from every reduction with exclusions.
pub fn without_observations(
    project: &SurveyProject,
    excluded: &BTreeSet<ObservationId>,
) -> SurveyProject {
    let kept = |setup: usize, observations: &[Observation]| -> Vec<Observation> {
        observations
            .iter()
            .enumerate()
            .filter(|(o, _)| !excluded.contains(&ObservationId::new(setup, o + 1)))
            .map(|(_, observation)| observation.clone())
            .collect()
    };
    SurveyProject {
        name: project.name.clone(),
        coordinate_system: project.coordinate_system.clone(),
        units: project.units,
        points: project.points.clone(),
        unpositioned_points: project.unpositioned_points.clone(),
        stations: project
            .stations
            .iter()
            .enumerate()
            .map(|(s, station)| SurveyStation {
                setup: station.setup.clone(),
                backsight_point_id: station.backsight_point_id.clone(),
                backsight_azimuth: station.backsight_azimuth,
                stated_backsight_azimuth: station.stated_backsight_azimuth,
                observations: kept(s + 1, &station.observations),
                metadata: station.metadata.clone(),
                source: station.source.clone(),
                instrument: station.instrument.clone(),
            })
            .collect(),
        observations: kept(0, &project.observations),
        traverses: project.traverses.clone(),
        features: project.features.clone(),
        metadata: project.metadata.clone(),
        source: project.source.clone(),
        control_points: project.control_points.clone(),
        gnss_sessions: project.gnss_sessions.clone(),
    }
}

/// What an observation measured, in the model's units: one value for most
/// kinds, a GNSS kind's three components in the order its type declares them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeasuredValues {
    pub values: Vec<f64>,
    /// "rad" or "m" for every value; "rad,rad,m" for a geodetic position's
    /// latitude, longitude and ellipsoidal height.
    pub unit: &'static str,
}

impl MeasuredValues {
    /// True when every value is an angle, in radians.
    pub fn angular(&self) -> bool {
        self.unit == "rad"
    }
}

pub fn measured_values(observation: &Observation) -> MeasuredValues {
    let (values, unit) = match observation {
        Observation::Distance(o) => (vec![o.distance], "m"),
        Observation::HorizontalAngle(o) => (vec![o.angle], "rad"),
        Observation::VerticalAngle(o) => (vec![o.angle], "rad"),
        Observation::ZenithAngle(o) => (vec![o.angle], "rad"),
        Observation::Azimuth(o) => (vec![o.azimuth], "rad"),
        Observation::HorizontalDirection(o) => (vec![o.direction], "rad"),
        Observation::LevelDifference(o) => (vec![o.height_difference], "m"),
        Observation::GnssBaseline(o) => (vec![o.delta_northing, o.delta_easting, o.delta_up], "m"),
        Observation::GnssPosition(o) => (vec![o.northing, o.easting, o.elevation], "m"),
        Observation::GnssGlobalPosition(o) => match (o.geocentric, o.geodetic) {
            (Some(at), _) => (vec![at.x, at.y, at.z], "m"),
            (None, Some(at)) => (
                vec![at.latitude, at.longitude, at.ellipsoidal_height],
                "rad,rad,m",
            ),
            (None, None) => (Vec::new(), "m"),
        },
        Observation::GnssGeocentricBaseline(o) => (vec![o.delta.x, o.delta.y, o.delta.z], "m"),
    };
    MeasuredValues { values, unit }
}

/// Where an observation was taken from and the point it was taken to: a
/// setup's shot is from the occupied point to the target, a level run from its
/// near end to its far one; a GNSS position is from nowhere ("") to its point.
pub fn observation_ends(observation: &Observation) -> (&str, &str) {
    match observation {
        Observation::Distance(o) => (o.from.as_str(), o.to.as_str()),
        Observation::HorizontalAngle(o) => (o.at.as_str(), o.to.as_str()),
        Observation::VerticalAngle(o) => (o.from.as_str(), o.to.as_str()),
        Observation::ZenithAngle(o) => (o.from.as_str(), o.to.as_str()),
        Observation::Azimuth(o) => (o.from.as_str(), o.to.as_str()),
        Observation::HorizontalDirection(o) => (o.at.as_str(), o.to.as_str()),
        Observation::LevelDifference(o) => (o.from.as_str(), o.to.as_str()),
        Observation::GnssBaseline(o) => (o.from.as_str(), o.to.as_str()),
        Observation::GnssGeocentricBaseline(o) => (o.from.as_str(), o.to.as_str()),
        Observation::GnssPosition(o) => ("", o.point.as_str()),
        Observation::GnssGlobalPosition(o) => ("", o.point.as_str()),
    }
}

/// The face an observation was made on; Unknown for a kind with no pointing.
pub fn observation_face(observation: &Observation) -> Face {
    observation_pointing(observation).map_or(Face::Unknown, |pointing| pointing.face)
}

// What ties a report row to the raw observation it was made from: the setup,
// the kind's name and the record it was read from. The reduction writes a row
// per raw observation with exactly these (reduction.rs: add_row, record_loose,
// and the person's exclusions), so one of each key is one observation; a record
// holding two observations of one kind for one setup has its rows matched in
// order.
type RowKey = (String, String, String, usize);

fn row_key(setup: &str, kind: String, file: &str, record: usize) -> RowKey {
    (String::from(setup), kind, String::from(file), record)
}

/// The report row of each of `named`, in its order: the index into
/// `report.observations` of the row made from that observation, or None where
/// the report has none for it. Rows the reduction derives (a pointing's height
/// difference) are no observation's and are never returned.
pub fn report_rows(report: &ReductionReport, named: &[NamedObservation<'_>]) -> Vec<Option<usize>> {
    let mut rows: HashMap<RowKey, VecDeque<usize>> = HashMap::new();
    for (at, row) in report.observations.iter().enumerate() {
        rows.entry(row_key(
            &row.station_id,
            row.kind.clone(),
            &row.source.file_name,
            row.source.record_number,
        ))
        .or_default()
        .push_back(at);
    }
    named
        .iter()
        .map(|each| {
            let source = observation_source(each.observation);
            let setup = each.station.map_or("", |station| station.setup.id.as_str());
            rows.get_mut(&row_key(
                setup,
                observation_kind_name(each.observation),
                &source.file_name,
                source.record_number,
            ))
            .and_then(VecDeque::pop_front)
        })
        .collect()
}
