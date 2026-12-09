//! Expression fields of the template language (docs/annotation.md,
//! "Arithmetic and joining"): `{=...}` over a leader's or a label's values.
//!
//! Every expected string is worked out by hand from the values given, which
//! are chosen exact in binary (10.25, 1.75, 0.5, 0.25) so that no expectation
//! leans on how a sum rounds: 10.25 - 1.75 * 2 = 6.75, 40 m x 12.5 m = 500 m2
//! = 0.05 ha.

use katana_core::Error;
use katana_entity::LabelKind;
use katana_entity::label_text::{
    LabelQuantity, LabelValue, LabelValues, check_label_template, format_label,
    rename_template_fields, template_fields,
};
use katana_entity::leader_values::check_leader_template;
use katana_entity::template_expression::{is_expression_name, parse_expression};

fn pit() -> LabelValues {
    let mut values = LabelValues::new();
    let mut put = |name: &str, value: LabelValue| {
        values.insert(name.to_owned(), value);
    };
    put("prop.invert", LabelValue::of(LabelQuantity::Number, 10.25));
    put("prop.depth", LabelValue::of(LabelQuantity::Number, 1.75));
    put("prop.width", LabelValue::of(LabelQuantity::Number, 0.5));
    put("prop.height", LabelValue::of(LabelQuantity::Number, 0.25));
    put("prop.count", LabelValue::of(LabelQuantity::Integer, 3.0));
    put("prop.material", LabelValue::of_text("pvc"));
    put(
        "prop.kind",
        LabelValue::of_text("PVC - Polyvinylchloride - grey"),
    );
    // A size imported as text.
    put("prop.size", LabelValue::of_text("150"));
    put("length", LabelValue::of(LabelQuantity::Length, 40.0));
    put("distance", LabelValue::of(LabelQuantity::Length, 12.5));
    put("area", LabelValue::of(LabelQuantity::Area, 144.0));
    put("z", LabelValue::of(LabelQuantity::Number, 12.0));
    put(
        "surface.Existing Ground",
        LabelValue::of(LabelQuantity::Number, 11.5),
    );
    values
}

fn refusal(status: Result<(), Error>) -> String {
    match status {
        Ok(()) => panic!("refused expected"),
        Err(error) => format!("{} {}", error.message, error.context),
    }
}

/// The three lines a utility plan labels each service with: who and what,
/// the material without its long name and the size when known, and the depth
/// - a range, one depth, or none - with the quality level.
const SERVICE_TEMPLATE: &str = "{prop.utility.owner} - {prop.utility.asset_type}\n\
{=before(before(prop.utility.material, ' - '), ' (') & first(' Ø' & fixed(prop.utility.diameter * 1000, 0) & 'mm', '')}\n\
{=first(if(prop.utility.depths > 1, 'DEPTH RANGE ' & fixed(prop.utility.depth_min, 1) & 'm-' & fixed(prop.utility.depth_max, 1) & 'm - ', 'APPROX. DEPTH ' & fixed(prop.utility.depth_min, 1) & 'm - '), '') & replace(prop.utility.quality_level, '-', '.')}";

/// A service's values as a utility's attributes give them: text for the
/// words, numbers for the sizes, `None` for what was not measured.
fn service(
    owner_and_type: (&str, &str),
    material: &str,
    diameter: Option<f64>,
    depths: &[f64],
    quality_level: &str,
) -> LabelValues {
    let mut values = LabelValues::new();
    let mut put = |name: &str, value: LabelValue| {
        values.insert(name.to_owned(), value);
    };
    put("prop.utility.owner", LabelValue::of_text(owner_and_type.0));
    put("prop.utility.asset_type", LabelValue::of_text(owner_and_type.1));
    put("prop.utility.material", LabelValue::of_text(material));
    put("prop.utility.quality_level", LabelValue::of_text(quality_level));
    if let Some(diameter) = diameter {
        put(
            "prop.utility.diameter",
            LabelValue::of(LabelQuantity::Number, diameter),
        );
    }
    if let Some(&shallowest) = depths.first() {
        put(
            "prop.utility.depths",
            LabelValue::of(LabelQuantity::Integer, depths.len() as f64),
        );
        put(
            "prop.utility.depth_min",
            LabelValue::of(LabelQuantity::Number, shallowest),
        );
    }
    // One depth gives no maximum: the branch that reads it must not be the one
    // worked out.
    if let [_, .., deepest] = depths {
        put(
            "prop.utility.depth_max",
            LabelValue::of(LabelQuantity::Number, *deepest),
        );
    }
    values
}

mod template_expression {
    use super::*;

    #[test]
    fn attributes_are_worked_out_with_the_usual_order_and_brackets() {
        let values = pit();
        assert_eq!(
            format_label("{=prop.invert - prop.depth:.3f}", &values),
            "8.500"
        );
        // * before -: 10.25 - 3.5.
        assert_eq!(
            format_label("{=prop.invert - prop.depth * 2:.2f}", &values),
            "6.75"
        );
        assert_eq!(
            format_label("{=(prop.invert - prop.depth) * 2:.1f}", &values),
            "17.0"
        );
        assert_eq!(
            format_label("{=prop.width * prop.height:.4f}", &values),
            "0.1250"
        );
        assert_eq!(format_label("{=-prop.depth + 1:.2f}", &values), "-0.75");
        assert_eq!(format_label("{=.5 * 1e2:.0f}", &values), "50");
        assert_eq!(
            format_label("IL {=prop.invert:.2f} m", &values),
            "IL 10.25 m"
        );
    }

    #[test]
    fn abs_sqrt_min_and_max_are_there() {
        let values = pit();
        assert_eq!(format_label("{=abs(-prop.depth):.2f}", &values), "1.75");
        assert_eq!(
            format_label("{=max(prop.invert, prop.depth, 11):.2f}", &values),
            "11.00"
        );
        assert_eq!(
            format_label("{=min(prop.invert, prop.depth):.2f}", &values),
            "1.75"
        );
        // The side of a square of 144 m2 is a length, 3 decimals by default.
        assert_eq!(format_label("{=sqrt(area)}", &values), "12.000");
    }

    #[test]
    fn what_comes_out_keeps_its_quantity_and_its_steps() {
        let values = pit();
        // A length less two metres is still a length: mm applies.
        assert_eq!(format_label("{=length - 2:mm:.0f}", &values), "38000");
        // A length by a length is an area: 500 m2, printed to 1 decimal, 0.05 ha.
        assert_eq!(format_label("{=length * distance}", &values), "500.0");
        assert_eq!(
            format_label("{=length * distance:ha:.4f}", &values),
            "0.0500"
        );
        // A count doubled is a count; halved it is not.
        assert_eq!(format_label("{=prop.count * 2}", &values), "6");
        assert_eq!(format_label("{=prop.count / 2}", &values), "1.500");
    }

    #[test]
    fn attributes_are_joined_as_text_by_ampersand_and_by_the_template() {
        let values = pit();
        assert_eq!(
            format_label("{=prop.material & ' ' & prop.size:upper}", &values),
            "PVC 150"
        );
        // A number joined is written in its own format.
        assert_eq!(format_label("{='D' & prop.count}", &values), "D3");
        assert_eq!(format_label("{=prop.depth & 'm'}", &values), "1.750m");
        // Fields side by side were already a join, and still are.
        assert_eq!(
            format_label("{prop.size} {prop.material:upper}", &values),
            "150 PVC"
        );
    }

    #[test]
    fn a_value_absent_drops_the_line_as_a_plain_field_does() {
        let values = pit();
        assert_eq!(
            format_label(
                "IL {=prop.invert - prop.cover:.3f}\nD {prop.depth}",
                &values
            ),
            "D 1.750"
        );
        assert_eq!(format_label("{=prop.cover * 2}", &values), "");
    }

    #[test]
    fn text_that_is_a_number_is_read_and_what_cannot_be_worked_out_prints_a_question_mark() {
        let values = pit();
        assert_eq!(format_label("{=prop.size / 1000:.3f}", &values), "0.150");
        assert_eq!(format_label("{=prop.material * 2}", &values), "?");
        // A division by nothing and the root of a negative have no number.
        assert_eq!(
            format_label("{=prop.invert / (prop.depth - 1.75)}", &values),
            "?"
        );
        assert_eq!(format_label("{=sqrt(-prop.depth)}", &values), "?");
    }

    #[test]
    fn a_name_with_blanks_is_read_whole() {
        let values = pit();
        assert_eq!(
            format_label("{=surface.Existing Ground - z:+.3f}", &values),
            "-0.500"
        );
    }

    #[test]
    fn a_template_names_every_value_its_expressions_read() {
        assert_eq!(
            template_fields("{=prop.a * prop.b + prop.a:.1f} {c}\n{=2 * 3}"),
            vec!["prop.a", "prop.b", "c"]
        );
    }

    #[test]
    fn an_expression_is_checked_as_it_is_typed() {
        assert!(check_label_template("{=prop.a - prop.b:.3f}", LabelKind::Point).is_ok());
        assert!(check_label_template("{=z - 1.5:.3f}", LabelKind::Point).is_ok());
        // A property may hold text, so a text step is taken.
        assert!(check_label_template("{=prop.a:upper}", LabelKind::Point).is_ok());
        assert!(check_label_template("{=delta / 2:dms}", LabelKind::Arc).is_ok());
        assert!(check_leader_template("{=prop.invert - z:+.3f}\n{=layer & '/' & id}").is_ok());

        let cases = [
            ("{=zz + 1}", "no value 'zz'"),
            ("{=pow(z, 2)}", "no function 'pow'"),
            ("{=layer + 1}", "layer is text"),
            ("{=z +}", "a value is missing at the end"),
            ("{=(z * 2}", "( is not closed"),
            ("{=z)}", ") has no ("),
            ("{=2 3}", "two values with no operator"),
            ("{=}", "an empty expression"),
            ("{=z # 2}", "'#' has no meaning"),
            ("{=prop.a & 'x}", "' is not closed"),
            ("{=min(z)}", "min takes two values or more"),
            ("{=layer & 'x':.3f}", "does not apply to text"),
        ];
        for (template, said) in cases {
            let why = refusal(check_label_template(template, LabelKind::Point));
            assert!(why.contains(said), "{template}: {why}");
        }
        // An angle is held in radians: a plain number beside one is refused,
        // an angle beside an angle is not.
        let why = refusal(check_label_template("{=bearing + 90}", LabelKind::Segment));
        assert!(why.contains("an angle meets an angle only"), "{why}");
        assert!(check_label_template("{=bearing - bearing:dms}", LabelKind::Segment).is_ok());
        let why = refusal(check_leader_template("{=prop.a * nothing}"));
        assert!(why.contains("a leader has no value 'nothing'"), "{why}");
    }

    #[test]
    fn nesting_and_length_are_bounded_rather_than_exhausting_the_stack() {
        let deep = format!("{}1{}", "(".repeat(100), ")".repeat(100));
        let why = parse_expression(&deep).expect_err("too deep");
        assert!(why.contains("nests too deeply"), "{why}");
        let long = vec!["1"; 200].join(" + ");
        let why = parse_expression(&long).expect_err("too long");
        assert!(why.contains("longer than"), "{why}");
        // Within the bounds it is worked out: 64 brackets, 100 ones.
        let within = format!("{}1{}", "(".repeat(60), ")".repeat(60));
        assert!(parse_expression(&within).is_ok());
        assert_eq!(
            format_label(&format!("{{={}}}", vec!["1"; 100].join("+")), &pit()),
            "100.000"
        );
    }

    #[test]
    fn a_rename_reaches_the_names_inside_an_expression_and_keeps_the_rest() {
        let rename = |name: &str| {
            (name == "surface.Ground").then(|| String::from("surface.Existing Ground"))
        };
        assert_eq!(
            rename_template_fields("{=surface.Ground  -  z:+.3f} {surface.Ground}", &rename),
            "{=surface.Existing Ground  -  z:+.3f} {surface.Existing Ground}"
        );
        // A name an expression would read as a subtraction is not written into
        // one; the plain field takes it.
        let rename =
            |name: &str| (name == "surface.Ground").then(|| String::from("surface.Ground-2"));
        assert_eq!(
            rename_template_fields("{=surface.Ground - z} {surface.Ground}", &rename),
            "{=surface.Ground - z} {surface.Ground-2}"
        );
        assert!(is_expression_name("surface.Existing Ground"));
        assert!(!is_expression_name("surface.Ground-2"));
    }

    #[test]
    fn comparisons_give_one_or_nothing_and_bind_between_the_sums_and_the_join() {
        let values = pit();
        // 10.25 > 1.75; 1.75 against itself each way.
        assert_eq!(format_label("{=prop.invert > prop.depth}", &values), "1");
        assert_eq!(format_label("{=prop.depth >= 1.75}", &values), "1");
        assert_eq!(format_label("{=prop.depth > 1.75}", &values), "0");
        assert_eq!(format_label("{=prop.depth <= 1.75}", &values), "1");
        assert_eq!(format_label("{=prop.depth < 1.75}", &values), "0");
        assert_eq!(format_label("{=prop.count = 3}", &values), "1");
        assert_eq!(format_label("{=prop.count <> 3}", &values), "0");
        // Below * and -: 1.75 * 2 = 3.5, and 10.25 - 10 = 0.25 > 1.75 - 2 = -0.25. Bound
        // tighter than *, the first would be 1.75 * (2 = 3.5) = 0.000.
        assert_eq!(format_label("{=prop.depth * 2 = 3.5}", &values), "1");
        assert_eq!(
            format_label("{=prop.invert - 10 > prop.depth - 2}", &values),
            "1"
        );
        // Above &: 'deep ' & (1.75 > 1). Below it, the text "deep 1.750" would be ordered
        // against 1, which has no answer.
        assert_eq!(format_label("{='deep ' & prop.depth > 1}", &values), "deep 1");
    }

    #[test]
    fn words_are_compared_exactly_and_never_ordered() {
        let values = pit();
        assert_eq!(format_label("{=prop.material = 'pvc'}", &values), "1");
        assert_eq!(format_label("{=prop.material = 'PVC'}", &values), "0");
        assert_eq!(format_label("{=prop.material <> 'PVC'}", &values), "1");
        // Text holding a number meets a number as one, as it does in a sum.
        assert_eq!(format_label("{=prop.size = 150}", &values), "1");
        assert_eq!(format_label("{=prop.size > 100}", &values), "1");
        // Words ordered, or met by a number, have no answer.
        assert_eq!(format_label("{=prop.material < 'q'}", &values), "?");
        assert_eq!(format_label("{=prop.material = 3}", &values), "?");
    }

    #[test]
    fn if_works_out_only_the_branch_its_condition_picks() {
        let values = pit();
        assert_eq!(
            format_label("{=if(prop.depth > 1, 'deep', 'shallow')}", &values),
            "deep"
        );
        assert_eq!(
            format_label("{=if(prop.depth > 2, 'deep', 'shallow')}", &values),
            "shallow"
        );
        // The branch not taken may read what the target lacks, or have no number.
        assert_eq!(
            format_label("{=if(prop.depth > 1, 'deep', prop.cover)}", &values),
            "deep"
        );
        assert_eq!(
            format_label(
                "{=if(prop.depth > 1, prop.invert, prop.material * 2):.2f}",
                &values
            ),
            "10.25"
        );
        // The branch taken absent, or the condition absent, drops the line.
        assert_eq!(
            format_label("A\n{=if(prop.depth > 2, 'deep', prop.cover)}", &values),
            "A"
        );
        assert_eq!(
            format_label("A\n{=if(prop.cover > 1, 'x', 'y')}", &values),
            "A"
        );
        // A number is a condition: anything but nothing is true. 3 - 3 is nothing.
        assert_eq!(
            format_label("{=if(prop.count, 'some', 'none')}", &values),
            "some"
        );
        assert_eq!(
            format_label("{=if(prop.count - 3, 'some', 'none')}", &values),
            "none"
        );
        // Words are not a condition.
        assert_eq!(format_label("{=if(prop.material, 'a', 'b')}", &values), "?");
        // What it picks keeps its quantity: the length, 40 m, to mm.
        assert_eq!(
            format_label("{=if(prop.count > 2, length, distance):mm:.0f}", &values),
            "40000"
        );
    }

    #[test]
    fn first_falls_back_past_what_is_absent_but_not_past_what_has_no_number() {
        let values = pit();
        assert_eq!(
            format_label("{=first(prop.cover, prop.depth):.2f}", &values),
            "1.75"
        );
        assert_eq!(
            format_label("{=first(prop.depth, prop.invert):.2f}", &values),
            "1.75"
        );
        assert_eq!(
            format_label("{=first(prop.cover, prop.none, 'n/a')}", &values),
            "n/a"
        );
        // A join with an absent value is absent as a whole, so the fallback is taken.
        assert_eq!(
            format_label("{=prop.material & first(' ' & prop.cover, '')}", &values),
            "pvc"
        );
        // Every one absent: the line is dropped.
        assert_eq!(
            format_label("X\n{=first(prop.cover, prop.none)}", &values),
            "X"
        );
        // Words times two are there, and wrong: the '?' is printed, not passed over.
        assert_eq!(format_label("{=first(prop.material * 2, 0)}", &values), "?");
    }

    #[test]
    fn before_after_and_replace_cut_and_change_text() {
        let values = pit();
        let said = |template: &str| format_label(template, &values);
        assert_eq!(said("{=before(prop.kind, ' - ')}"), "PVC");
        // After the FIRST separator: the rest keeps the second.
        assert_eq!(
            said("{=after(prop.kind, ' - ')}"),
            "Polyvinylchloride - grey"
        );
        // A separator not there: before is all of it, after is nothing; an empty one is never
        // there.
        assert_eq!(
            said("{=before(prop.kind, ' x ')}"),
            "PVC - Polyvinylchloride - grey"
        );
        assert_eq!(said("{='[' & after(prop.kind, ' x ') & ']'}"), "[]");
        assert_eq!(
            said("{=before(prop.kind, '') & '|' & after(prop.kind, '')}"),
            "PVC - Polyvinylchloride - grey|"
        );
        // Every occurrence; an empty text to find replaces nothing.
        assert_eq!(
            said("{=replace(prop.kind, ' - ', '/')}"),
            "PVC/Polyvinylchloride/grey"
        );
        assert_eq!(
            said("{=replace(prop.kind, '', '/')}"),
            "PVC - Polyvinylchloride - grey"
        );
        // A number is cut as the text it is printed as: 1.75 is "1.750".
        assert_eq!(said("{=before(prop.depth, '.')}"), "1");
        // Upper and lower case, ASCII only as the :upper step is.
        assert_eq!(said("{=upper(prop.material) & lower('-ABC')}"), "PVC-abc");
        assert_eq!(said("{=upper('pvc ø')}"), "PVC ø");
    }

    #[test]
    fn fixed_writes_a_number_as_text_to_the_decimals_asked_rounding_half_away_from_nothing() {
        let values = pit();
        let said = |template: &str| format_label(template, &values);
        // 0.25 is exact in binary: a tie, rounded away from nothing (to even it would be 0.2).
        assert_eq!(said("{=fixed(prop.height, 1)}"), "0.3");
        assert_eq!(said("{=fixed(prop.invert, 0)}"), "10");
        assert_eq!(said("{=fixed(prop.depth * 1000, 0) & 'mm'}"), "1750mm");
        // -0.00025 to two decimals is nothing, with no minus.
        assert_eq!(said("{=fixed(-prop.height / 1000, 2)}"), "0.00");
        // Text holding a number is read as one.
        assert_eq!(said("{=fixed(prop.size, 1)}"), "150.0");
        // What comes out is text: a text step applies.
        assert_eq!(said("{=fixed(prop.depth, 2):upper}"), "1.75");
        // Words, 12 decimals and a division by nothing have no answer.
        assert_eq!(said("{=fixed(prop.material, 1)}"), "?");
        assert_eq!(said("{=fixed(prop.depth, prop.count * 4)}"), "?");
        assert_eq!(
            said("{=fixed(prop.invert / (prop.depth - 1.75), 1)}"),
            "?"
        );
    }

    #[test]
    fn quoted_text_may_hold_letters_beyond_ascii() {
        let values = pit();
        // 0.5 m is 500 mm.
        assert_eq!(
            format_label("{='Ø' & fixed(prop.width * 1000, 0) & 'mm'}", &values),
            "Ø500mm"
        );
        assert_eq!(
            format_label("{=replace('50 – 60', ' – ', ' to ')}", &values),
            "50 to 60"
        );
        assert!(check_label_template("{='Ø' & z}", LabelKind::Point).is_ok());
    }

    #[test]
    fn the_utility_plan_template_prints_a_range_one_depth_or_none() {
        // 0.05 and 0.3 are not exact in binary, but times 1000 they are within 1e-13 of 50
        // and 300, far inside the half that would change a whole number; 0.5 and 0.7 to one
        // decimal likewise.
        let template = SERVICE_TEMPLATE;
        // Two depths, 0.5 m and 0.7 m; 0.05 m is 50 mm; the long name and the dash go.
        let two = service(
            ("Endeavour Energy", "Electricity"),
            "PVC - Polyvinylchloride",
            Some(0.05),
            &[0.5, 0.7],
            "QL-B",
        );
        assert_eq!(
            format_label(template, &two),
            "Endeavour Energy - Electricity\nPVC Ø50mm\nDEPTH RANGE 0.5m-0.7m - QL.B"
        );
        // One depth: no maximum, and the range's branch, which reads it, is not taken.
        let one = service(
            ("Endeavour Energy", "Electricity"),
            "PVC - Polyvinylchloride",
            Some(0.3),
            &[0.7],
            "QL-B",
        );
        assert_eq!(
            format_label(template, &one),
            "Endeavour Energy - Electricity\nPVC Ø300mm\nAPPROX. DEPTH 0.7m - QL.B"
        );
        // No depth and no diameter: the size and the depth fall back to nothing, and the lines
        // stay; the bracketed part of the material goes.
        let none = service(
            ("Sydney Water", "Stormwater"),
            "Concrete (Incl Reinforced)",
            None,
            &[],
            "QL-D",
        );
        assert_eq!(
            format_label(template, &none),
            "Sydney Water - Stormwater\nConcrete\nQL.D"
        );
        // Checked as typed, for a leader and for a point label.
        assert!(check_leader_template(template).is_ok());
        assert!(check_label_template(template, LabelKind::Point).is_ok());
    }

    #[test]
    fn the_new_functions_and_comparisons_are_checked_as_they_are_typed() {
        // A property may be text, so it meets text by = and <>; a truth value takes a format.
        assert!(check_label_template("{=prop.material = 'PVC'}", LabelKind::Point).is_ok());
        assert!(
            check_label_template("{=if(prop.a <> 'x', prop.a, 'none'):upper}", LabelKind::Point)
                .is_ok()
        );
        assert!(check_label_template("{=z > 1:.0f}", LabelKind::Point).is_ok());
        assert!(check_label_template("{=bearing > bearing}", LabelKind::Segment).is_ok());

        let cases = [
            ("{=z = 'a'}", "= compares text with text or numbers with numbers"),
            ("{=layer = 1}", "layer is text beside a number"),
            ("{=layer < 'a'}", "< compares numbers only, and layer is text"),
            ("{=0 < z < 5}", "comparisons do not chain"),
            ("{=z == 1}", "'==' is written '='"),
            ("{=z != 1}", "'!=' is written '<>'"),
            ("{=z >}", "a value is missing at the end"),
            ("{=> z}", "a value is missing before '>'"),
            ("{=if(z > 1, 'a')}", "if takes three values"),
            ("{=first(z)}", "first takes two values or more"),
            ("{=before(layer)}", "before takes two values"),
            ("{=replace(layer, 'a')}", "replace takes three values"),
            ("{=upper(z, layer)}", "upper takes one value"),
            ("{=fixed(z, 10)}", "fixed writes a whole number of decimals from 0 to 9"),
            ("{=fixed(z, 1.5)}", "fixed writes a whole number of decimals from 0 to 9"),
            ("{=fixed(layer, 1)}", "layer is text, not a number"),
            ("{=fixed(z, 2):.3f}", "does not apply to text"),
            ("{=if(layer, 1, 2)}", "the condition of if is layer"),
            // A mistake in the branch, or the value, the stand-ins do not pick is found too.
            ("{=if(z < 2, z, layer * 2)}", "layer is text, not a number"),
            ("{=first(z, layer * 2)}", "layer is text, not a number"),
            ("{=pow(z, 2)}", "no function 'pow' (abs, sqrt, min, max, if, first"),
        ];
        for (template, said) in cases {
            let why = refusal(check_label_template(template, LabelKind::Point));
            assert!(why.contains(said), "{template}: {why}");
        }
        // An angle meets an angle only, compared as in a sum.
        let why = refusal(check_label_template("{=bearing > 90}", LabelKind::Segment));
        assert!(why.contains("an angle meets an angle only"), "{why}");
        let why = refusal(check_label_template("{=fixed(bearing, 2)}", LabelKind::Segment));
        assert!(why.contains("fixed takes no angle"), "{why}");
    }

    #[test]
    fn a_template_names_and_renames_the_values_read_inside_the_new_functions() {
        assert_eq!(
            template_fields("{=if(prop.a > 1, first(prop.b, prop.c), fixed(prop.d, 1))}"),
            vec!["prop.a", "prop.b", "prop.c", "prop.d"]
        );
        let rename = |name: &str| {
            (name == "surface.Ground").then(|| String::from("surface.Existing Ground"))
        };
        assert_eq!(
            rename_template_fields("{=first(surface.Ground, z) = 1}", &rename),
            "{=first(surface.Existing Ground, z) = 1}"
        );
    }
}
