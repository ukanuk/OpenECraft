use super::*;
use crate::Part;

fn metric(size: &str, pitch: f32, gender: ThreadGender) -> Thread {
    Thread {
        standard: ThreadStandard::Metric,
        size: size.into(),
        pitch,
        length: 0.0,
        gender,
    }
}

#[test]
fn designations_parse_and_print_canonically() {
    let npt = parse_thread_text("1/2\" NPT", ThreadGender::External).unwrap();
    assert_eq!(
        (npt.standard, npt.size.as_str(), npt.pitch, npt.gender),
        (ThreadStandard::Npt, "1/2", 14.0, ThreadGender::External)
    );
    assert_eq!(npt.designation(), "1/2\" NPT");
    let npt_tpi = parse_thread_text("1/2-14 NPT", ThreadGender::Internal).unwrap();
    assert_eq!(
        (npt_tpi.size.as_str(), npt_tpi.pitch, npt_tpi.gender),
        ("1/2", 14.0, ThreadGender::Internal)
    );
    assert_eq!(npt_tpi.designation(), "1/2\" NPT");
    let metric = parse_thread_text("M20x1.5", ThreadGender::External).unwrap();
    assert_eq!((metric.size.as_str(), metric.pitch), ("20", 1.5));
    assert_eq!(metric.designation(), "M20x1.5");
    assert_eq!(
        parse_thread_text("M20 x 1.5", ThreadGender::External)
            .unwrap()
            .designation(),
        "M20x1.5"
    );
    let pg = parse_thread_text("PG 13.5", ThreadGender::External).unwrap();
    assert_eq!(
        (pg.standard, pg.size.as_str(), pg.pitch),
        (ThreadStandard::Pg, "13.5", 18.0)
    );
    assert_eq!(pg.designation(), "PG 13.5");
}

#[test]
fn thread_text_keeps_gender_and_length() {
    let thread = parse_thread_text("M20x1.5 external 8 mm", ThreadGender::Internal).unwrap();
    assert_eq!(
        (thread.gender, thread.length),
        (ThreadGender::External, 8.0)
    );
    assert_eq!(thread.text(), "M20x1.5 external 8 mm");
    let inch = parse_thread_text("1/2\" NPT internal 0.5 in", ThreadGender::External).unwrap();
    assert_eq!(inch.gender, ThreadGender::Internal);
    assert!((inch.length - 12.7).abs() < 1e-3);
}

#[test]
fn lists_round_trip_with_pipe_separators() {
    let threads = parse_threads_text("M20x1.5 external | M20x1.5 internal 10 mm").unwrap();
    assert_eq!(threads.len(), 2);
    assert_eq!(
        threads_text(&threads),
        "M20x1.5 external | M20x1.5 internal 10 mm"
    );
    let hubs = parse_hubs_text("2 x 1/2\" NPT | 1 x M20x1.5 internal").unwrap();
    assert_eq!(hubs[0].count, 2);
    assert_eq!(hubs[0].thread.gender, ThreadGender::Internal);
    assert_eq!(
        hubs_text(&hubs),
        "2 x 1/2\" NPT internal | 1 x M20x1.5 internal"
    );
}

#[test]
fn typed_threads_and_hubs_round_trip_in_json() {
    let part = Part {
        number: "OWN.G".into(),
        threads: parse_threads_text("M20x1.5 external").unwrap(),
        hubs: parse_hubs_text("2 x 1/2\" NPT internal").unwrap(),
        ..Default::default()
    };
    let json = serde_json::to_string(&part).unwrap();
    assert!(
        json.contains("\"threads\"") && json.contains("\"hubs\""),
        "{json}"
    );
    let back: Part = serde_json::from_str(&json).unwrap();
    assert_eq!((back.threads, back.hubs), (part.threads, part.hubs));
    let empty = serde_json::to_string(&Part {
        number: "OWN.X".into(),
        ..Default::default()
    })
    .unwrap();
    assert!(
        !empty.contains("threads") && !empty.contains("hubs"),
        "{empty}"
    );
}

#[test]
fn an_old_part_file_without_threads_still_loads() {
    let old = r#"{"number":"OWN.G","tech_data":"Clamping range min: 4"}"#;
    let part: Part = serde_json::from_str(old).unwrap();
    assert!(part.threads.is_empty() && part.hubs.is_empty());
}

#[test]
fn migrate_moves_thread_and_hub_lines() {
    let mut part = Part {
        tech_data: "Thread: M20x1.5 external\nHubs: 2 x 1/2\" NPT internal\nMaterial: PA".into(),
        ..Default::default()
    };
    assert_eq!(part.migrate_thread_data(), 2);
    assert_eq!(
        part.threads,
        parse_threads_text("M20x1.5 external").unwrap()
    );
    assert_eq!(part.hubs[0].count, 2);
    assert_eq!(part.tech_data, "Material: PA");
    assert_eq!(
        part.migrate_thread_data(),
        0,
        "a typed value is not overwritten"
    );
}

#[test]
fn a_gland_mates_with_a_hub_of_the_same_thread() {
    let gland = Part {
        threads: vec![metric("20", 1.5, ThreadGender::External)],
        ..Default::default()
    };
    let locknut = Part {
        threads: vec![metric("20", 1.5, ThreadGender::Internal)],
        ..Default::default()
    };
    let enclosure = Part {
        hubs: vec![Hub {
            thread: metric("20", 1.5, ThreadGender::Internal),
            count: 4,
        }],
        ..Default::default()
    };
    let other = metric("25", 1.5, ThreadGender::Internal);
    assert_eq!(gland.fits_thread(&locknut.threads[0]), Some(true));
    assert_eq!(gland.fits_thread(&other), Some(false));
    assert_eq!(
        gland.fits_thread(&metric("20", 1.5, ThreadGender::External)),
        Some(false)
    );
    assert_eq!(gland.fits_hubs_of(&enclosure), Some(true));
    assert_eq!(locknut.fits_hubs_of(&enclosure), Some(false));
    assert_eq!(Part::default().fits_hubs_of(&enclosure), None);
    let npt = parse_thread_text("1/2\" NPT external", ThreadGender::External).unwrap();
    let npt_hub = parse_thread_text("1/2-14 NPT internal", ThreadGender::Internal).unwrap();
    assert!(npt.mates(&npt_hub));
}
