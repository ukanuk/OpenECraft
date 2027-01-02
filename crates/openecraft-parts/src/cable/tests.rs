use super::*;
use crate::Part;

fn s(v: &str) -> Option<String> {
    Some(v.to_string())
}

fn one(min: &str, max: &str) -> Vec<ClampingRange> {
    vec![ClampingRange { count: 1, min: min.into(), max: max.into(), unit: None }]
}

/// A diameter from its fields: nominal, plus, minus, min, max and the shared unit.
fn od(nominal: &str, plus: &str, minus: &str, min: &str, max: &str, unit: &str) -> OuterDiameter {
    OuterDiameter::from_fields([nominal, plus, minus, min, max], unit).unwrap_or_else(|e| panic!("{e:?}"))
}

fn ranges(text: &str) -> Vec<ClampingRange> {
    parse_clamping_text(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

/// stored -> JSON -> stored -> text, and the JSON itself.
fn round_trip(d: &OuterDiameter, json: &str, printed: &str) {
    let stored = serde_json::to_string(d).unwrap();
    assert_eq!(stored, json);
    let back: OuterDiameter = serde_json::from_str(&stored).unwrap();
    assert_eq!(&back, d);
    assert_eq!(outer_diameter_text(&back), printed);
}

#[test]
fn typed_outer_diameter_and_clamping_range_round_trip_in_json() {
    let part = Part {
        number: "OWN.CBL".into(),
        outer_diameter: od("8.2", "0.3", "0.2", "", "", "mm"),
        clamping_range: ranges("2 x 2 to 2 mm | 4 x 6 to 6 mm"),
        ..Default::default()
    };
    let json = serde_json::to_string(&part).unwrap();
    assert!(json.contains("outer_diameter\":{\"nominal\":\"8.2\",\"plus\":\"0.3\",\"minus\":\"0.2\",\"unit\":\"mm\"}"), "{json}");
    assert!(json.contains("clamping_range\":[{\"count\":2,\"min\":\"2\",\"max\":\"2\",\"unit\":\"mm\"}"), "{json}");
    let back: Part = serde_json::from_str(&json).unwrap();
    assert_eq!((back.outer_diameter, back.clamping_range), (part.outer_diameter, part.clamping_range));
    let empty = serde_json::to_string(&Part { number: "OWN.X".into(), ..Default::default() }).unwrap();
    assert!(!empty.contains("outer_diameter") && !empty.contains("clamping_range"), "{empty}");
}

#[test]
fn an_old_part_file_without_the_typed_fields_still_loads() {
    let old = r#"{"number":"OWN.G","tech_data":"Clamping range min: 4\nClamping range max: 8"}"#;
    let part: Part = serde_json::from_str(old).unwrap();
    assert!(part.outer_diameter.is_empty() && part.clamping_range.is_empty());
    assert_eq!(part.clamping_range_mm(), Some((4.0, 8.0)));
    let object = r#"{"number":"OWN.O","clamping_range":{"min":4,"max":8}}"#;
    assert_eq!(serde_json::from_str::<Part>(object).unwrap().clamping_range, one("4", "8"));
    let cable: Part = serde_json::from_str(r#"{"number":"OWN.C","tech_data":"Outer diameter: 6.3 mm"}"#).unwrap();
    assert_eq!(cable.outer_diameter_mm(), Some(6.3));
}

#[test]
fn an_earlier_typical_value_is_read_as_the_value() {
    // Earlier drafts of this format stored "approx. 5.8" as typical.
    let typ: OuterDiameter = serde_json::from_str(r#"{"typical":"5.8","unit":"mm"}"#).unwrap();
    assert_eq!(typ, od("5.8", "", "", "", "", "mm"));
    assert_eq!(outer_diameter_text(&typ), "5.8 mm");
    assert_eq!(serde_json::to_string(&typ).unwrap(), r#"{"nominal":"5.8","unit":"mm"}"#, "written back without typical");
    let number: OuterDiameter = serde_json::from_str(r#"{"typical":5.8,"unit":"mm"}"#).unwrap();
    assert_eq!(number.nominal, s("5.8"));
    // Both given: the nominal wins.
    let both: OuterDiameter = serde_json::from_str(r#"{"nominal":"6.0","typical":"5.8","unit":"mm"}"#).unwrap();
    assert_eq!(both, od("6.0", "", "", "", "", "mm"));
}

#[test]
fn typed_values_win_over_the_technical_data() {
    let part = Part {
        tech_data: "Outer diameter: 6.3 mm\nClamping range min: 4\nClamping range max: 8".into(),
        outer_diameter: od("7.0", "", "", "", "", "mm"),
        clamping_range: one("5", "9"),
        ..Default::default()
    };
    assert_eq!(part.outer_diameter_mm(), Some(7.0));
    assert_eq!(part.clamping_range_mm(), Some((5.0, 9.0)));
}

#[test]
fn migrate_moves_the_technical_data_keys_and_keeps_digits_and_unit() {
    let mut part = Part {
        tech_data: "Outer diameter: 0.25 in\nClamping range min: 4\nClamping range max: 8 mm\nMaterial: PA".into(),
        ..Default::default()
    };
    assert_eq!(part.migrate_cable_data(), 3);
    assert_eq!(part.outer_diameter, OuterDiameter { nominal: s("0.25"), unit: s("in"), ..Default::default() });
    assert_eq!(part.clamping_range, vec![ClampingRange { count: 1, min: "4".into(), max: "8".into(), unit: s("mm") }]);
    assert_eq!(part.tech_data, "Material: PA");
    assert_eq!(part.migrate_cable_data(), 0, "a typed value is not overwritten");
}

#[test]
fn real_data_sheet_examples_round_trip_with_their_printed_digits_and_unit() {
    // Belden 2412: nominal 0.224 in.
    round_trip(&od("0.224", "", "", "", "", "in"), r#"{"nominal":"0.224","unit":"in"}"#, "0.224 in");
    // Lapp ÖLFLEX 190 602002: nominal 6.4 mm.
    round_trip(&od("6.4", "", "", "", "", "mm"), r#"{"nominal":"6.4","unit":"mm"}"#, "6.4 mm");
    // Helukabel UNIPUR 18120: approx. 5.8 mm; stored as the value, without an approximate flag.
    round_trip(&od("5.8", "", "", "", "", "mm"), r#"{"nominal":"5.8","unit":"mm"}"#, "5.8 mm");
    // Prysmian BFOU(I) 20110639: 12.5 ± 0.8 mm.
    round_trip(&od("12.5", "0.8", "0.8", "", "", "mm"), r#"{"nominal":"12.5","plus":"0.8","minus":"0.8","unit":"mm"}"#, "12.5 ± 0.8 mm");
    // Molex 1210180467: 5,5 +/-0,2 mm; the decimal comma is kept.
    round_trip(&od("5,5", "0,2", "0,2", "", "", "mm"), r#"{"nominal":"5,5","plus":"0,2","minus":"0,2","unit":"mm"}"#, "5,5 ± 0,2 mm");
    // Molex 1210180032: 6,2 +0,2/-0 mm; the printed 0 is a real zero.
    round_trip(&od("6,2", "0,2", "0", "", "", "mm"), r#"{"nominal":"6,2","plus":"0,2","minus":"0","unit":"mm"}"#, "6,2 +0,2/0 mm");
    // Molex 1210180022: 5,1 +0,2/-0 mm.
    round_trip(&od("5,1", "0,2", "0", "", "", "mm"), r#"{"nominal":"5,1","plus":"0,2","minus":"0","unit":"mm"}"#, "5,1 +0,2/0 mm");
    // Helukabel HELUTHERM 400 50901: 2.1 - 2.6 mm, limits without a nominal.
    round_trip(&od("", "", "", "2.1", "2.6", "mm"), r#"{"min":"2.1","max":"2.6","unit":"mm"}"#, "2.1 to 2.6 mm");
    // igus CF880.05.12: max. 8.5 mm.
    round_trip(&od("", "", "", "", "8.5", "mm"), r#"{"max":"8.5","unit":"mm"}"#, "≤ 8.5 mm");
    // Heraeus gold bonding wire: 15 µm ± 1 µm and 0.60 mil ± 0.04 mil (matching units stay compact in shared `unit`).
    round_trip(&od("15 µm", "1 µm", "1 µm", "", "", ""), r#"{"nominal":"15","plus":"1","minus":"1","unit":"µm"}"#, "15 ± 1 µm");
    round_trip(&od("0.60", "0.04", "0.04", "", "", "mil"), r#"{"nominal":"0.60","plus":"0.04","minus":"0.04","unit":"mil"}"#, "0.60 ± 0.04 mil");
    // Mixed units: shared `unit` holds the primary unit; only the differing number carries its own unit.
    let mixed = od("15 mm", "1 µm", "1 µm", "", "", "");
    round_trip(&mixed, r#"{"nominal":"15","plus":"1 µm","minus":"1 µm","unit":"mm"}"#, "15 mm ± 1 µm");
    assert!((mixed.min_mm().unwrap() - 14.999).abs() < 1e-9 && (mixed.max_mm().unwrap() - 15.001).abs() < 1e-9);
    assert!((mixed.nominal_mm().unwrap() - 15.0).abs() < 1e-9 && (mixed.plus_mm().unwrap() - 0.001).abs() < 1e-9);
    assert!(OuterDiameter::from_fields(["0.60 mil ± 0.04 mil", "", "", "", ""], "").is_err(), "notation is not split apart");
    let heraeus = od("0.60", "0.04", "0.04", "", "", "mil");
    assert!((heraeus.nominal_mm().unwrap() - 0.01524).abs() < 1e-9 && (heraeus.min_mm().unwrap() - 0.014224).abs() < 1e-9);
}

#[test]
fn the_number_and_unit_parser_reads_one_number_and_keeps_its_digits() {
    let p = |t: &str| parse_number_unit(t).unwrap().map(|n| (n.digits, n.unit));
    assert_eq!(p(""), None);
    assert_eq!(p("   "), None);
    assert_eq!(p("8.2"), Some(("8.2".into(), None)));
    assert_eq!(p(" 8.20 mm "), Some(("8.20".into(), Some("mm".into()))), "trailing zeros kept");
    assert_eq!(p("5,5"), Some(("5,5".into(), None)), "decimal comma kept");
    assert_eq!(p(".5 mm"), Some((".5".into(), Some("mm".into()))), "leading dot kept, not read as 5");
    assert_eq!(p(",5"), Some((",5".into(), None)));
    assert_eq!(p("0.224 IN"), Some(("0.224".into(), Some("IN".into()))), "unit case does not matter, kept as typed");
    assert_eq!(p("15µm"), Some(("15".into(), Some("µm".into()))));
    assert_eq!(p("0.60 mil"), Some(("0.60".into(), Some("mil".into()))));
    assert_eq!(p("0.25 \""), Some(("0.25".into(), Some("\"".into()))));
    for bad in ["8.", "5,", ".", "8.2 ± 0.3 mm", "2.1 to 2.6 mm", "-1", "+1", "approx. 5.8 mm", "typ. 5.8", "8.2 mm (7.9 - 8.5 mm)", "1/2 in", "8,2,1", "1.2.3", "abc"] {
        assert_eq!(parse_number_unit(bad), Err(NumberError::NotANumber), "{bad}");
    }
    assert_eq!(parse_number_unit("8 nm"), Err(NumberError::UnknownUnit("nm".into())));
    assert_eq!(parse_number_unit("8 kg"), Err(NumberError::UnknownUnit("kg".into())));
    // Leading dot values convert correctly.
    let d = od(".5", "", "", "", "", "mm");
    assert_eq!(d.nominal_mm(), Some(0.5));
    assert_eq!(od(",5", "", "", "", "", "").nominal_mm(), Some(0.5));
}

#[test]
fn fields_keep_a_unit_per_number_only_when_units_differ() {
    let d = od("15 mm", "1 µm", "", "", "", "");
    assert_eq!(d, OuterDiameter { nominal: s("15"), plus: s("1 µm"), unit: s("mm"), ..Default::default() });
    assert_eq!(d.fields(), ["15", "1 µm", "", "", "", "mm"].map(String::from));
    // The shared unit field wins over the units typed next to numbers.
    let d = od("15", "1 µm", "1 µm", "", "", "mm");
    assert_eq!(d.unit, s("mm"));
    assert_eq!(d.plus, s("1 µm"));
    // Same unit written differently is the same unit.
    let d = od("15 um", "1 µm", "", "", "", "");
    assert_eq!(d.plus, s("1"));
    assert!(OuterDiameter::from_fields(["8.2", "", "", "", ""], "nm").is_err());
    assert!(OuterDiameter::from_fields(["8.2 ± 0.3", "", "", "", ""], "").is_err());
}

#[test]
fn outer_diameter_display_writes_the_deviation_style() {
    let cases = [
        (od("8.2", "0.3", "0.3", "", "", "mm"), "8.2 ± 0.3 mm"),
        (od("8.2", "0.4", "0.2", "", "", "mm"), "8.2 +0.4/\u{2212}0.2 mm"),
        (od("", "", "", "6.6", "8.2", "mm"), "6.6 to 8.2 mm"),
        (od("", "", "", "6,6", "", "mm"), "≥ 6,6 mm"),
        (od("8.2", "0.3", "", "", "", "mm"), "8.2 +0.3 mm"),
        (od("8.2", "", "0.2", "", "", "mm"), "8.2 \u{2212}0.2 mm"),
        (od("8.2", "0.3", "0", "", "", "mm"), "8.2 +0.3/0 mm"),
    ];
    for (d, printed) in cases {
        assert_eq!(outer_diameter_text(&d), printed);
    }
    // Limits in mm, for checks: deviations give the band, units are converted.
    let m = od("6,2", "0,2", "0", "", "", "mm");
    assert!((m.min_mm().unwrap() - 6.2).abs() < 1e-9 && (m.max_mm().unwrap() - 6.4).abs() < 1e-9);
    let um = od("15", "1", "1", "", "", "µm");
    assert!((um.min_mm().unwrap() - 0.014).abs() < 1e-9 && (um.max_mm().unwrap() - 0.016).abs() < 1e-9);
    // No value: no single diameter, and no midpoint or single limit is invented.
    let limits_only = Part { outer_diameter: od("", "", "", "2.1", "2.6", "mm"), tech_data: "Outer diameter: 6.3 mm".into(), ..Default::default() };
    assert_eq!(limits_only.outer_diameter_mm(), None, "a typed diameter without a value gives no single value");
    let limits_alone = Part { outer_diameter: od("", "", "", "", "8.5", "mm"), ..Default::default() };
    assert_eq!(limits_alone.outer_diameter_mm(), None);
    let inch = Part { outer_diameter: od("0.224", "", "", "", "", "in"), ..Default::default() };
    assert!((inch.outer_diameter_mm().unwrap() - 5.6896).abs() < 1e-4);
}

#[test]
fn clamping_ranges_keep_a_unit_per_number_only_when_units_differ() {
    // Mixed units in one opening: primary unit in shared `unit`, differing number carries its own unit.
    let mixed = ranges("1 × 0.5 in to 20 mm");
    assert_eq!(serde_json::to_string(&mixed).unwrap(), r#"[{"min":"0.5","max":"20 mm","unit":"in"}]"#);
    assert_eq!(clamping_text(&mixed), "1 × 0.5 in to 20 mm");
    assert!((mixed[0].min_mm().unwrap() - 12.7).abs() < 1e-9 && (mixed[0].max_mm().unwrap() - 20.0).abs() < 1e-9);
    assert_eq!(ranges(&clamping_text(&mixed)), mixed);
    // Matching units repeated after each number collapse to the compact shared `unit`.
    let twice = ranges("4 × 6.5 mm to 9.0 mm");
    assert_eq!(serde_json::to_string(&twice).unwrap(), r#"[{"count":4,"min":"6.5","max":"9.0","unit":"mm"}]"#);
    assert_eq!(clamping_text(&twice), "4 × 6.5 to 9.0 mm");
    let shared = ranges("4 × 6.5 to 9.0 mm");
    assert_eq!(shared, twice);
    let row = ClampingRange::from_fields("4", "6.5", "9.0", "mm").unwrap();
    assert_eq!(row, shared[0]);
    assert_eq!(row.fields(), ["4", "6.5", "9.0", "mm"].map(String::from));
    assert!(ClampingRange::from_fields("0", "6.5", "9.0", "mm").is_err());
    assert!(ClampingRange::from_fields("1", "6.5 to 9", "9.0", "mm").is_err());
}

#[test]
fn clamping_notation_parses_and_prints_like_a_data_sheet() {
    // Notation examples, not catalog parts: icotek KT 2|2 gy 39935, KT 4|6 gy 39932, KT 10 gy 41210.
    let text = "2 x 2 to 2 mm | 4 x 6 to 6 mm | 1 x 10 to 11 mm";
    let r = ranges(text);
    assert_eq!(
        r,
        vec![
            ClampingRange { count: 2, min: "2".into(), max: "2".into(), unit: s("mm") },
            ClampingRange { count: 4, min: "6".into(), max: "6".into(), unit: s("mm") },
            ClampingRange { count: 1, min: "10".into(), max: "11".into(), unit: s("mm") },
        ]
    );
    assert_eq!(clamping_text(&r), "2 × 2 to 2 mm | 4 × 6 to 6 mm | 1 × 10 to 11 mm");
    assert_eq!(ranges("4 to 8 mm"), vec![ClampingRange { count: 1, min: "4".into(), max: "8".into(), unit: s("mm") }]);
    let inch = ranges("1 x 0.16 to 0.31 in");
    assert!((inch[0].min_mm().unwrap() - 4.064).abs() < 1e-9 && (inch[0].max_mm().unwrap() - 7.874).abs() < 1e-9);
    // Lapp SKINTOP DIX-M CUT 53611008: four cables, min differs from max; 9.0 keeps its zero.
    let lapp = ranges("4 x 6.5 to 9.0 mm");
    assert_eq!(clamping_text(&lapp), "4 × 6.5 to 9.0 mm");
    // icotek 39935: 2 × 2 to 2 mm.
    assert_eq!(clamping_text(&ranges("2 × 2 to 2 mm")), "2 × 2 to 2 mm");
    // A comma is a decimal comma and is kept; only `|` separates openings.
    let comma = ranges("1 x 1 to 9,5 mm | 4 x 1 to 14,5 mm");
    assert_eq!(clamping_text(&comma), "1 × 1 to 9,5 mm | 4 × 1 to 14,5 mm");
    assert_eq!(ranges("4 x 6,5 to 9,0 mm")[0].max, "9,0");
    assert_eq!(parse_clamping_text(""), Ok(Vec::new()));
    for bad in ["4 x 6.5 - 9.0 mm", "4 - 8 mm", "2 x 2 to 2 mm; 4 x 6 to 6 mm", "2 x 2 to 2 mm |", "about", "4 × 6.5 to"] {
        assert!(parse_clamping_text(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_cable_fits_when_some_opening_takes_its_diameter() {
    let part = Part { clamping_range: ranges("2 x 2 to 2 mm | 4 x 6 to 6 mm"), ..Default::default() };
    assert_eq!(part.fits_clamping(2.0), Some(true));
    assert_eq!(part.fits_clamping(6.0), Some(true));
    assert_eq!(part.fits_clamping(4.0), Some(false));
}

#[test]
fn the_clamping_notation_reads_localized_range_words_and_the_display_can_translate_to() {
    for text in ["4 × 6.5 bis 9.0 mm", "4 × 6.5 à 9.0 mm", "4 x 6.5 a 9.0 mm", "4 x 6.5 TO 9.0 mm"] {
        assert_eq!(clamping_text(&ranges(text)), "4 × 6.5 to 9.0 mm", "{text}");
    }
    assert_eq!(with_range_word("2.1 to 2.6 mm", "bis"), "2.1 bis 2.6 mm");
    assert_eq!(with_range_word("1 × 1 to 9.5 mm | 4 × 1 to 14.5 mm", "à"), "1 × 1 à 9.5 mm | 4 × 1 à 14.5 mm");
    assert_eq!(with_range_word("12.5 ± 0.8 mm", "bis"), "12.5 ± 0.8 mm");
}
