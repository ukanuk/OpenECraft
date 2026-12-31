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

/// Outer diameter of a cable: a nominal size and an optional plus / minus tolerance, mm.
///
/// Cable data sheets give the outer diameter as a nominal with a tolerance (`8.2 mm ± 0.3 mm`),
/// not as a clamping window, so plus / minus keeps that form. A gland's clamping range stays
/// a list of openings ([`ClampingRange`]). Zero [`Self::nominal`] means the part has none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OuterDiameter {
    /// Nominal outer diameter, mm.
    pub nominal: f32,
    /// Plus tolerance, mm; 0 = none.
    #[serde(skip_serializing_if = "is_zero")]
    pub plus: f32,
    /// Minus tolerance, mm; 0 = none.
    #[serde(skip_serializing_if = "is_zero")]
    pub minus: f32,
}

impl OuterDiameter {
    /// Whether every value is at its default.
    pub fn is_empty(&self) -> bool {
        self.nominal == 0.0 && self.plus == 0.0 && self.minus == 0.0
    }

    /// Lower end of the tolerance band, mm.
    pub fn min(self) -> f32 {
        self.nominal - self.minus
    }

    /// Upper end of the tolerance band, mm.
    pub fn max(self) -> f32 {
        self.nominal + self.plus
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
    /// Outer diameter in mm: the typed nominal, otherwise the technical data `Outer diameter`.
    pub fn outer_diameter_mm(&self) -> Option<f32> {
        let typed = self.outer_diameter.nominal;
        if typed.is_finite() && typed > 0.0 {
            Some(typed)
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
        if self.outer_diameter.nominal == 0.0 {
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
