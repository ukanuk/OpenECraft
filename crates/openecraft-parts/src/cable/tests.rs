use super::*;
use crate::Part;

fn one(min: f32, max: f32) -> Vec<ClampingRange> {
    vec![ClampingRange { count: 1, min, max }]
}

#[test]
fn typed_outer_diameter_and_clamping_range_round_trip_in_json() {
    let part = Part {
        number: "OWN.CBL".into(),
        outer_diameter: OuterDiameter {
            nominal: 8.2,
            plus: 0.3,
            minus: 0.2,
        },
        clamping_range: vec![
            ClampingRange { count: 2, min: 2.0, max: 2.0 },
            ClampingRange { count: 4, min: 6.0, max: 6.0 },
        ],
        ..Default::default()
    };
    let json = serde_json::to_string(&part).unwrap();
    assert!(
        json.contains("\"outer_diameter\"") && json.contains("\"clamping_range\""),
        "{json}"
    );
    let back: Part = serde_json::from_str(&json).unwrap();
    assert_eq!(
        (back.outer_diameter, back.clamping_range),
        (part.outer_diameter, part.clamping_range)
    );
    let empty = serde_json::to_string(&Part {
        number: "OWN.X".into(),
        ..Default::default()
    })
    .unwrap();
    assert!(
        !empty.contains("outer_diameter") && !empty.contains("clamping_range"),
        "{empty}"
    );
}

#[test]
fn an_old_part_file_without_the_typed_fields_still_loads() {
    let old = r#"{"number":"OWN.G","tech_data":"Clamping range min: 4\nClamping range max: 8"}"#;
    let part: Part = serde_json::from_str(old).unwrap();
    assert!(part.outer_diameter.is_empty() && part.clamping_range.is_empty());
    assert_eq!(part.clamping_ranges(), one(4.0, 8.0));
    let object = r#"{"number":"OWN.O","clamping_range":{"min":4,"max":8}}"#;
    assert_eq!(serde_json::from_str::<Part>(object).unwrap().clamping_range, one(4.0, 8.0));
    let cable: Part =
        serde_json::from_str(r#"{"number":"OWN.C","tech_data":"Outer diameter: 6.3 mm"}"#).unwrap();
    assert_eq!(cable.outer_diameter_mm(), Some(6.3));
}

#[test]
fn typed_values_win_over_the_technical_data() {
    let part = Part {
        tech_data: "Outer diameter: 6.3 mm\nClamping range min: 4\nClamping range max: 8".into(),
        outer_diameter: OuterDiameter {
            nominal: 7.0,
            ..Default::default()
        },
        clamping_range: one(5.0, 9.0),
        ..Default::default()
    };
    assert_eq!(part.outer_diameter_mm(), Some(7.0));
    assert_eq!(part.clamping_ranges(), one(5.0, 9.0));
}

#[test]
fn migrate_moves_the_technical_data_keys() {
    let mut part = Part {
        tech_data:
            "Outer diameter: 0.25 in\nClamping range min: 4\nClamping range max: 8 mm\nMaterial: PA"
                .into(),
        ..Default::default()
    };
    assert_eq!(part.migrate_cable_data(), 3);
    assert!((part.outer_diameter.nominal - 6.35).abs() < 1e-4);
    assert_eq!(part.clamping_range, one(4.0, 8.0));
    assert_eq!(part.tech_data, "Material: PA");
    assert_eq!(
        part.migrate_cable_data(),
        0,
        "a typed value is not overwritten"
    );
}

#[test]
fn clamping_notation_parses_and_prints_like_a_data_sheet() {
    // Notation examples, not catalog parts: icotek KT 2|2 gy 39935 (`2 x 2 - 2 mm`),
    // KT 4|6 gy 39932 (`4 x 6 - 6 mm`), KT 10 gy 41210 (`1 x 10 - 11 mm`).
    let text = "2 x 2 - 2 mm | 4 x 6 - 6 mm | 1 x 10 - 11 mm";
    let ranges = parse_clamping_text(text).unwrap();
    assert_eq!(
        ranges,
        vec![
            ClampingRange { count: 2, min: 2.0, max: 2.0 },
            ClampingRange { count: 4, min: 6.0, max: 6.0 },
            ClampingRange { count: 1, min: 10.0, max: 11.0 },
        ]
    );
    assert_eq!(clamping_text(&ranges), "2 x 2 - 2 mm | 4 x 6 - 6 mm | 1 x 10 - 11 mm");
    assert_eq!(parse_clamping_text("4 - 8 mm").unwrap(), one(4.0, 8.0));
    let inch = parse_clamping_text("1 x 0.16 in - 0.31 in").unwrap();
    assert!((inch[0].min - 4.064).abs() < 1e-3 && (inch[0].max - 7.874).abs() < 1e-3);
    // icotek KT-DT 5, part no. 41540: two differently sized openings of one grommet.
    let ktdt = parse_clamping_text("1 x 1 - 9.5 mm | 4 x 1 - 14.5 mm").unwrap();
    assert_eq!(ktdt, vec![ClampingRange { count: 1, min: 1.0, max: 9.5 }, ClampingRange { count: 4, min: 1.0, max: 14.5 }]);
    assert_eq!(clamping_text(&ktdt), "1 x 1 - 9.5 mm | 4 x 1 - 14.5 mm");
    // Lapp SKINTOP DIX-M CUT 53611008: four cables, min differs from max.
    let lapp = parse_clamping_text("4 x 6.5 - 9.0 mm").unwrap();
    assert_eq!(lapp, vec![ClampingRange { count: 4, min: 6.5, max: 9.0 }]);
    assert_eq!(clamping_text(&lapp), "4 x 6.5 - 9 mm");
    // A comma is a decimal comma; only `|` separates openings.
    assert_eq!(parse_clamping_text("1 x 1 - 9,5 mm | 4 x 1 - 14,5 mm").unwrap(), ktdt);
    assert_eq!(parse_clamping_text("4 x 6,5 - 9,0 mm").unwrap(), lapp);
    assert_eq!(parse_clamping_text("4 x 6,5 - 9 mm | 1 x 10 - 11 mm").unwrap(), vec![ClampingRange { count: 4, min: 6.5, max: 9.0 }, ClampingRange { count: 1, min: 10.0, max: 11.0 }]);
}

#[test]
fn a_cable_fits_when_some_opening_takes_its_diameter() {
    let part = Part {
        clamping_range: parse_clamping_text("2 x 2 - 2 mm | 4 x 6 - 6 mm").unwrap(),
        ..Default::default()
    };
    assert_eq!(part.fits_clamping(2.0), Some(true));
    assert_eq!(part.fits_clamping(6.0), Some(true));
    assert_eq!(part.fits_clamping(4.0), Some(false));
}
