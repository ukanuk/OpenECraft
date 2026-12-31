//! Typed cable dimensions of a part: the outer diameter of a cable, and the clamping
//! range of a gland, clamp or grommet. Values are millimetres. Older parts keep the same
//! numbers as `Key: value` lines of the technical data; [`crate::Part::outer_diameter_mm`]
//! and [`crate::Part::clamping_ranges`] read either.

use crate::{length_mm, Part};
use serde::{Deserialize, Deserializer, Serialize};

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

fn count_one() -> u32 {
    1
}

fn is_one(v: &u32) -> bool {
    *v == 1
}

/// Keys of the technical data that the typed cable fields replace.
pub const CABLE_KEYS: [&str; 3] = ["Outer diameter", "Clamping range min", "Clamping range max"];

/// Outer diameter of a cable, mm: a nominal size, a minimum and a maximum, each
/// optional. Zero means not known, as for the cross-section limits of a
/// [connection point](crate::ConnectionPoint).
///
/// Cable data sheets give the outer diameter as a nominal only ("approx. 8.2 mm"), as a
/// nominal with a tolerance ("8.2 ± 0.3 mm", "8.2 +0.4/-0.2 mm"), as limits without a
/// nominal ("6.6 - 8.2 mm") or as a maximum only ("max. 8.5 mm"). All of these are
/// stored as they are. [parse_outer_diameter_text] reads them and
/// [outer_diameter_text] writes them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OuterDiameter {
    /// Nominal outer diameter, mm; 0 = not known.
    #[serde(skip_serializing_if = "is_zero")]
    pub nominal: f32,
    /// Smallest outer diameter, mm; 0 = not known.
    #[serde(skip_serializing_if = "is_zero")]
    pub min: f32,
    /// Largest outer diameter, mm; 0 = not known.
    #[serde(skip_serializing_if = "is_zero")]
    pub max: f32,
}

impl OuterDiameter {
    /// Whether every value is at its default.
    pub fn is_empty(&self) -> bool {
        self.nominal == 0.0 && self.min == 0.0 && self.max == 0.0
    }

    /// Lower end of the diameter band, mm: the minimum, otherwise the nominal
    /// (0 when neither is known).
    pub fn min(self) -> f32 {
        if self.min > 0.0 { self.min } else { self.nominal }
    }

    /// Upper end of the diameter band, mm: the maximum, otherwise the nominal
    /// (0 when neither is known).
    pub fn max(self) -> f32 {
        if self.max > 0.0 { self.max } else { self.nominal }
    }
}

/// Millimetres without binary rounding noise (0.001 mm).
fn round_mm(v: f32) -> f32 {
    (v * 1000.0).round() / 1000.0
}

/// A length in mm from one number with an optional unit; "None" for text that is
/// not just a length.
fn od_mm(text: &str) -> Option<f32> {
    let text = text.trim();
    let digits = text.chars().take_while(|c| c.is_ascii_digit() || *c == '.').count();
    if digits == 0 {
        return None;
    }
    let unit = text[digits..].trim().to_ascii_lowercase();
    if !matches!(unit.as_str(), "" | "mm" | "cm" | "m" | "km" | "in" | "ft" | "\"") {
        return None;
    }
    length_mm(text).filter(|v| v.is_finite() && *v > 0.0)
}

/// The outer diameter from data-sheet text: "8.2 mm", "8.2 ± 0.3 mm",
/// "8.2 +/- 0.3 mm", "8.2 +0.4/-0.2 mm", "8.2 +0.3 mm", "8.2 −0.2 mm",
/// "6.6 - 8.2 mm", "6.6 … 8.2 mm", "≤ 8.5 mm", "≥ 6.6 mm", "max. 8.5 mm",
/// "min. 6.6 mm". A tolerance is stored as the minimum and maximum around the
/// nominal. A comma is a decimal comma. Empty text is an empty diameter; text that
/// is none of these is "None".
pub fn parse_outer_diameter_text(text: &str) -> Option<OuterDiameter> {
    let mut t = text.trim().replace(',', ".").replace('\u{2212}', "-");
    if t.is_empty() {
        return Some(OuterDiameter::default());
    }
    // A unit written once at the end ("0.25 ± 0.01 in") holds for every number.
    let unit = ["km", "cm", "mm", "ft", "in", "m", "\""].into_iter().find(|u| t.to_ascii_lowercase().ends_with(u)).unwrap_or("");
    let with_unit = |s: &str| {
        let s = s.trim();
        if s.chars().last().is_some_and(|c| c.is_ascii_digit()) { format!("{s} {unit}") } else { s.to_string() }
    };
    for prefix in ["approx.", "approx", "ca.", "~", "Ø", "ø"] {
        if let Some(rest) = t.strip_prefix(prefix) {
            t = rest.trim_start().to_string();
        }
    }
    // One limit: "≤ 8.5 mm", "<= 8.5 mm", "max. 8.5 mm", "≥ 6.6 mm", "min. 6.6 mm".
    for (words, is_max) in [(["≤", "<=", "maximum", "max"].as_slice(), true), (["≥", ">=", "minimum", "min"].as_slice(), false)] {
        for word in words {
            let Some(rest) = t.strip_prefix(word) else { continue };
            if word.chars().all(char::is_alphabetic) && rest.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
                continue;
            }
            let rest = rest.trim_start_matches(['.', ':', '=']).trim_start();
            let v = od_mm(&with_unit(rest))?;
            return Some(if is_max { OuterDiameter { max: v, ..Default::default() } } else { OuterDiameter { min: v, ..Default::default() } });
        }
    }
    // Nominal with a symmetric tolerance.
    for sep in ["±", "+/-", "-/+"] {
        if let Some((nominal, tol)) = t.split_once(sep) {
            let nominal = od_mm(&with_unit(nominal))?;
            let tol = od_mm(&with_unit(tol))?;
            return Some(OuterDiameter { nominal, min: round_mm(nominal - tol), max: round_mm(nominal + tol) });
        }
    }
    // Nominal with an asymmetric tolerance: "8.2 +0.4/-0.2 mm".
    if let Some((nominal, rest)) = t.split_once('+') {
        if let Some((plus, minus)) = rest.split_once('/') {
            let nominal = od_mm(&with_unit(nominal))?;
            let plus = od_mm(&with_unit(plus))?;
            let minus = od_mm(&with_unit(minus.trim().trim_start_matches('-')))?;
            return Some(OuterDiameter { nominal, min: round_mm(nominal - minus), max: round_mm(nominal + plus) });
        }
        // Nominal with an upper limit only: "8.2 +0.3 mm".
        let nominal = od_mm(&with_unit(nominal))?;
        let plus = od_mm(&with_unit(rest))?;
        return Some(OuterDiameter { nominal, min: 0.0, max: round_mm(nominal + plus) });
    }
    // Nominal with a lower limit only: "8.2 −0.2 mm" or "8.2 -0.2 mm" (no space after the minus).
    if let Some(i) = t.char_indices().skip(1).find(|&(i, c)| c == '-' && !t[i + 1..].starts_with(char::is_whitespace)).map(|(i, _)| i) {
        let nominal = od_mm(&with_unit(&t[..i]))?;
        let minus = od_mm(&with_unit(&t[i + 1..]))?;
        return Some(OuterDiameter { nominal, min: round_mm(nominal - minus), max: 0.0 });
    }
    // Limits without a nominal.
    for sep in ["…", "...", " - ", " – ", "-", "–"] {
        if let Some((min, max)) = t.split_once(sep) {
            let (min, max) = (od_mm(&with_unit(min))?, od_mm(&with_unit(max))?);
            return Some(OuterDiameter { min, max, ..Default::default() });
        }
    }
    Some(OuterDiameter { nominal: od_mm(&with_unit(&t))?, ..Default::default() })
}

/// A deviation in mm: rounded to 0.001 mm, without trailing zeros.
fn deviation(v: f32) -> String {
    let s = format!("{:.3}", round_mm(v));
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// The outer diameter in the ISO 129 / ASME deviation style: "8.2 mm" (nominal
/// only), "8.2 ± 0.3 mm" (symmetric), "8.2 +0.4/−0.2 mm" (asymmetric),
/// "6.6 … 8.2 mm" (limits without a nominal), "≤ 8.5 mm" or "≥ 6.6 mm" (one
/// limit), "8.2 +0.3 mm" or "8.2 −0.2 mm" (nominal and one limit). Empty when
/// nothing is known.
pub fn outer_diameter_text(d: OuterDiameter) -> String {
    let known = |v: f32| v.is_finite() && v > 0.0;
    let (nominal, min, max) = (known(d.nominal), known(d.min), known(d.max));
    match (nominal, min, max) {
        (true, false, false) => format!("{} mm", d.nominal),
        (false, true, true) => format!("{} … {} mm", d.min, d.max),
        (false, false, true) => format!("≤ {} mm", d.max),
        (false, true, false) => format!("≥ {} mm", d.min),
        (true, true, true) => {
            let (plus, minus) = (round_mm(d.max - d.nominal), round_mm(d.nominal - d.min));
            if plus == minus {
                format!("{} ± {} mm", d.nominal, deviation(plus))
            } else {
                format!("{} +{}/\u{2212}{} mm", d.nominal, deviation(plus), deviation(minus))
            }
        }
        (true, false, true) => format!("{} +{} mm", d.nominal, deviation(d.max - d.nominal)),
        (true, true, false) => format!("{} \u{2212}{} mm", d.nominal, deviation(d.nominal - d.min)),
        (false, false, false) => String::new(),
    }
}

/// One opening of a cable gland, clamp or grommet: how many cables it takes and the
/// outer-diameter window of each, mm. Written like a data sheet: `2 x 2 - 2 mm`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClampingRange {
    /// How many cables of this size the opening takes. Missing in a file means 1.
    #[serde(default = "count_one", skip_serializing_if = "is_one")]
    pub count: u32,
    /// Smallest cable outer diameter the opening takes, mm.
    pub min: f32,
    /// Largest cable outer diameter the opening takes, mm.
    pub max: f32,
}

impl Default for ClampingRange {
    fn default() -> Self {
        Self { count: 1, min: 0.0, max: 0.0 }
    }
}

impl ClampingRange {
    /// Whether both ends are at their default.
    pub fn is_empty(&self) -> bool {
        self.min == 0.0 && self.max == 0.0
    }

    /// Whether a cable of `diameter` mm fits this opening.
    pub fn contains(self, diameter: f32) -> bool {
        diameter >= self.min && diameter <= self.max
    }

    /// Width of the opening, mm.
    pub fn span(self) -> f32 {
        self.max - self.min
    }
}

/// Reads a list of openings, or one older `{min, max}` object as a single opening.
pub fn clamping_ranges_from<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<ClampingRange>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        Many(Vec<ClampingRange>),
        One(ClampingRange),
    }
    Ok(match Option::<OneOrMany>::deserialize(deserializer)? {
        None => Vec::new(),
        Some(OneOrMany::Many(v)) => v,
        Some(OneOrMany::One(r)) => vec![r],
    })
}

/// The manufacturer notation of `ranges`: `2 x 2 - 2 mm | 4 x 6 - 6 mm`. Several
/// openings are separated by ` | `, as on icotek data sheets.
pub fn clamping_text(ranges: &[ClampingRange]) -> String {
    ranges
        .iter()
        .filter(|r| !r.is_empty())
        .map(|r| format!("{} x {} - {} mm", r.count.max(1), r.min, r.max))
        .collect::<Vec<_>>()
        .join(" | ")
}

/// Openings from the manufacturer notation, or from a bare `min - max` window (count 1).
/// Several openings are separated by `|`, `;` or a line break. A comma is always a
/// decimal comma (`4 x 6,5 - 9 mm`). Empty text is an empty list.
pub fn parse_clamping_text(text: &str) -> Option<Vec<ClampingRange>> {
    let text = text.trim();
    if text.is_empty() {
        return Some(Vec::new());
    }
    let mut out = Vec::new();
    for piece in text.split(['|', ';', '\n']) {
        let piece = piece.trim();
        if piece.is_empty() {
            continue;
        }
        out.push(parse_one_range(piece)?);
    }
    (!out.is_empty()).then_some(out)
}

fn parse_one_range(text: &str) -> Option<ClampingRange> {
    let (count, rest) = split_count(text);
    let (min, max) = split_window(rest)?;
    let min = length_mm(min).filter(|v| v.is_finite())?;
    let max = length_mm(max).filter(|v| v.is_finite())?;
    Some(ClampingRange { count, min, max })
}

fn split_count(text: &str) -> (u32, &str) {
    let text = text.trim();
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return (1, text);
    }
    let rest = text[digits..].trim_start();
    let Some(after) = rest.strip_prefix(['x', 'X']) else {
        return (1, text);
    };
    match text[..digits].parse::<u32>() {
        Ok(n) if n >= 1 => (n, after.trim_start()),
        _ => (1, text),
    }
}

fn split_window(text: &str) -> Option<(&str, &str)> {
    let text = text.trim();
    for sep in [" - ", " – ", "-", "–"] {
        if let Some((min, max)) = text.split_once(sep) {
            let (min, max) = (min.trim(), max.trim());
            if !min.is_empty() && !max.is_empty() {
                return Some((min, max));
            }
        }
    }
    None
}

/// Millimetres of a technical-data line: the typed mounting parser (`6,3 mm`), otherwise a
/// number with an optional `mm` suffix as older gland data wrote it (`4`).
fn tech_mm(part: &Part, key: &str) -> Option<f32> {
    let value = part.tech_value(key)?;
    length_mm(value)
        .or_else(|| part.dimension_mm(key))
        .filter(|v| v.is_finite())
}

impl Part {
    /// Outer diameter in mm: the typed nominal, otherwise the technical data
    /// `Outer diameter`. Limits without a nominal give no single diameter.
    pub fn outer_diameter_mm(&self) -> Option<f32> {
        let nominal = self.outer_diameter.nominal;
        if nominal.is_finite() && nominal > 0.0 {
            Some(nominal)
        } else {
            tech_mm(self, "Outer diameter").filter(|d| *d > 0.0)
        }
    }

    /// Openings of the clamping range: the typed list, otherwise one opening of count 1
    /// from the technical data keys `Clamping range min` / `max`.
    pub fn clamping_ranges(&self) -> Vec<ClampingRange> {
        if !self.clamping_range.is_empty() {
            self.clamping_range.iter().copied().filter(|r| r.min.is_finite() && r.max.is_finite()).collect()
        } else if let (Some(min), Some(max)) = (tech_mm(self, "Clamping range min"), tech_mm(self, "Clamping range max")) {
            vec![ClampingRange { count: 1, min, max }]
        } else {
            Vec::new()
        }
    }

    /// First opening as min / max, for callers that still show one window.
    pub fn clamping_range_mm(&self) -> Option<(f32, f32)> {
        self.clamping_ranges().first().map(|r| (r.min, r.max))
    }

    /// Whether a cable of `diameter` mm fits some opening. `None` when the part has no range.
    pub fn fits_clamping(&self, diameter: f32) -> Option<bool> {
        let ranges = self.clamping_ranges();
        (!ranges.is_empty()).then(|| ranges.iter().any(|r| r.contains(diameter)))
    }

    /// Moves `Outer diameter` and `Clamping range min` / `max` from the technical data into
    /// the typed fields. A typed value already set is kept. Returns how many lines moved.
    pub(crate) fn migrate_cable_data(&mut self) -> usize {
        let mut moved = 0;
        if self.outer_diameter.is_empty() {
            if let Some(d) = tech_mm(self, "Outer diameter").filter(|d| *d > 0.0) {
                self.outer_diameter.nominal = d;
                self.set_tech_value("Outer diameter", None);
                moved += 1;
            }
        }
        if self.clamping_range.is_empty() {
            let min = tech_mm(self, "Clamping range min");
            let max = tech_mm(self, "Clamping range max");
            if let (Some(min), Some(max)) = (min, max) {
                self.clamping_range = vec![ClampingRange { count: 1, min, max }];
                self.set_tech_value("Clamping range min", None);
                self.set_tech_value("Clamping range max", None);
                moved += 2;
            }
        }
        moved
    }
}

#[cfg(test)]
mod tests;
