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
}
