//! Typed cable dimensions of a part: the outer diameter of a cable, and the clamping
//! range of a gland or clamp. Values are millimetres. Older parts keep the same numbers
//! as `Key: value` lines of the technical data; [`crate::Part::outer_diameter_mm`] and
//! [`crate::Part::clamping_range_mm`] read either.

use crate::{length_mm, Part};
use serde::{Deserialize, Serialize};

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

/// Keys of the technical data that the typed cable fields replace.
pub const CABLE_KEYS: [&str; 3] = ["Outer diameter", "Clamping range min", "Clamping range max"];

/// Outer diameter of a cable: a nominal size and an optional plus / minus tolerance, mm.
///
/// Cable data sheets give the outer diameter as a nominal with a tolerance (`8.2 mm ± 0.3 mm`),
/// not as a clamping window, so plus / minus keeps that form. A gland's clamping range stays
/// min / max ([`ClampingRange`]). Zero [`Self::nominal`] means the part has none.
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

/// Clamping range of a cable gland or clamp, mm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClampingRange {
    /// Smallest cable outer diameter the part takes, mm.
    pub min: f32,
    /// Largest cable outer diameter the part takes, mm.
    pub max: f32,
}

impl ClampingRange {
    /// Whether both ends are at their default.
    pub fn is_empty(&self) -> bool {
        self.min == 0.0 && self.max == 0.0
    }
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

    /// Clamping range in mm: the typed min / max, otherwise the technical data keys.
    pub fn clamping_range_mm(&self) -> Option<(f32, f32)> {
        if !self.clamping_range.is_empty() {
            let (min, max) = (self.clamping_range.min, self.clamping_range.max);
            (min.is_finite() && max.is_finite()).then_some((min, max))
        } else {
            Some((
                tech_mm(self, "Clamping range min")?,
                tech_mm(self, "Clamping range max")?,
            ))
        }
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
                self.clamping_range = ClampingRange { min, max };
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
