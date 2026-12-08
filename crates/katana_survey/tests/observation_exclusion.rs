//! Leaving out an observation by its id (observation_ids,
//! ReductionSettings::excluded_observations): the ids a project's
//! observations get, and what reduce_and_adjust makes of a face pair with one
//! bad face-right reading left out, worked by hand.

mod reduction_support;
mod survey_support;

mod observation_exclusion {
    use std::collections::BTreeSet;

    use crate::reduction_support::{
        bare_settings, deg, find_point, find_row, point, setup, shot, succeeded, unpositioned,
        warnings_with,
    };
    use crate::survey_support::near;
    use katana_survey::data_model::{
        Face, LevelDifferenceObservation, Observation, SurveyProject,
    };
    use katana_survey::observation_ids::{
        ObservationId, find_observation, named_observations, report_rows, without_observations,
    };
    use katana_survey::reduction::{ReductionContext, ReductionOutcome, reduce_and_adjust};
    use katana_survey::reduction_settings::ReductionSettings;
    use katana_survey::report_summary::{excluded_observations, rejected_observations};

    // One setup on A (N 5000, E 1000, H 20), HI 1.5, oriented on B due north
    // (circle 0 on it, B at N 5100). P is shot on both faces, zenith 90 and
    // 50.000 m each, the face-right circle reading 36" off its partner:
    //   FL 90 00 00, FR 270 00 36 (270.01 deg), less 180 = 90 00 36.
    // The ids, in the order the setup holds its observations (direction,
    // zenith, distance of each pointing): B 1.1-1.3, P face left 1.4-1.6, P
    // face right 1.7-1.9. A levelled height difference A -> B of no setup is
    // 0.1.
    fn one_bad_face() -> SurveyProject {
        let mut project = SurveyProject::default();
        project.points.push(point("A", 5000.0, 1000.0, Some(20.0)));
        project.points.push(point("B", 5100.0, 1000.0, Some(20.0)));
        project.unpositioned_points.push(unpositioned("P"));
        project.stations.push(setup(
            "S1",
            "A",
            1.5,
            "B",
            &[
                shot("B", 1, Face::Left, Some(deg(0.0)), Some(deg(90.0)), Some(100.0), 1.5),
                shot("P", 2, Face::Left, Some(deg(90.0)), Some(deg(90.0)), Some(50.0), 1.5),
                shot("P", 3, Face::Right, Some(deg(270.01)), Some(deg(90.0)), Some(50.0), 1.5),
            ],
        ));
        project
            .observations
            .push(Observation::LevelDifference(LevelDifferenceObservation {
                from: String::from("A"),
                to: String::from("B"),
                height_difference: 0.0,
                sigma: 0.001,
                length: 100.0,
                ..Default::default()
            }));
        project
    }

    fn excluding(ids: &[ObservationId]) -> ReductionSettings {
        ReductionSettings {
            excluded_observations: ids.to_vec(),
            ..bare_settings()
        }
    }

    fn reduced(settings: &ReductionSettings) -> ReductionOutcome {
        succeeded(reduce_and_adjust(
            &one_bad_face(),
            settings,
            &ReductionContext::default(),
        ))
    }

    #[test]
    fn each_observation_is_named_by_its_setup_and_its_place_in_the_file() {
        let project = one_bad_face();
        let named = named_observations(&project);
        let ids: Vec<String> = named.iter().map(|each| format!("{}", each.id)).collect();
        assert_eq!(
            ids,
            ["1.1", "1.2", "1.3", "1.4", "1.5", "1.6", "1.7", "1.8", "1.9", "0.1"]
        );
        // 1.7 is P's face-right direction; 0.1 the height difference of no setup.
        let bad = find_observation(&project, ObservationId::new(1, 7)).expect("1.7");
        let Observation::HorizontalDirection(direction) = bad.observation else {
            panic!("1.7 is {:?}", bad.observation);
        };
        assert_eq!(direction.to, "P");
        assert_eq!(direction.pointing.face, Face::Right);
        assert!(find_observation(&project, ObservationId::new(0, 1)).is_some_and(|each| each.station.is_none()));
        for missing in [
            ObservationId::new(1, 10),
            ObservationId::new(2, 1),
            ObservationId::new(0, 2),
            ObservationId::new(1, 0),
        ] {
            assert!(find_observation(&project, missing).is_none(), "{missing}");
        }
    }

    #[test]
    fn an_id_reads_back_from_its_text_and_nothing_else_reads_as_one() {
        assert_eq!(ObservationId::parse("2.7"), Some(ObservationId::new(2, 7)));
        assert_eq!(ObservationId::parse("0.12"), Some(ObservationId::new(0, 12)));
        assert_eq!(format!("{}", ObservationId::new(2, 7)), "2.7");
        for text in ["", "2", "2.", ".7", "2.0", "-2.7", "+2.7", "2.7.1", "2,7", " 2.7", "a.b"] {
            assert_eq!(ObservationId::parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn leaving_out_an_observation_keeps_every_setup_in_its_place() {
        let project = one_bad_face();
        let excluded: BTreeSet<ObservationId> =
            [ObservationId::new(1, 7), ObservationId::new(0, 1), ObservationId::new(5, 1)]
                .into_iter()
                .collect();
        let kept = without_observations(&project, &excluded);
        assert_eq!(kept.stations.len(), 1);
        assert_eq!(kept.stations[0].observations.len(), 8);
        assert!(kept.observations.is_empty());
        assert_eq!(kept.points, project.points);
        // Everything but the observations is the project's, untouched.
        assert_eq!(kept.stations[0].setup, project.stations[0].setup);
        assert_eq!(
            kept.stations[0].backsight_point_id,
            project.stations[0].backsight_point_id
        );
    }

    // With the pair: the direction is the mean, FL + half the difference,
    // 90 00 18 = 90.005 deg, so P is at
    //   N 5000 + 50 cos 90.005 = 5000 - 50 sin 0.005 = 5000 - 0.0043633231
    //     = 4999.9956366769,
    //   E 1000 + 50 sin 90.005 = 1050 - 50 (1 - cos 0.005) = 1050 - 0.0000001904
    //     = 1049.9999998096,
    // and the pair's horizontal spread, 0.01 deg = 1.7453292520e-4 rad, is
    // outside the default 10" and warned of. With 1.7 left out the face-left
    // reading alone gives the direction: 90 deg, so P is at N 5000, E 1050,
    // and the pair has no horizontal spread to check - its zenith and distance
    // still mean both faces. Bare settings, so no correction enters; a
    // micrometre is the error of the working's rounding, far under the 4.4 mm
    // the bad reading moves P.
    #[test]
    fn a_bad_face_right_reading_left_out_leaves_the_face_left_one_to_place_the_point() {
        let with_pair = reduced(&bare_settings());
        let paired = find_point(&with_pair, "P").expect("P");
        near(paired.northing, 4999.9956366769, 1e-6);
        near(paired.easting, 1049.9999998096, 1e-6);
        let pair = with_pair
            .report
            .face_pairs
            .iter()
            .find(|pair| pair.target_id == "P")
            .expect("P's pair");
        near(pair.horizontal_spread.expect("a spread"), 1.7453292520e-4, 1e-12);
        assert!(!pair.within_tolerance);
        assert_eq!(warnings_with(&with_pair.report, "face pair outside tolerance"), 1);

        let without = reduced(&excluding(&[ObservationId::new(1, 7)]));
        let alone = find_point(&without, "P").expect("P");
        near(alone.northing, 5000.0, 1e-9);
        near(alone.easting, 1050.0, 1e-9);
        let pair = without
            .report
            .face_pairs
            .iter()
            .find(|pair| pair.target_id == "P")
            .expect("P's zenith and distance are still a pair");
        assert_eq!(pair.horizontal_spread, None);
        assert!(pair.within_tolerance);
        assert_eq!(warnings_with(&without.report, "face pair outside tolerance"), 0);
    }

    // The whole face-right pointing out: the face-left one is a single
    // pointing, and there is no pair to check at all.
    #[test]
    fn a_whole_face_left_out_leaves_the_other_face_as_a_single_pointing() {
        let without = reduced(&excluding(&[
            ObservationId::new(1, 7),
            ObservationId::new(1, 8),
            ObservationId::new(1, 9),
        ]));
        assert!(without.report.face_pairs.is_empty());
        let alone = find_point(&without, "P").expect("P");
        near(alone.northing, 5000.0, 1e-9);
        near(alone.easting, 1050.0, 1e-9);
    }

    // The left-out reading is the report's, as the person's: a row with its raw
    // value and record and no reduced value, excluded and not rejected - the
    // reduction's own rejected count is what it was without the exclusion.
    #[test]
    fn a_left_out_observation_is_listed_as_the_persons_and_not_as_rejected() {
        let without = reduced(&excluding(&[ObservationId::new(1, 7)]));
        let row = find_row(&without.report, "horizontal direction", "P", 1).expect("the FR row");
        assert!(row.excluded);
        assert!(!row.rejected);
        assert_eq!(row.reduced, None);
        near(row.raw, deg(270.01), 1e-15);
        assert_eq!(row.station_id, "S1");
        assert_eq!(row.source.record_number, 3);
        assert_eq!(excluded_observations(&without.report), 1);
        assert_eq!(rejected_observations(&without.report), 0);
        assert!(without.report.warnings.iter().all(|warning| !warning.text.contains("1.7")));

        // Every observation of the file finds its row, the left-out one too.
        let project = one_bad_face();
        let named = named_observations(&project);
        let rows = report_rows(&without.report, &named);
        assert!(rows.iter().all(Option::is_some), "{rows:?}");
        let at = rows[6].expect("1.7's row");
        assert!(without.report.observations[at].excluded);
    }

    #[test]
    fn an_id_the_file_does_not_have_leaves_nothing_out_and_is_warned_of() {
        let with_pair = reduced(&bare_settings());
        let unknown = reduced(&excluding(&[ObservationId::new(3, 1)]));
        assert_eq!(unknown.points, with_pair.points);
        assert_eq!(excluded_observations(&unknown.report), 0);
        assert_eq!(
            warnings_with(
                &unknown.report,
                "Observation 3.1 is excluded by the settings, but the file has no observation 3.1"
            ),
            1
        );
    }
}
