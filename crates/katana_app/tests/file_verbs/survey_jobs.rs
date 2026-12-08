// The survey job verbs (katana_app's survey_job_verbs): SURVEY JOBS,
// OBSERVATIONS, EXCLUDE, INCLUDE, READJUST and RESIDUALS on the hand-built
// field file tests/surveyio/data/fld/exclusion.fld - what each says, the bad
// observation left out and put back with the point where the hand working puts
// it, one undo step each, the exclusion through a save and an open, the points
// changed by hand, and every refusal with the drawing as it was. The cli.*
// tests run the same lines through katana_cli.
//
// The file, worked by hand: a setup on CP1 (E 1000, N 5000, H 20), HI 1.5,
// oriented on CP2 (E 1000, N 5100) at circle 0, so due north; 101 shot on both
// faces at zenith 90 and 50.000 m, face left at circle 90, face right at
// 270.01 - 36" off its partner once 180 is taken off. Its observations, three
// to a record (direction, zenith, distance): 1.1-1.3 the backsight (record 10),
// 1.4-1.6 101 face left (record 11), 1.7-1.9 101 face right (record 12).
//   With the pair: the mean direction 90.005, so 101 at
//     E 1000 + 50 cos 0.005 = 1049.9999998096,
//     N 5000 - 50 sin 0.005 = 4999.9956366769.
//   Face right's reading (1.7) left out: 90 from face left alone, so 101 at
//     E 1050, N 5000.
// The zeniths are 90 on both faces, so curvature and refraction, which the
// default settings apply, move neither by a micrometre (the horizontal
// correction is (1 - k/2) V H / R with V = 50 cos 90 = 0); a micrometre is the
// hand working's rounding, far under the 4.4 mm the bad reading moves 101.

use std::path::PathBuf;

use katana_app::survey_verbs::run_survey_line;
use katana_cad::survey_points::drawing_survey_points;
use katana_cad::{Document, SurveyImportOptions};
use katana_commands::delete_entities;
use katana_core::text::{ReplyRecord, read_reply_record};
use katana_core::{ErrorCode, Result};
use katana_survey::ObservationId;

const HAND_PAIRED_EAST: f64 = 1049.9999998096;
const HAND_PAIRED_NORTH: f64 = 4999.9956366769;

fn exclusion_file() -> String {
    format!(
        "{}/../../tests/surveyio/data/fld/exclusion.fld",
        env!("CARGO_MANIFEST_DIR")
    )
}

#[track_caller]
fn must<T>(result: Result<T>) -> T {
    match result {
        Ok(value) => value,
        Err(error) => panic!("{}", error.describe()),
    }
}

#[track_caller]
fn near(actual: f64, expected: f64, tolerance: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{what}: {actual} is not within {tolerance} of {expected}"
    );
}

// The drawing with exclusion.fld imported as job-1, with `extra` on the line.
fn imported(extra: &str) -> Document {
    let mut document = Document::default();
    let reply = must(run_survey_line(
        &mut document,
        &format!("SURVEY IMPORT \"{}\"{extra}", exclusion_file()),
    ));
    assert!(reply.contains("\nimported job=job-1 entities=3 "), "{reply}");
    document
}

#[track_caller]
fn run(document: &mut Document, line: &str) -> String {
    must(run_survey_line(document, line))
}

// The records of `reply` whose first word is `name`, read.
fn records(reply: &str, name: &str) -> Vec<ReplyRecord> {
    reply
        .lines()
        .filter(|line| line.split(' ').next() == Some(name))
        .map(|line| read_reply_record(line).unwrap_or_else(|| panic!("not a record: {line}")))
        .collect()
}

#[track_caller]
fn one(reply: &str, name: &str) -> ReplyRecord {
    let mut found = records(reply, name);
    assert_eq!(found.len(), 1, "{reply}");
    found.remove(0)
}

#[track_caller]
fn number(record: &ReplyRecord, key: &str) -> f64 {
    record
        .value(key)
        .and_then(|text| text.parse().ok())
        .unwrap_or_else(|| panic!("{key} is no number in {:?}", record.fields))
}

// Where the drawing has survey point `id`: (E, N).
fn placed(document: &Document, id: &str) -> Option<(f64, f64)> {
    drawing_survey_points(document, &SurveyImportOptions::default())
        .iter()
        .find(|point| point.id == id)
        .map(|point| (point.easting, point.northing))
}

#[track_caller]
fn point_101_is_paired(document: &Document) {
    let (east, north) = placed(document, "101").expect("101 is drawn");
    near(east, HAND_PAIRED_EAST, 1e-6, "E of 101 with the pair");
    near(north, HAND_PAIRED_NORTH, 1e-6, "N of 101 with the pair");
}

#[track_caller]
fn point_101_is_face_left_alone(document: &Document) {
    let (east, north) = placed(document, "101").expect("101 is drawn");
    near(east, 1050.0, 1e-6, "E of 101 from face left");
    near(north, 5000.0, 1e-6, "N of 101 from face left");
}

fn excluded(document: &Document) -> Vec<ObservationId> {
    document.survey_jobs()[0]
        .settings
        .excluded_observations
        .clone()
}

// A directory of the test's own, removed afterwards.
struct ScratchDirectory {
    path: PathBuf,
}

impl ScratchDirectory {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("katana-survey-jobs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        let _ = std::fs::create_dir_all(&path);
        Self { path }
    }
}

impl Drop for ScratchDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

mod survey_job_verbs {
    use super::*;

    #[test]
    fn survey_jobs_lists_each_job_with_its_setups_observations_and_exclusions() {
        let mut empty = Document::default();
        assert_eq!(run(&mut empty, "SURVEY JOBS"), "jobs count=0");
        let mut document = imported("");
        assert_eq!(
            run(&mut document, "survey jobs"),
            "jobs count=1\njob id=job-1 file=exclusion.fld format=opcode-field-file setups=1 \
             observations=9 points=3 excluded=0 method=radiation layer=survey/points"
        );
    }

    #[test]
    fn survey_observations_names_each_observation_and_its_pairs_spread() {
        let mut document = imported("");
        let reply = run(&mut document, "SURVEY OBSERVATIONS job-1");
        let head = one(&reply, "observations");
        assert_eq!(head.value("job"), Some("job-1"));
        assert_eq!(head.value("setups"), Some("1"));
        assert_eq!(head.value("observations"), Some("9"));
        assert_eq!(head.value("excluded"), Some("0"));
        assert_eq!(head.value("listed"), Some("9"));
        let rows = records(&reply, "observation");
        let ids: Vec<&str> = rows.iter().map(|row| row.value("id").unwrap_or("")).collect();
        assert_eq!(
            ids,
            ["1.1", "1.2", "1.3", "1.4", "1.5", "1.6", "1.7", "1.8", "1.9"]
        );
        let bad = &rows[6];
        assert_eq!(bad.value("setup"), Some("CP1"));
        assert_eq!(bad.value("at"), Some("CP1"));
        assert_eq!(bad.value("target"), Some("101"));
        assert_eq!(bad.value("kind"), Some("horizontal direction"));
        assert_eq!(bad.value("unit"), Some("rad"));
        assert_eq!(bad.value("face"), Some("right"));
        assert_eq!(bad.value("record"), Some("12"));
        assert_eq!(bad.value("excluded"), Some("no"));
        assert_eq!(bad.value("state"), Some("used"));
        // 270.01 deg = 270.01 pi / 180 rad; the pair's spread 0.01 deg = 1.7453292519943e-4.
        near(
            number(bad, "value"),
            270.01 * std::f64::consts::PI / 180.0,
            1e-12,
            "1.7's reading",
        );
        near(number(bad, "face_spread"), 1.7453292519943e-4, 1e-12, "the spread");
        // The backsight is no pair: no spread on it.
        assert_eq!(rows[0].value("face_spread"), None);

        // Narrowed: the setup's, and those taken to 101; a point nothing is
        // taken to lists none, which is no error.
        let to_101 = run(&mut document, "SURVEY OBSERVATIONS job-1 SETUP CP1 TARGET 101");
        assert_eq!(records(&to_101, "observation").len(), 6);
        assert_eq!(one(&to_101, "observations").value("observations"), Some("9"));
        let none = run(&mut document, "SURVEY OBSERVATIONS job-1 TARGET 999");
        assert_eq!(one(&none, "observations").value("listed"), Some("0"));
    }

    #[test]
    fn survey_exclude_leaves_the_bad_reading_out_as_one_undo_step_and_include_puts_it_back() {
        let mut document = imported("");
        point_101_is_paired(&document);
        let reply = run(&mut document, "SURVEY EXCLUDE job-1 1.7");
        assert!(
            reply.starts_with(
                "readjusted job=job-1 excluded=1 moved=1 created=0 removed=0 edited_by_hand=0 \
                 deleted_by_hand=0 not_drawn=0 hand_edits=keep\n\
                 excluded id=1.7 setup=CP1 target=101 kind=\"horizontal direction\" face=right \
                 record=12\n\
                 point id=101 change=moved\n\
                 reduction method=radiation adjustments=0 rejected=0"
            ),
            "{reply}"
        );
        assert_eq!(excluded(&document), [ObservationId::new(1, 7)]);
        point_101_is_face_left_alone(&document);
        // Its pair no longer warns: face right's reading is out of it.
        assert!(!reply.contains("face pair outside tolerance"), "{reply}");
        let listed = run(&mut document, "SURVEY OBSERVATIONS job-1 TARGET 101");
        let bad = &records(&listed, "observation")[3];
        assert_eq!(bad.value("id"), Some("1.7"));
        assert_eq!(bad.value("excluded"), Some("yes"));
        assert_eq!(bad.value("state"), Some("excluded"));

        // One undo: the settings and the point as they were.
        must(document.undo());
        assert!(excluded(&document).is_empty());
        point_101_is_paired(&document);
        must(document.redo());
        point_101_is_face_left_alone(&document);

        let back = run(&mut document, "SURVEY INCLUDE job-1 1.7");
        assert!(
            back.starts_with("readjusted job=job-1 excluded=0 moved=1 "),
            "{back}"
        );
        assert!(back.contains("\nincluded id=1.7 setup=CP1 target=101 "), "{back}");
        assert!(excluded(&document).is_empty());
        point_101_is_paired(&document);
    }

    // Asking for what already is runs nothing - no re-adjustment, no undo
    // step - and says so.
    #[test]
    fn excluding_what_is_already_excluded_changes_nothing_and_says_so() {
        let mut document = imported("");
        run(&mut document, "SURVEY EXCLUDE job-1 1.7");
        let job = document.survey_jobs()[0].clone();
        assert_eq!(
            run(&mut document, "SURVEY EXCLUDE job-1 1.7"),
            "unchanged job=job-1 excluded=1 ids=1.7 reason=already-excluded"
        );
        assert_eq!(
            run(&mut document, "SURVEY INCLUDE job-1 1.8"),
            "unchanged job=job-1 excluded=1 ids=1.8 reason=not-excluded"
        );
        assert_eq!(document.survey_jobs()[0], job);
        // The one undo step is still the EXCLUDE's.
        must(document.undo());
        assert!(excluded(&document).is_empty());
    }

    #[test]
    fn the_exclusion_is_kept_with_the_job_through_a_save_and_an_open() {
        let scratch = ScratchDirectory::new("save");
        let project = scratch.path.join("site.katana");
        {
            let mut document = imported("");
            run(&mut document, "SURVEY EXCLUDE job-1 1.7");
            must(document.save_as(&project));
        }
        let mut reopened = Document::default();
        must(reopened.open(&project));
        assert_eq!(excluded(&reopened), [ObservationId::new(1, 7)]);
        point_101_is_face_left_alone(&reopened);
        let listed = run(&mut reopened, "SURVEY OBSERVATIONS job-1 TARGET 101");
        assert_eq!(
            records(&listed, "observation")[3].value("state"),
            Some("excluded")
        );
        // Re-adjusted as it is, the reopened job still leaves 1.7 out.
        let again = run(&mut reopened, "SURVEY READJUST job-1");
        assert!(
            again.starts_with("readjusted job=job-1 excluded=1 moved=0 "),
            "{again}"
        );
        point_101_is_face_left_alone(&reopened);
    }

    // SET observations.exclude on the import line leaves the reading out from
    // the start, and the reply names it after where the import held its
    // control.
    #[test]
    fn survey_import_takes_the_exclusion_as_a_setting() {
        let mut document = Document::default();
        let reply = run(
            &mut document,
            &format!(
                "SURVEY IMPORT \"{}\" SET observations.exclude=1.7",
                exclusion_file()
            ),
        );
        assert!(
            reply.contains("\nsetting key=observations.exclude value=1.7\n"),
            "{reply}"
        );
        assert!(
            reply.contains(
                "\nexcluded id=1.7 setup=CP1 target=101 kind=\"horizontal direction\" \
                 face=right record=12\nreduction method=radiation adjustments=0 rejected=0"
            ),
            "{reply}"
        );
        assert_eq!(excluded(&document), [ObservationId::new(1, 7)]);
        point_101_is_face_left_alone(&document);
    }

    // READJUST takes SURVEY IMPORT's SET: the whole list replaced, and the
    // reply says which settings changed - a key cleared with no value.
    #[test]
    fn survey_readjust_changes_the_exclusions_by_set_and_says_what_changed() {
        let mut document = imported("");
        run(&mut document, "SURVEY EXCLUDE job-1 1.7");
        let reply = run(
            &mut document,
            "SURVEY READJUST job-1 SET observations.exclude=1.7,1.8,1.9",
        );
        assert!(
            reply.contains("\nsetting key=observations.exclude value=1.7,1.8,1.9\n"),
            "{reply}"
        );
        assert_eq!(
            excluded(&document),
            [
                ObservationId::new(1, 7),
                ObservationId::new(1, 8),
                ObservationId::new(1, 9)
            ]
        );
        // The whole face-right pointing out: face left alone, as with 1.7 only.
        point_101_is_face_left_alone(&document);
        let cleared = run(&mut document, "SURVEY READJUST job-1 SET observations.exclude=");
        assert!(
            cleared.contains("\nsetting key=observations.exclude value=\n"),
            "{cleared}"
        );
        assert!(excluded(&document).is_empty());
        point_101_is_paired(&document);
    }

    // A point the person deleted since the job placed it: kept deleted by
    // default and said so; refused outright by HANDEDITS refuse, naming it;
    // drawn again where the new run puts it by HANDEDITS overwrite.
    #[test]
    fn points_changed_by_hand_are_kept_refused_or_overwritten_as_handedits_says() {
        let mut document = imported("");
        let entity = document.survey_jobs()[0]
            .placed_points
            .iter()
            .find(|placed| placed.point_id == "101")
            .expect("101 is the job's")
            .entity;
        must(document.execute(delete_entities(vec![entity])));
        let job = document.survey_jobs()[0].clone();

        let error = run_survey_line(&mut document, "SURVEY EXCLUDE job-1 1.7 HANDEDITS refuse")
            .expect_err("refused");
        assert_eq!(error.code, ErrorCode::InvalidState);
        assert!(error.message.contains("deleted: 101"), "{}", error.message);
        assert_eq!(document.survey_jobs()[0], job);

        let kept = run(&mut document, "SURVEY EXCLUDE job-1 1.7");
        assert!(kept.contains(" deleted_by_hand=1 "), "{kept}");
        assert!(kept.contains("\npoint id=101 change=deleted_by_hand"), "{kept}");
        assert!(placed(&document, "101").is_none());
        must(document.undo());

        let overwritten = run(&mut document, "SURVEY EXCLUDE job-1 1.7 handedits overwrite");
        assert!(overwritten.contains(" created=1 "), "{overwritten}");
        assert!(overwritten.contains(" hand_edits=overwrite\n"), "{overwritten}");
        point_101_is_face_left_alone(&document);
    }

    // A radiation job is measured by its face pairs: the one pair, 0.01 deg =
    // 1.7453292519943e-4 rad apart in the horizontal, outside the default 10";
    // with 1.7 out it has no horizontal spread to check.
    #[test]
    fn survey_residuals_gives_a_radiation_jobs_face_pairs() {
        let mut document = imported("");
        let reply = run(&mut document, "SURVEY RESIDUALS job-1");
        assert!(
            reply.starts_with(
                "residuals job=job-1 kind=radiation method=radiation face_pairs=1 \
                 outside_tolerance=1 misclosures=0 residuals=0 flagged=0 "
            ),
            "{reply}"
        );
        let pair = one(&reply, "face_pair");
        assert_eq!(pair.value("setup"), Some("CP1"));
        assert_eq!(pair.value("target"), Some("101"));
        assert_eq!(pair.value("within"), Some("no"));
        near(number(&pair, "horizontal"), 1.7453292519943e-4, 1e-12, "the spread");
        near(number(&pair, "distance"), 0.0, 1e-12, "the distance spread");

        run(&mut document, "SURVEY EXCLUDE job-1 1.7");
        let after = one(&run(&mut document, "SURVEY RESIDUALS job-1"), "face_pair");
        assert_eq!(after.value("horizontal"), Some("none"));
        assert_eq!(after.value("within"), Some("yes"));
    }

    // A network's residuals are the adjustment's, every one, worst first by
    // the size of its standardised residual; WORST keeps that many.
    // network_gsi8.gsi held at A and B: 10 observations (survey.rs,
    // a_network_through_the_line_says_what_its_adjustment_made_of_the_data).
    #[test]
    fn survey_residuals_gives_a_networks_residuals_worst_first() {
        let file = format!(
            "{}/../../tests/qt_widgets/survey/data/network_gsi8.gsi",
            env!("CARGO_MANIFEST_DIR")
        );
        let mut document = Document::default();
        run(
            &mut document,
            &format!(
                "SURVEY IMPORT \"{file}\" SET adjustment.method=network \
                 control=A;file;fixed;0;fixed;0;free;0 control=B;file;fixed;0;fixed;0;free;0"
            ),
        );
        let reply = run(&mut document, "SURVEY RESIDUALS job-1");
        let head = one(&reply, "residuals");
        assert_eq!(head.value("kind"), Some("network"));
        assert_eq!(head.value("residuals"), Some("10"));
        let adjustment = one(&reply, "adjustment");
        assert_eq!(adjustment.value("observations"), Some("10"));
        let rows = records(&reply, "residual");
        assert_eq!(rows.len(), 10);
        // The size each is ordered by: its standardised residual, or with none its residual
        // over its sigma.
        let sizes: Vec<f64> = rows
            .iter()
            .map(|row| match row.value("standardised") {
                Some("none") => (number(row, "residual") / number(row, "sigma")).abs(),
                _ => number(row, "standardised").abs(),
            })
            .collect();
        assert!(
            sizes.windows(2).all(|pair| pair[0] >= pair[1]),
            "not worst first: {sizes:?}"
        );
        let worst = run(&mut document, "SURVEY RESIDUALS job-1 WORST 3");
        assert_eq!(records(&worst, "residual").len(), 3);
        assert_eq!(one(&worst, "residuals").value("residuals"), Some("10"));
    }

    // Each refusal says why and leaves the drawing and the job as they were.
    #[test]
    fn every_refusal_says_why_and_leaves_the_job_as_it_was() {
        let mut document = imported("");
        let job = document.survey_jobs()[0].clone();
        let entities = document.model().entities.size();
        for (line, code, words) in [
            ("SURVEY JOBS job-1", ErrorCode::InvalidArgument, "takes nothing after it"),
            ("SURVEY OBSERVATIONS", ErrorCode::InvalidArgument, "needs a job"),
            ("SURVEY OBSERVATIONS job-9", ErrorCode::NotFound, "no survey job job-9; its jobs are job-1"),
            ("SURVEY OBSERVATIONS job-1 SETUP XX", ErrorCode::NotFound, "has no setup XX; its setups are CP1"),
            ("SURVEY OBSERVATIONS job-1 SETUP CP1 SETUP CP1", ErrorCode::InvalidArgument, "SETUP is given twice"),
            ("SURVEY OBSERVATIONS job-1 COLOUR red", ErrorCode::InvalidArgument, "'COLOUR' is not an option"),
            ("SURVEY OBSERVATIONS job-1 TARGET", ErrorCode::InvalidArgument, "TARGET needs a value"),
            ("SURVEY EXCLUDE job-1", ErrorCode::InvalidArgument, "at least one observation id"),
            ("SURVEY EXCLUDE job-1 7", ErrorCode::InvalidArgument, "'7' is not an observation id"),
            ("SURVEY EXCLUDE job-1 1.0", ErrorCode::InvalidArgument, "'1.0' is not an observation id"),
            ("SURVEY EXCLUDE job-1 1.7 1.7", ErrorCode::InvalidArgument, "observation 1.7 is named twice"),
            ("SURVEY EXCLUDE job-1 4.2 1.12", ErrorCode::NotFound, "has no observation 4.2 and 1.12"),
            ("SURVEY EXCLUDE job-9 1.7", ErrorCode::NotFound, "no survey job job-9"),
            ("SURVEY INCLUDE job-1 0.1", ErrorCode::NotFound, "has no observation 0.1"),
            ("SURVEY EXCLUDE job-1 1.7 HANDEDITS maybe", ErrorCode::InvalidArgument, "keep, overwrite or refuse"),
            ("SURVEY EXCLUDE job-1 1.7 HANDEDITS", ErrorCode::InvalidArgument, "HANDEDITS needs a value"),
            ("SURVEY EXCLUDE job-1 1.7 HANDEDITS keep HANDEDITS keep", ErrorCode::InvalidArgument, "HANDEDITS is given twice"),
            ("SURVEY READJUST", ErrorCode::InvalidArgument, "needs a job"),
            ("SURVEY READJUST job-1 SET", ErrorCode::InvalidArgument, "SET needs at least one"),
            ("SURVEY READJUST job-1 SET observations.exclude=9.9", ErrorCode::NotFound, "the file has no observation 9.9"),
            ("SURVEY READJUST job-1 SET no.such=1", ErrorCode::InvalidArgument, "'no.such' is not a reduction setting"),
            ("SURVEY READJUST job-1 KEEP", ErrorCode::InvalidArgument, "'KEEP' is not an option of SURVEY READJUST"),
            ("SURVEY RESIDUALS job-1 WORST 0", ErrorCode::InvalidArgument, "WORST takes a whole number of 1 or more"),
            ("SURVEY RESIDUALS job-1 WORST +3", ErrorCode::InvalidArgument, "WORST takes a whole number of 1 or more"),
            ("SURVEY RESIDUALS job-9", ErrorCode::NotFound, "no survey job job-9"),
        ] {
            let error = run_survey_line(&mut document, line).expect_err(line);
            assert_eq!(error.code, code, "{line}: {}", error.describe());
            assert!(error.describe().contains(words), "{line}: {}", error.describe());
            assert_eq!(document.survey_jobs()[0], job, "{line}");
            assert_eq!(document.model().entities.size(), entities, "{line}");
        }
        // An exclusion the file does not have is refused on the import line
        // too, before anything is drawn or kept.
        let mut fresh = Document::default();
        let error = run_survey_line(
            &mut fresh,
            &format!(
                "SURVEY IMPORT \"{}\" SET observations.exclude=2.1",
                exclusion_file()
            ),
        )
        .expect_err("no observation 2.1");
        assert_eq!(error.code, ErrorCode::NotFound);
        assert!(error.message.contains("the file has no observation 2.1"), "{}", error.message);
        assert!(fresh.survey_jobs().is_empty());
        assert_eq!(fresh.model().entities.size(), 0);
    }
}
