//! katana_survey_job (docs/mcp.md, "Survey jobs"): a survey job's observations
//! by id and its residuals, as structured data for an agent. The facts are
//! the job verbs' (survey_job_verbs' survey_jobs, job_observations and
//! job_residuals, which SURVEY JOBS, OBSERVATIONS and RESIDUALS print as
//! records), so the tool and the lines cannot say two things; the members are
//! named as the records' keys are, so what an agent reads here it finds again
//! in a reply.
//!
//! A tool that reads the Document, as katana_customisation does, rather than a
//! shape over a line: an agent choosing which observation to leave out wants
//! the values as numbers, not a line of text to take apart, and a read leaves
//! no line in the history of a session it did not change. Leaving one out is
//! a line - SURVEY EXCLUDE through katana_run_commands - because that changes
//! the drawing and is an undo step.

use katana_cad::Document;
use katana_core::json::Json;
use katana_survey::reduction_report::AdjustmentReport;

use super::tools::{
    Tool, ToolRefusal, ToolReply, argument, hints, object_schema, property, required_string, words,
};
use crate::session::Session;
use crate::survey_job_verbs::{
    ObservationsListing, ResidualsListing, job_observations, job_residuals, survey_jobs,
};

fn number(value: Option<f64>) -> Json {
    value.map_or(Json::Null, Json::from)
}

fn count(value: Option<usize>) -> Json {
    value.map_or(Json::Null, Json::from)
}

// An optional text argument, or None.
fn text_argument(arguments: &Json, name: &str) -> Result<Option<String>, ToolRefusal> {
    let value = argument(arguments, name);
    if value.is_null() {
        return Ok(None);
    }
    match value.as_str() {
        Some(text) if !text.is_empty() => Ok(Some(String::from(text))),
        _ => Err(ToolRefusal::new(format!(
            "\"{name}\" must be a non-empty string"
        ))),
    }
}

// An argument the part asked for has no use for is refused, as one the tool
// does not declare is: ignored, it would answer something other than what was
// asked and say nothing of it.
fn refuse_argument(arguments: &Json, name: &str, part: &str) -> Result<(), ToolRefusal> {
    if !argument(arguments, name).is_null() {
        return Err(ToolRefusal::new(format!(
            "\"{name}\" does not go with part \"{part}\""
        )));
    }
    Ok(())
}

fn jobs_json(document: &Document) -> Json {
    let jobs: Vec<Json> = survey_jobs(document)
        .iter()
        .map(|job| {
            let mut entry = Json::object_of([
                ("id", Json::from(&job.id)),
                ("file", Json::from(&job.file)),
                ("format", Json::from(&job.format)),
                ("setups", count(job.setups)),
                ("observations", count(job.observations)),
                ("points", Json::from(job.points)),
                ("excluded", Json::from(job.excluded)),
                ("method", Json::from(&job.method)),
                ("layer", Json::from(&job.layer)),
            ]);
            if !job.unreadable.is_empty() {
                entry["unreadable"] = Json::from(&job.unreadable);
            }
            entry
        })
        .collect();
    Json::object_of([("part", Json::from("jobs")), ("jobs", Json::from(jobs))])
}

fn observations_json(listing: &ObservationsListing) -> Json {
    let rows: Vec<Json> = listing
        .rows
        .iter()
        .map(|row| {
            let mut entry = Json::object_of([
                ("id", Json::from(format!("{}", row.id))),
                ("setup", Json::from(&row.setup)),
                ("at", Json::from(&row.at)),
                ("target", Json::from(&row.target)),
                ("kind", Json::from(&row.kind)),
                (
                    "values",
                    Json::array_of(row.values.iter().map(|value| Json::from(*value))),
                ),
                ("unit", Json::from(row.unit)),
                (
                    "face",
                    Json::from(match row.face {
                        katana_survey::Face::Left => "left",
                        katana_survey::Face::Right => "right",
                        katana_survey::Face::Unknown => "unknown",
                    }),
                ),
                ("pointing", Json::from(row.pointing)),
                ("record", Json::from(row.record)),
                ("excluded", Json::from(row.excluded)),
                ("state", Json::from(row.state.word())),
            ]);
            if !row.reason.is_empty() {
                entry["reason"] = Json::from(&row.reason);
            }
            if let Some(spread) = row.face_spread {
                entry["face_spread"] = Json::from(spread);
            }
            if let Some(residual) = &row.residual {
                entry["residual"] = Json::object_of([
                    ("residual", Json::from(residual.residual)),
                    ("sigma", Json::from(residual.sigma)),
                    ("standardised", number(residual.standardised)),
                    ("state", Json::from(residual.state)),
                ]);
            }
            entry
        })
        .collect();
    Json::object_of([
        ("part", Json::from("observations")),
        ("job", Json::from(&listing.job_id)),
        ("file", Json::from(&listing.file)),
        (
            "setups",
            Json::array_of(listing.setups.iter().map(Json::from)),
        ),
        ("observations", Json::from(listing.observations)),
        ("excluded", Json::from(listing.excluded)),
        ("method", Json::from(&listing.method)),
        ("listed", Json::from(listing.rows.len())),
        ("rows", Json::from(rows)),
    ])
}

fn adjustment_json(adjustment: &AdjustmentReport) -> Json {
    Json::object_of([
        ("method", Json::from(&adjustment.method)),
        ("observations", Json::from(adjustment.observations)),
        ("unknowns", Json::from(adjustment.unknowns)),
        ("redundancy", Json::from(adjustment.redundancy)),
        ("variance_factor", number(adjustment.variance_factor)),
        (
            "global_test",
            Json::from(match &adjustment.global_test {
                Some(test) if test.passed => "passed",
                Some(_) => "failed",
                None => "none",
            }),
        ),
        ("flagged", Json::from(adjustment.flagged_outliers.len())),
        ("rejected", Json::from(adjustment.rejected_outliers.len())),
    ])
}

fn residuals_json(listing: &ResidualsListing) -> Json {
    let face_pairs: Vec<Json> = listing
        .face_pairs
        .iter()
        .map(|pair| {
            Json::object_of([
                ("setup", Json::from(&pair.setup)),
                ("target", Json::from(&pair.target)),
                ("left", Json::from(pair.left)),
                ("right", Json::from(pair.right)),
                ("horizontal", number(pair.horizontal)),
                ("zenith", number(pair.zenith)),
                ("distance", number(pair.distance)),
                ("within", Json::from(pair.within)),
                ("ratio", Json::from(pair.ratio)),
            ])
        })
        .collect();
    let misclosures: Vec<Json> = listing
        .misclosures
        .iter()
        .map(|row| {
            Json::object_of([
                ("name", Json::from(&row.name)),
                ("northing", number(row.northing)),
                ("easting", number(row.easting)),
                ("linear", number(row.linear)),
                ("height", number(row.height)),
                ("angular", number(row.angular)),
                ("within", row.within.map_or(Json::Null, Json::from)),
            ])
        })
        .collect();
    let residuals: Vec<Json> = listing
        .residuals
        .iter()
        .map(|row| {
            Json::object_of([
                ("of", Json::from(&row.of)),
                ("observation", Json::from(&row.observation)),
                ("record", Json::from(row.record)),
                ("residual", Json::from(row.residual)),
                ("unit", Json::from(if row.angular { "rad" } else { "m" })),
                ("sigma", Json::from(row.sigma)),
                ("redundancy", Json::from(row.redundancy)),
                ("standardised", number(row.standardised)),
                ("state", Json::from(row.state)),
            ])
        })
        .collect();
    let points: Vec<Json> = listing
        .points
        .iter()
        .map(|point| {
            Json::object_of([
                ("id", Json::from(&point.id)),
                ("method", Json::from(&point.method)),
                ("sigma_northing", number(point.sigma_northing)),
                ("sigma_easting", number(point.sigma_easting)),
                ("sigma_height", number(point.sigma_height)),
            ])
        })
        .collect();
    Json::object_of([
        ("part", Json::from("residuals")),
        ("job", Json::from(&listing.job_id)),
        ("kind", Json::from(listing.kind)),
        ("method", Json::from(&listing.method)),
        (
            "adjustments",
            Json::array_of(listing.adjustments.iter().map(adjustment_json)),
        ),
        ("face_pairs_total", Json::from(listing.face_pairs_total)),
        ("outside_tolerance", Json::from(listing.outside_tolerance)),
        ("misclosures_total", Json::from(listing.misclosures_total)),
        ("residuals_total", Json::from(listing.residuals_total)),
        ("flagged", Json::from(listing.flagged)),
        ("points_total", Json::from(listing.points_total)),
        ("face_pairs", Json::from(face_pairs)),
        ("misclosures", Json::from(misclosures)),
        ("residuals", Json::from(residuals)),
        ("points", Json::from(points)),
    ])
}

fn survey_job(session: &mut Session, arguments: &Json) -> Result<ToolReply, ToolRefusal> {
    let document = session.document();
    let part = required_string(arguments, "part")?;
    let refusal = |error: katana_core::Error| ToolRefusal::new(error.describe());
    let structured = match part.as_str() {
        "jobs" => {
            for name in ["job", "setup", "target", "worst"] {
                refuse_argument(arguments, name, "jobs")?;
            }
            jobs_json(document)
        }
        "observations" => {
            refuse_argument(arguments, "worst", "observations")?;
            let job = required_string(arguments, "job")?;
            let setup = text_argument(arguments, "setup")?;
            let target = text_argument(arguments, "target")?;
            let listing = job_observations(document, &job, setup.as_deref(), target.as_deref())
                .map_err(refusal)?;
            observations_json(&listing)
        }
        "residuals" => {
            for name in ["setup", "target"] {
                refuse_argument(arguments, name, "residuals")?;
            }
            let job = required_string(arguments, "job")?;
            let value = argument(arguments, "worst");
            let worst = if value.is_null() {
                None
            } else if value.is_number_integer() && value.get::<i64>()? >= 1 {
                Some(value.get::<i64>()? as usize)
            } else {
                return Err(ToolRefusal::new("\"worst\" is a whole number of 1 or more"));
            };
            let listing = job_residuals(document, &job, worst).map_err(refusal)?;
            residuals_json(&listing)
        }
        _ => {
            return Err(ToolRefusal::new(
                "\"part\" is jobs, observations or residuals",
            ));
        }
    };
    // The text is the same object, for a client older than structured content.
    Ok(ToolReply {
        text: structured.dump_with(2, ' ', false),
        structured,
        is_error: false,
    })
}

/// katana_survey_job: the drawing's survey jobs, a job's observations by id,
/// and its residuals, read from the Document.
pub(crate) fn survey_job_tool() -> Tool {
    Tool {
        name: "katana_survey_job",
        title: "Survey jobs: observations and residuals",
        description: concat!(
            "The drawing's survey jobs (each field file SURVEY IMPORT brought in), a job's raw ",
            "observations by id, and what the reduction makes of them, as structured data. part ",
            "chooses what: jobs - each job's id, file, format, setups, observations, points drawn, ",
            "how many observations the person left out, method and layer; observations - with job ",
            "(and setup or target to narrow it), each observation of the job's file: id ",
            "(<setup>.<number>, the setup's place in the file and the observation's in the setup, ",
            "2.7), setup, at, target, kind, values (radians or metres, unit says), face, pointing, ",
            "record, excluded, state (used, rejected - with reason - excluded or not-reduced), ",
            "face_spread (the face-left / face-right difference of its pair in its quantity) and ",
            "residual (where an adjustment gives one); residuals - with job (and worst, the n ",
            "worst of each list), kind (radiation: face pairs and misclosures such as a point shot ",
            "again from another setup are the measure; traverse or network: the adjustments' ",
            "residuals and standardised residuals too), the adjustments, face_pairs (spreads, ",
            "within tolerance, ratio = worst spread over its tolerance), misclosures, residuals ",
            "and points with sigmas, each list worst first. It reads only: the job's stored file is ",
            "read again and reduced with its settings, as the Survey Jobs dialog's Preview does. ",
            "To leave an observation out use katana_run_commands: SURVEY EXCLUDE <job> <id> ... ",
            "[HANDEDITS keep|overwrite|refuse] re-reduces the job without it as one undo step, ",
            "SURVEY INCLUDE puts it back, SURVEY READJUST <job> SET <key>=<value> ... re-runs it ",
            "with other settings; points moved by hand are kept unless HANDEDITS says otherwise."
        ),
        input_schema: object_schema(
            Json::object_of([
                (
                    "part",
                    property(
                        Json::from("string"),
                        "jobs: every survey job. observations: a job's observations by id. \
                         residuals: what its reduction makes of them.",
                        [("enum", words(["jobs", "observations", "residuals"]))],
                    ),
                ),
                (
                    "job",
                    property(
                        Json::from("string"),
                        "The job's id, as part jobs gives it (job-1); with observations and \
                         residuals.",
                        [],
                    ),
                ),
                (
                    "setup",
                    property(
                        Json::from("string"),
                        "With observations: only that setup's, by its name in the file.",
                        [],
                    ),
                ),
                (
                    "target",
                    property(
                        Json::from("string"),
                        "With observations: only those taken to that point.",
                        [],
                    ),
                ),
                (
                    "worst",
                    property(
                        Json::from("integer"),
                        "With residuals: the n worst of each list; all when not given.",
                        [("minimum", Json::from(1))],
                    ),
                ),
            ]),
            &["part"],
        ),
        annotations: hints(true, false, true, false),
        call: survey_job,
    }
}
