use super::*;
use crate::Part;

#[test]
fn typed_outer_diameter_and_clamping_range_round_trip_in_json() {
    let part = Part {
        number: "OWN.CBL".into(),
        outer_diameter: OuterDiameter {
            nominal: 8.2,
            plus: 0.3,
            minus: 0.2,
        },
        clamping_range: ClampingRange { min: 4.0, max: 8.0 },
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
    assert_eq!(part.clamping_range_mm(), Some((4.0, 8.0)));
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
        clamping_range: ClampingRange { min: 5.0, max: 9.0 },
        ..Default::default()
    };
    assert_eq!(part.outer_diameter_mm(), Some(7.0));
    assert_eq!(part.clamping_range_mm(), Some((5.0, 9.0)));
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
    assert_eq!(part.clamping_range, ClampingRange { min: 4.0, max: 8.0 });
    assert_eq!(part.tech_data, "Material: PA");
    assert_eq!(
        part.migrate_cable_data(),
        0,
        "a typed value is not overwritten"
    );
}
