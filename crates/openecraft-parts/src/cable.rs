//! Typed cable dimensions of a part: the outer diameter of a cable, and the clamping
//! range of a gland, clamp or grommet. Every number is kept as the decimal text printed
//! on the data sheet, with the unit printed next to it; numbers are parsed only to check
//! or compare them, in millimetres. Older parts keep the same numbers as `Key: value`
//! lines of the technical data; [`crate::Part::outer_diameter_mm`]
//! and [`crate::Part::clamping_ranges`] read either.

use crate::Part;
use serde::{Deserialize, Deserializer, Serialize};

fn count_one() -> u32 {
    1
}

fn is_one(v: &u32) -> bool {
    *v == 1
}

/// Keys of the technical data that the typed cable fields replace.
pub const CABLE_KEYS: [&str; 3] = ["Outer diameter", "Clamping range min", "Clamping range max"];

/// A printed decimal as stored: the text as printed, or a JSON number of an older file
/// (written back as text).
#[derive(Deserialize)]
#[serde(untagged)]
enum Printed {
    Text(String),
    Number(serde_json::Number),
}

fn printed_text<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    Ok(Option::<Printed>::deserialize(deserializer)?.map(|p| match p {
        Printed::Text(t) => t,
        Printed::Number(n) => n.to_string(),
    }))
}

fn printed_text_or_empty<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    Ok(printed_text(deserializer)?.unwrap_or_default())
}

/// Outer diameter of a cable: what the data sheet prints, as decimal text.
///
/// A missing value is not known; a printed `0` is a real zero (Molex
/// `6,2 +0,2/-0 mm` prints a lower deviation of 0). A tolerance is kept as the
/// printed deviations, not turned into limits, so `12.5 ± 0.8 mm` keeps `0.8`.
/// [parse_outer_diameter_text] reads the data-sheet forms and
/// [outer_diameter_text] writes them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OuterDiameter {
    /// Nominal outer diameter as printed (`8.2`, `0.224`, `5,5`); missing = not known.
    #[serde(default, deserialize_with = "printed_text", skip_serializing_if = "Option::is_none")]
    pub nominal: Option<String>,
    /// Upper deviation as printed (`0.3`, `0,2`); missing = not known.
    #[serde(default, deserialize_with = "printed_text", skip_serializing_if = "Option::is_none")]
    pub plus: Option<String>,
    /// Lower deviation as printed, without sign (`0.2`, `0`); missing = not known.
    #[serde(default, deserialize_with = "printed_text", skip_serializing_if = "Option::is_none")]
    pub minus: Option<String>,
    /// Smallest outer diameter as printed, for limits without a nominal; missing = not known.
    #[serde(default, deserialize_with = "printed_text", skip_serializing_if = "Option::is_none")]
    pub min: Option<String>,
    /// Largest outer diameter as printed, for limits without a nominal; missing = not known.
    #[serde(default, deserialize_with = "printed_text", skip_serializing_if = "Option::is_none")]
    pub max: Option<String>,
    /// Unit as printed (`mm`, `in`, `mil`, `µm`); missing = mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// The data sheet prints the diameter as approximate (`approx. 5.8 mm`).
    /// Missing or false = not marked approximate.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub approx: bool,
}

fn num(text: &str) -> Option<f64> {
    let t = text.trim().replace(',', ".");
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return None;
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Millimetres per unit; `None` for a unit that is not a length.
pub fn unit_mm(unit: &str) -> Option<f64> {
    Some(match unit.trim() {
        "" | "mm" => 1.0,
        "cm" => 10.0,
        "m" => 1000.0,
        "km" => 1e6,
        "in" | "\"" => 25.4,
        "ft" => 304.8,
        "mil" | "mils" => 0.0254,
        "µm" | "um" | "μm" => 0.001,
        _ => return None,
    })
}

impl OuterDiameter {
    /// Whether no value is known.
    pub fn is_empty(&self) -> bool {
        self.nominal.is_none() && self.plus.is_none() && self.minus.is_none() && self.min.is_none() && self.max.is_none()
    }

    fn factor(&self) -> f64 {
        unit_mm(self.unit.as_deref().unwrap_or("")).unwrap_or(1.0)
    }

    fn mm(v: &Option<String>, f: f64) -> Option<f64> {
        v.as_deref().and_then(num).map(|n| n * f)
    }

    /// Nominal outer diameter in mm, if one is known.
    pub fn nominal_mm(&self) -> Option<f64> {
        Self::mm(&self.nominal, self.factor())
    }

    /// Lower end of the diameter band in mm: the minimum, otherwise the nominal
    /// minus the lower deviation, otherwise the nominal.
    pub fn min_mm(&self) -> Option<f64> {
        let f = self.factor();
        if let Some(min) = Self::mm(&self.min, f) {
            return Some(min);
        }
        let n = self.nominal_mm()?;
        Some(n - Self::mm(&self.minus, f).unwrap_or(0.0))
    }

    /// Upper end of the diameter band in mm: the maximum, otherwise the nominal
    /// plus the upper deviation, otherwise the nominal.
    pub fn max_mm(&self) -> Option<f64> {
        let f = self.factor();
        if let Some(max) = Self::mm(&self.max, f) {
            return Some(max);
        }
        let n = self.nominal_mm()?;
        Some(n + Self::mm(&self.plus, f).unwrap_or(0.0))
    }

    /// Every known value in mm, with the name of its field, for checks.
    pub fn values_mm(&self) -> Vec<(&'static str, &str, Option<f64>)> {
        let f = self.factor();
        [("nominal", &self.nominal), ("plus", &self.plus), ("minus", &self.minus), ("min", &self.min), ("max", &self.max)]
            .into_iter()
            .filter_map(|(name, v)| v.as_deref().map(|t| (name, t, num(t).map(|n| n * f))))
            .collect()
    }
}

/// Units that may follow a printed number, longest first.
const UNITS: &[&str] = & ["mils", "mil", "km", "cm", "mm", "ft", "in", "µm", "μm", "um", "m", "\""];

/// Removes every printed unit from ~text~ and returns the text without them and the
/// last unit found (~15 µm ± 1 µm~ gives ~15 ± 1~ and ~µm~).
fn take_units(text: &str) -> (String, &str) {
    let mut out = String::new();
    let mut unit = "";
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut i = 0;
    while i < chars.len() {
        let (_, c) = chars[i];
        if c.is_ascii_digit() {
            out.push(c);
            i += 1;
            // A unit right after a number, or after spaces.
            let mut j = i;
            while j < chars.len() && chars[j].1.is_whitespace() {
                j += 1;
            }
            let rest = &text[chars.get(j).map_or(text.len(), |&(k, _)| k)..];
            if let Some(u) = UNITS.iter().find(|u| {
                rest.strip_prefix(**u).is_some_and(|after| !after.starts_with(|c: char| c.is_alphabetic() || c == 'µ' || c == 'μ'))
            }) {
                unit = &text[chars[j].0..chars[j].0 + u.len()];
                i = j + u.chars().count();
                continue;
            }
            continue;
        }
        out.push(c);
        i += 1;
    }
    (out, unit)
}

/// A printed decimal, kept as printed (decimal comma included); `None` if `text` is not one.
fn decimal(text: &str) -> Option<String> {
    let t = text.trim();
    num(t).map(|_| t.to_string())
}

/// The outer diameter from data-sheet text: `8.2 mm`, `0.224 in`, `8.2 ± 0.3 mm`,
/// `5,5 +/-0,2 mm`, `6,2 +0,2/-0 mm`, `8.2 +0.3 mm`, `8.2 −0.2 mm`,
/// `2.1 - 2.6 mm`, `2.1 to 2.6 mm`, `≤ 8.5 mm`, `≥ 6.6 mm`, `max. 8.5 mm`,
/// `min. 6.6 mm`. Digits and unit are kept as printed. A comma is a decimal comma.
/// Empty text is an empty diameter; text that is none of these is `None`.
pub fn parse_outer_diameter_text(text: &str) -> Option<OuterDiameter> {
    let mut t = text.trim().replace('\u{2212}', "-");
    if t.is_empty() {
        return Some(OuterDiameter::default());
    }
    let mut approx = false;
    loop {
        let mut hit = false;
        for prefix in ["approx.", "approx", "ca.", "~", "Ø", "ø"] {
            if let Some(rest) = t.strip_prefix(prefix) {
                approx |= prefix != "Ø" && prefix != "ø";
                t = rest.trim_start().to_string();
                hit = true;
            }
        }
        if !hit {
            break;
        }
    }
    let (body, unit) = take_units(&t);
    let body = body.trim();
    let unit = (!unit.is_empty()).then(|| unit.to_string());
    let d = |nominal: Option<String>, plus: Option<String>, minus: Option<String>, min: Option<String>, max: Option<String>| OuterDiameter { nominal, plus, minus, min, max, unit: unit.clone(), approx };
    // One limit: `≤ 8.5 mm`, `<= 8.5 mm`, `max. 8.5 mm`, `≥ 6.6 mm`, `min. 6.6 mm`.
    for (words, is_max) in [(["≤", "<=", "maximum", "max"].as_slice(), true), (["≥", ">=", "minimum", "min"].as_slice(), false)] {
        for word in words {
            let Some(rest) = body.strip_prefix(word) else { continue };
            if word.chars().all(char::is_alphabetic) && rest.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
                continue;
            }
            let v = decimal(rest.trim_start_matches(['.', ':', '=']))?;
            return Some(if is_max { d(None, None, None, None, Some(v)) } else { d(None, None, None, Some(v), None) });
        }
    }
    // Nominal with a symmetric tolerance.
    for sep in ["±", "+/-", "-/+"] {
        if let Some((nominal, tol)) = body.split_once(sep) {
            let (nominal, tol) = (decimal(nominal)?, decimal(tol)?);
            return Some(d(Some(nominal), Some(tol.clone()), Some(tol), None, None));
        }
    }
    if let Some((nominal, rest)) = body.split_once('+') {
        let nominal = decimal(nominal)?;
        if let Some((plus, minus)) = rest.split_once('/') {
            let plus = decimal(plus)?;
            let minus = decimal(minus.trim().trim_start_matches('-'))?;
            return Some(d(Some(nominal), Some(plus), Some(minus), None, None));
        }
        // Nominal with an upper deviation only: `8.2 +0.3 mm`.
        return Some(d(Some(nominal), Some(decimal(rest)?), None, None, None));
    }
    // Nominal with a lower deviation only: `8.2 −0.2 mm` (no space after the minus).
    if let Some(i) = body.char_indices().skip(1).find(|&(i, c)| c == '-' && !body[i + 1..].starts_with(char::is_whitespace)).map(|(i, _)| i) {
        return Some(d(Some(decimal(&body[..i])?), None, Some(decimal(&body[i + 1..])?), None, None));
    }
    // Limits without a nominal.
    for sep in [" to ", " bis ", " à ", " a ", "…", "...", " - ", " – ", "-", "–"] {
        if let Some((min, max)) = body.split_once(sep) {
            return Some(d(None, None, None, Some(decimal(min)?), Some(decimal(max)?)));
        }
    }
    Some(d(Some(decimal(body)?), None, None, None, None))
}

fn is_zero_text(t: &str) -> bool {
    num(t) == Some(0.0)
}

/// The outer diameter in the ISO 129 / ASME deviation style, with the stored digits
/// and unit: `8.2 mm` (nominal only), `12.5 ± 0.8 mm` (symmetric),
/// `8.2 +0.4/−0.2 mm` (asymmetric), `6,2 +0,2/0 mm` (a zero deviation without
/// sign), `2.1 to 2.6 mm` (limits without a nominal), `≤ 8.5 mm` or `≥ 6.6 mm`
/// (one limit), `8.2 +0.3 mm` or `8.2 −0.2 mm` (nominal and one deviation).
/// Empty when nothing is known.
pub fn outer_diameter_text(d: &OuterDiameter) -> String {
    let unit = d.unit.as_deref().unwrap_or("mm");
    let dev = |t: &str| if is_zero_text(t) { t.to_string() } else { format!("\u{2212}{t}") };
    let body = match (&d.nominal, &d.plus, &d.minus, &d.min, &d.max) {
        (Some(n), Some(p), Some(m), _, _) => {
            if p == m {
                format!("{n} ± {p}")
            } else {
                let plus = if is_zero_text(p) { format!(" {p}") } else { format!(" +{p}") };
                format!("{n}{plus}/{}", dev(m))
            }
        }
        (Some(n), Some(p), None, _, _) => format!("{n} +{p}"),
        (Some(n), None, Some(m), _, _) => format!("{n} {}", dev(m)),
        (Some(n), None, None, _, _) => n.clone(),
        (None, _, _, Some(min), Some(max)) => format!("{min} to {max}"),
        (None, _, _, None, Some(max)) => format!("≤ {max}"),
        (None, _, _, Some(min), None) => format!("≥ {min}"),
        (None, _, _, None, None) => return String::new(),
    };
    if d.approx {
        format!("approx. {body} {unit}")
    } else {
        format!("{body} {unit}")
    }
}

/// The canonical combined text with its range word `to` replaced by `word`, for
/// showing it in another language (`bis`, `à`, `a`). Stored text and CSV keep `to`.
pub fn with_range_word(text: &str, word: &str) -> String {
    text.replace(" to ", &format!(" {word} "))
}

/// One opening of a cable gland, clamp or grommet: how many cables it takes and the
/// outer-diameter window of each, as printed. Written like a data sheet:
/// `2 × 2 to 2 mm`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClampingRange {
    /// How many cables of this size the opening takes. Missing in a file means 1.
    #[serde(default = "count_one", skip_serializing_if = "is_one")]
    pub count: u32,
    /// Smallest cable outer diameter the opening takes, as printed (`6.5`, `6,5`).
    #[serde(default, deserialize_with = "printed_text_or_empty", skip_serializing_if = "String::is_empty")]
    pub min: String,
    /// Largest cable outer diameter the opening takes, as printed (`9.0`).
    #[serde(default, deserialize_with = "printed_text_or_empty", skip_serializing_if = "String::is_empty")]
    pub max: String,
    /// Unit as printed (`mm`, `in`); missing = mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
}

impl Default for ClampingRange {
    fn default() -> Self {
        Self { count: 1, min: String::new(), max: String::new(), unit: None }
    }
}

impl ClampingRange {
    /// An opening of count 1 from millimetre numbers (older technical data).
    pub fn from_mm(min: f32, max: f32) -> Self {
        Self { count: 1, min: min.to_string(), max: max.to_string(), unit: Some("mm".into()) }
    }

    fn factor(&self) -> f64 {
        unit_mm(self.unit.as_deref().unwrap_or("")).unwrap_or(1.0)
    }

    /// Smallest cable outer diameter, mm.
    pub fn min_mm(&self) -> Option<f64> {
        num(&self.min).map(|n| n * self.factor())
    }

    /// Largest cable outer diameter, mm.
    pub fn max_mm(&self) -> Option<f64> {
        num(&self.max).map(|n| n * self.factor())
    }

    /// Whether both ends are missing.
    pub fn is_empty(&self) -> bool {
        self.min.trim().is_empty() && self.max.trim().is_empty()
    }

    /// Whether a cable of `diameter` mm fits this opening.
    pub fn contains(&self, diameter: f32) -> bool {
        match (self.min_mm(), self.max_mm()) {
            (Some(min), Some(max)) => f64::from(diameter) >= min && f64::from(diameter) <= max,
            _ => false,
        }
    }

    /// Width of the opening, mm.
    pub fn span(&self) -> f32 {
        (self.max_mm().unwrap_or(0.0) - self.min_mm().unwrap_or(0.0)) as f32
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

/// The manufacturer notation of `ranges`: `2 × 2 to 2 mm | 4 × 6 to 6 mm`, with the
/// stored digits and units. Several openings are separated by ` | `.
pub fn clamping_text(ranges: &[ClampingRange]) -> String {
    ranges
        .iter()
        .filter(|r| !r.is_empty())
        .map(|r| format!("{} × {} to {} {}", r.count.max(1), r.min, r.max, r.unit.as_deref().unwrap_or("mm")))
        .collect::<Vec<_>>()
        .join(" | ")
}

/// Openings from the manufacturer notation, or from a bare `min to max` window (count 1).
/// Several openings are separated by `|`, `;` or a line break. A comma is always a
/// decimal comma (`4 × 6,5 to 9 mm`). Empty text is an empty list.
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
    let (body, unit) = take_units(rest);
    let (min, max) = split_window(body.trim())?;
    Some(ClampingRange { count, min: decimal(min)?, max: decimal(max)?, unit: (!unit.is_empty()).then(|| unit.to_string()) })
}

fn split_count(text: &str) -> (u32, &str) {
    let text = text.trim();
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return (1, text);
    }
    let rest = text[digits..].trim_start();
    let Some(after) = rest.strip_prefix(['x', 'X', '×', '*']) else {
        return (1, text);
    };
    match text[..digits].parse::<u32>() {
        Ok(n) if n >= 1 => (n, after.trim_start()),
        _ => (1, text),
    }
}

fn split_window(text: &str) -> Option<(&str, &str)> {
    let text = text.trim();
    for sep in [" to ", " bis ", " à ", " a ", " - ", " – ", "-", "–"] {
        if let Some((min, max)) = text.split_once(sep) {
            let (min, max) = (min.trim(), max.trim());
            if !min.is_empty() && !max.is_empty() {
                return Some((min, max));
            }
        }
    }
    None
}

/// A length as printed: the decimal text and the unit text of a technical-data line.
fn printed_length(value: &str) -> Option<(String, Option<String>)> {
    let v = value.trim();
    let (body, unit) = take_units(v);
    let body = decimal(body.trim())?;
    Some((body, (!unit.is_empty()).then(|| unit.to_string())))
}

/// Millimetres of a technical-data line (`6,3 mm`, `0.25 in`), otherwise a bare number
/// as older gland data wrote it (`4`).
fn tech_mm(part: &Part, key: &str) -> Option<f32> {
    let value = part.tech_value(key)?;
    let (body, unit) = printed_length(value)?;
    let f = unit_mm(unit.as_deref().unwrap_or(""))?;
    Some((num(&body)? * f) as f32)
}

impl Part {
    /// Outer diameter in mm: the typed nominal, otherwise the technical data
    /// `Outer diameter`. Limits without a nominal give no single diameter.
    pub fn outer_diameter_mm(&self) -> Option<f32> {
        if !self.outer_diameter.is_empty() {
            return self.outer_diameter.nominal_mm().map(|v| v as f32);
        }
        tech_mm(self, "Outer diameter")
    }

    /// Openings of the clamping range: the typed list, otherwise one opening of count 1
    /// from the technical data keys `Clamping range min` / `max`.
    pub fn clamping_ranges(&self) -> Vec<ClampingRange> {
        if !self.clamping_range.is_empty() {
            self.clamping_range.iter().filter(|r| !r.is_empty()).cloned().collect()
        } else if let (Some(min), Some(max)) = (tech_mm(self, "Clamping range min"), tech_mm(self, "Clamping range max")) {
            vec![ClampingRange::from_mm(min, max)]
        } else {
            Vec::new()
        }
    }

    /// First opening as min / max, mm, for callers that still show one window.
    pub fn clamping_range_mm(&self) -> Option<(f32, f32)> {
        self.clamping_ranges().first().and_then(|r| Some((r.min_mm()? as f32, r.max_mm()? as f32)))
    }

    /// Whether a cable of `diameter` mm fits some opening. `None` when the part has no range.
    pub fn fits_clamping(&self, diameter: f32) -> Option<bool> {
        let ranges = self.clamping_ranges();
        (!ranges.is_empty()).then(|| ranges.iter().any(|r| r.contains(diameter)))
    }

    /// Moves `Outer diameter` and `Clamping range min` / `max` from the technical data into
    /// the typed fields, keeping the printed digits and unit. A typed value already set is
    /// kept. Returns how many lines moved.
    pub(crate) fn migrate_cable_data(&mut self) -> usize {
        let mut moved = 0;
        if self.outer_diameter.is_empty() {
            if let Some((nominal, unit)) = self.tech_value("Outer diameter").and_then(printed_length) {
                self.outer_diameter = OuterDiameter { nominal: Some(nominal), unit, ..Default::default() };
                self.set_tech_value("Outer diameter", None);
                moved += 1;
            }
        }
        if self.clamping_range.is_empty() {
            let min = self.tech_value("Clamping range min").and_then(printed_length);
            let max = self.tech_value("Clamping range max").and_then(printed_length);
            if let (Some((min, u1)), Some((max, u2))) = (min, max) {
                self.clamping_range = vec![ClampingRange { count: 1, min, max, unit: u2.or(u1) }];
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
