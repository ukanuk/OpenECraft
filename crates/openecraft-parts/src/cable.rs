//! Typed cable dimensions of a part: the outer diameter of a cable, and the clamping
//! range of a gland, clamp or grommet. Every number is kept as the decimal text printed
//! on the data sheet, with the unit printed next to it; numbers are parsed only to check
//! or compare them, in millimetres. Older parts keep the same numbers as `Key: value`
//! lines of the technical data; [`crate::Part::outer_diameter_mm`]
//! and [`crate::Part::clamping_ranges`] read either.
//!
//! Nothing here splits data-sheet notation apart: the editor and CSV give every number
//! in its own field or column, and the only parser is [`parse_number_unit`] (one number
//! with an optional unit). Only the clamping-range CSV cell keeps a list notation,
//! `N × MIN to MAX unit`, with openings separated by `|`.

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

impl Printed {
    fn into_text(self) -> String {
        match self {
            Printed::Text(t) => t,
            Printed::Number(n) => n.to_string(),
        }
    }
}

fn printed_text<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    Ok(Option::<Printed>::deserialize(deserializer)?.map(Printed::into_text))
}

fn printed_text_or_empty<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    Ok(printed_text(deserializer)?.unwrap_or_default())
}

/// A cable diameter as printed on the data sheet: the value, its deviations and its
/// limits, each as decimal text, with one shared unit.
///
/// A missing value is not known; a printed `0` is a real zero (Molex
/// `6,2 +0,2/-0 mm` prints a lower deviation of 0). A tolerance is kept as the
/// printed deviations, not turned into limits, so `12.5 ± 0.8 mm` keeps `0.8`.
/// This is the shared toleranced type for cable diameters; it is not used for lengths.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct TolerancedDiameter {
    /// The diameter as printed (`8.2`, `0.224`, `5,5`, approx. `5.8`); missing = not known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nominal: Option<String>,
    /// Upper deviation as printed (`0.3`, `0,2`), relative to `nominal`; missing = not known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plus: Option<String>,
    /// Lower deviation as printed, without sign (`0.2`, `0`), relative to `nominal`; missing = not known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minus: Option<String>,
    /// Smallest diameter as printed, for limits without a nominal; missing = not known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<String>,
    /// Largest diameter as printed, for limits without a nominal; missing = not known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<String>,
    /// Shared unit as printed (`mm`, `in`, `mil`, `µm`); missing = mm. Only a number
    /// whose unit differs from this carries its own unit in its string (`"1 µm"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
}

/// Outer diameter of a cable: the shared toleranced diameter type.
pub type OuterDiameter = TolerancedDiameter;

impl<'de> Deserialize<'de> for TolerancedDiameter {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        /// The stored fields, plus `typical` of earlier drafts of this format.
        #[derive(Deserialize, Default)]
        #[serde(default)]
        struct Stored {
            #[serde(deserialize_with = "printed_text")]
            nominal: Option<String>,
            #[serde(deserialize_with = "printed_text")]
            typical: Option<String>,
            #[serde(deserialize_with = "printed_text")]
            plus: Option<String>,
            #[serde(deserialize_with = "printed_text")]
            minus: Option<String>,
            #[serde(deserialize_with = "printed_text")]
            min: Option<String>,
            #[serde(deserialize_with = "printed_text")]
            max: Option<String>,
            unit: Option<String>,
        }
        let s = Stored::deserialize(deserializer)?;
        // An earlier draft stored "approx." / "typ." values in `typical`. It becomes the
        // value when there is no nominal; a nominal given next to it wins.
        let filled = |v: &Option<String>| v.as_deref().is_some_and(|t| !t.trim().is_empty());
        let nominal = if filled(&s.nominal) || !filled(&s.typical) { s.nominal } else { s.typical };
        Ok(TolerancedDiameter { nominal, plus: s.plus, minus: s.minus, min: s.min, max: s.max, unit: s.unit })
    }
}

/// The numeric value of printed decimal text (decimal comma allowed); `None` if it is not one.
fn num(text: &str) -> Option<f64> {
    let t = text.trim().replace(',', ".");
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return None;
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Millimetres per unit; `None` for a unit that is not a length. Case does not matter.
pub fn unit_mm(unit: &str) -> Option<f64> {
    let u = unit.trim();
    if u == "\"" {
        return Some(25.4);
    }
    Some(match u.to_lowercase().as_str() {
        "" | "mm" => 1.0,
        "cm" => 10.0,
        "m" => 1000.0,
        "km" => 1e6,
        "in" => 25.4,
        "ft" => 304.8,
        "mil" | "mils" => 0.0254,
        "µm" | "um" | "μm" => 0.001,
        _ => return None,
    })
}

fn known_unit(unit: &str) -> bool {
    unit_mm(unit).is_some() && !unit.trim().is_empty()
}

/// One number as entered: its decimal text as typed and the unit typed after it, if any.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NumberUnit {
    /// The decimal text as typed (`8.20`, `.5`, `5,5`).
    pub digits: String,
    /// The unit as typed (`mm`, `IN`, `µm`), if one was typed.
    pub unit: Option<String>,
}

/// Why [parse_number_unit] refused a text.
#[derive(Clone, Debug, PartialEq)]
pub enum NumberError {
    /// Not one number with an optional unit (a tolerance, a range, a word, a sign, ...).
    NotANumber,
    /// A unit that is not a length unit (`nm`, `kg`, ...).
    UnknownUnit(String),
}

impl std::fmt::Display for NumberError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NumberError::NotANumber => write!(f, "not a number with an optional unit"),
            NumberError::UnknownUnit(u) => write!(f, "unknown unit {u}"),
        }
    }
}

/// Reads one number with an optional unit: `8.2`, `8.20 mm`, `5,5`, `.5 mm`, `0.224 in`,
/// `15 µm`. Blank text is `Ok(None)` (not known). The digits are kept exactly as typed.
/// See ADR 0021 for the full list of what is accepted and refused.
pub fn parse_number_unit(text: &str) -> Result<Option<NumberUnit>, NumberError> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let b = t.as_bytes();
    let mut i = 0;
    let lead = i < b.len() && (b[i] == b'.' || b[i] == b',');
    if lead {
        i += 1;
    }
    let start_digits = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    if i == start_digits {
        return Err(NumberError::NotANumber);
    }
    if !lead && i < b.len() && (b[i] == b'.' || b[i] == b',') {
        let sep = i;
        i += 1;
        let frac = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == frac {
            // A trailing separator (`8.`) is not a printed decimal.
            let _ = sep;
            return Err(NumberError::NotANumber);
        }
    }
    let digits = t[..i].to_string();
    let rest = t[i..].trim();
    if rest.is_empty() {
        return Ok(Some(NumberUnit { digits, unit: None }));
    }
    if rest.chars().any(char::is_whitespace) || !known_unit(rest) {
        // Letters that are not a length unit are reported as an unknown unit; anything
        // else (a second number, ±, a sign) is not a number with an optional unit.
        if rest.chars().all(|c| c.is_alphabetic() || c == 'µ' || c == 'μ') {
            return Err(NumberError::UnknownUnit(rest.to_string()));
        }
        return Err(NumberError::NotANumber);
    }
    Ok(Some(NumberUnit { digits, unit: Some(rest.to_string()) }))
}

/// Whether two printed units name the same unit (`mm` and `MM`, `µm` and `um`).
fn same_unit(a: &str, b: &str) -> bool {
    match (unit_mm(a), unit_mm(b)) {
        (Some(x), Some(y)) if !a.trim().is_empty() && !b.trim().is_empty() => x == y,
        _ => a.trim() == b.trim(),
    }
}

/// The stored strings and shared unit of numbers entered one by one. `unit` is the
/// shared unit field (blank = none given). The shared unit is `unit` if given, otherwise
/// the unit of the first number that has one. A number whose own unit differs from the
/// shared unit keeps it in its string (`"1 µm"`).
pub fn store_numbers(values: &[Option<NumberUnit>], unit: &str) -> (Vec<Option<String>>, Option<String>) {
    let unit = unit.trim();
    let shared: Option<String> = if !unit.is_empty() {
        Some(unit.to_string())
    } else {
        values.iter().flatten().find_map(|v| v.unit.clone())
    };
    let stored = values
        .iter()
        .map(|v| {
            v.as_ref().map(|n| match (&n.unit, &shared) {
                (Some(u), Some(s)) if !same_unit(u, s) => format!("{} {u}", n.digits),
                _ => n.digits.clone(),
            })
        })
        .collect();
    (stored, shared)
}

/// A stored number split into its digits and the unit written in the same string
/// (`"1 µm"`), if it carries one.
fn split_stored(text: &str) -> (&str, Option<&str>) {
    let t = text.trim();
    let sign = usize::from(t.starts_with(['-', '−']));
    let end = t[sign..].find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).map_or(t.len(), |e| e + sign);
    let unit = t[end..].trim();
    (&t[..end], (!unit.is_empty()).then_some(unit))
}

/// The text of a stored number as one entry field shows it: its digits, and its own
/// unit if it carries one.
pub fn stored_field_text(v: Option<&str>) -> String {
    v.unwrap_or("").trim().to_string()
}

/// A stored number in mm: its own unit if it carries one (`"1 µm"`), otherwise `shared`.
fn stored_mm(v: &str, shared: Option<&str>) -> Option<f64> {
    let (digits, own) = split_stored(v);
    let n = num(digits)?;
    Some(match own {
        Some(u) => n * unit_mm(u)?,
        None => n * unit_mm(shared.unwrap_or(""))?,
    })
}

impl TolerancedDiameter {
    /// A diameter from its fields as entered one by one: `nominal`, `plus`, `minus`,
    /// `min`, `max`, each one number with an optional unit, and the shared `unit`
    /// (blank = the first unit given, otherwise mm). `Err` names the first field that
    /// is not one number with an optional length unit.
    pub fn from_fields(fields: [&str; 5], unit: &str) -> Result<Self, (usize, NumberError)> {
        let mut parsed = Vec::with_capacity(5);
        for (i, f) in fields.iter().enumerate() {
            parsed.push(parse_number_unit(f).map_err(|e| (i, e))?);
        }
        if !unit.trim().is_empty() && !known_unit(unit) {
            return Err((5, NumberError::UnknownUnit(unit.trim().to_string())));
        }
        let (stored, unit) = store_numbers(&parsed, unit);
        Ok(TolerancedDiameter {
            nominal: stored[0].clone(),
            plus: stored[1].clone(),
            minus: stored[2].clone(),
            min: stored[3].clone(),
            max: stored[4].clone(),
            unit,
        })
    }

    /// The fields as the editor shows them: `nominal`, `plus`, `minus`, `min`, `max`
    /// (each with its own unit when it carries one) and the shared unit.
    pub fn fields(&self) -> [String; 6] {
        [
            stored_field_text(self.nominal.as_deref()),
            stored_field_text(self.plus.as_deref()),
            stored_field_text(self.minus.as_deref()),
            stored_field_text(self.min.as_deref()),
            stored_field_text(self.max.as_deref()),
            self.unit.clone().unwrap_or_default(),
        ]
    }

    /// Whether no value is known.
    pub fn is_empty(&self) -> bool {
        self.nominal.is_none() && self.plus.is_none() && self.minus.is_none() && self.min.is_none() && self.max.is_none()
    }

    /// A stored number in mm: its own unit if it carries one (`"1 µm"`), otherwise
    /// the shared `unit`. `None` if the number or its unit is not readable.
    fn value_mm(&self, v: &Option<String>) -> Option<f64> {
        stored_mm(v.as_deref()?, self.unit.as_deref())
    }

    /// The diameter value in mm, if one is known.
    pub fn nominal_mm(&self) -> Option<f64> {
        self.value_mm(&self.nominal)
    }

    /// Upper deviation in mm, if one is known.
    pub fn plus_mm(&self) -> Option<f64> {
        self.value_mm(&self.plus)
    }

    /// Lower deviation in mm, if one is known.
    pub fn minus_mm(&self) -> Option<f64> {
        self.value_mm(&self.minus)
    }

    /// Stored minimum diameter in mm, if given directly.
    pub fn min_value_mm(&self) -> Option<f64> {
        self.value_mm(&self.min)
    }

    /// Stored maximum diameter in mm, if given directly.
    pub fn max_value_mm(&self) -> Option<f64> {
        self.value_mm(&self.max)
    }

    /// Lower end of the diameter band in mm: the minimum, otherwise the nominal
    /// minus the lower deviation, otherwise the nominal.
    pub fn min_mm(&self) -> Option<f64> {
        if self.min.is_some() {
            return self.value_mm(&self.min);
        }
        let n = self.nominal_mm()?;
        Some(n - self.value_mm(&self.minus).unwrap_or(0.0))
    }

    /// Upper end of the diameter band in mm: the maximum, otherwise the nominal
    /// plus the upper deviation, otherwise the nominal.
    pub fn max_mm(&self) -> Option<f64> {
        if self.max.is_some() {
            return self.value_mm(&self.max);
        }
        let n = self.nominal_mm()?;
        Some(n + self.value_mm(&self.plus).unwrap_or(0.0))
    }

    /// Every known value in mm, with the name of its field, for checks.
    pub fn values_mm(&self) -> Vec<(&'static str, &str, Option<f64>)> {
        [("nominal", &self.nominal), ("plus", &self.plus), ("minus", &self.minus), ("min", &self.min), ("max", &self.max)]
            .into_iter()
            .filter_map(|(name, v)| v.as_deref().map(|t| (name, t, self.value_mm(&Some(t.to_string())))))
            .collect()
    }

    /// Units stored with this diameter that are not a length, for checks.
    pub fn unknown_units(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(u) = &self.unit {
            if unit_mm(u).is_none() {
                out.push(u.clone());
            }
        }
        for v in [&self.nominal, &self.plus, &self.minus, &self.min, &self.max].into_iter().flatten() {
            if let (_, Some(u)) = split_stored(v) {
                if unit_mm(u).is_none() {
                    out.push(u.to_string());
                }
            }
        }
        out
    }
}

fn is_zero_text(t: &str) -> bool {
    num(split_stored(t).0) == Some(0.0)
}

/// The outer diameter in the ISO 129 / ASME deviation style, with the stored digits
/// and unit: `8.2 mm` (value only), `12.5 ± 0.8 mm` (symmetric),
/// `8.2 +0.4/−0.2 mm` (asymmetric), `6,2 +0,2/0 mm` (a zero deviation without
/// sign), `2.1 to 2.6 mm` (limits without a value), `≤ 8.5 mm` or `≥ 6.6 mm`
/// (one limit), `8.2 +0.3 mm` or `8.2 −0.2 mm` (value and one deviation).
/// Empty when nothing is known.
pub fn outer_diameter_text(d: &OuterDiameter) -> String {
    // When all numbers share the same unit, it is written once at the end. When any
    // number carries its own differing unit (`15 mm ± 1 µm`), every non-zero number
    // without its own unit shows the shared unit next to it.
    let mixed = [&d.nominal, &d.plus, &d.minus, &d.min, &d.max].into_iter().flatten().any(|v| split_stored(v).1.is_some());
    let shared = d.unit.as_deref().unwrap_or("mm");
    let with_u = |t: &str| {
        if mixed && split_stored(t).1.is_none() && !shared.is_empty() {
            format!("{t} {shared}")
        } else {
            t.to_string()
        }
    };
    let dev = |t: &str| if is_zero_text(t) { split_stored(t).0.to_string() } else { format!("\u{2212}{}", with_u(t)) };
    let main = match (&d.nominal, &d.plus, &d.minus, &d.min, &d.max) {
        (Some(n), Some(p), Some(m), _, _) => {
            if p == m {
                format!("{} ± {}", with_u(n), with_u(p))
            } else {
                let plus = if is_zero_text(p) { format!(" {}", split_stored(p).0) } else { format!(" +{}", with_u(p)) };
                format!("{}{plus}/{}", with_u(n), dev(m))
            }
        }
        (Some(n), Some(p), None, _, _) => format!("{} +{}", with_u(n), with_u(p)),
        (Some(n), None, Some(m), _, _) => format!("{} {}", with_u(n), dev(m)),
        (Some(n), None, None, _, _) => with_u(n),
        (None, _, _, Some(min), Some(max)) => format!("{} to {}", with_u(min), with_u(max)),
        (None, _, _, None, Some(max)) => format!("≤ {}", with_u(max)),
        (None, _, _, Some(min), None) => format!("≥ {}", with_u(min)),
        (None, _, _, None, None) => return String::new(),
    };
    if mixed || shared.is_empty() { main } else { format!("{main} {shared}") }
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

    /// An opening from its fields as entered one by one: `count` (blank = 1), `min` and
    /// `max` (each one number with an optional unit) and the shared `unit`.
    /// `Err` names the field (0 count, 1 min, 2 max, 3 unit) that is not readable.
    pub fn from_fields(count: &str, min: &str, max: &str, unit: &str) -> Result<Self, (usize, NumberError)> {
        let count = match count.trim() {
            "" => 1,
            c => c.parse::<u32>().ok().filter(|n| *n >= 1).ok_or((0, NumberError::NotANumber))?,
        };
        let ends = [parse_number_unit(min).map_err(|e| (1, e))?, parse_number_unit(max).map_err(|e| (2, e))?];
        if !unit.trim().is_empty() && !known_unit(unit) {
            return Err((3, NumberError::UnknownUnit(unit.trim().to_string())));
        }
        let (stored, unit) = store_numbers(&ends, unit);
        Ok(ClampingRange { count, min: stored[0].clone().unwrap_or_default(), max: stored[1].clone().unwrap_or_default(), unit })
    }

    /// The fields as the editor shows them: count, min, max and the shared unit.
    pub fn fields(&self) -> [String; 4] {
        [self.count.max(1).to_string(), self.min.trim().to_string(), self.max.trim().to_string(), self.unit.clone().unwrap_or_default()]
    }

    /// A stored end in mm: its own unit if it carries one (`"0.31 in"`), otherwise
    /// the shared `unit` (missing = mm).
    fn end_mm(&self, v: &str) -> Option<f64> {
        if v.trim().is_empty() {
            return None;
        }
        stored_mm(v, self.unit.as_deref())
    }

    /// Smallest cable outer diameter, mm.
    pub fn min_mm(&self) -> Option<f64> {
        self.end_mm(&self.min)
    }

    /// Largest cable outer diameter, mm.
    pub fn max_mm(&self) -> Option<f64> {
        self.end_mm(&self.max)
    }

    /// Units stored with this opening that are not a length, for checks.
    pub fn unknown_units(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(u) = &self.unit {
            if unit_mm(u).is_none() {
                out.push(u.clone());
            }
        }
        for v in [&self.min, &self.max] {
            if let (_, Some(u)) = split_stored(v) {
                if unit_mm(u).is_none() {
                    out.push(u.to_string());
                }
            }
        }
        out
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
        .map(|r| {
            let mixed = split_stored(&r.min).1.is_some() || split_stored(&r.max).1.is_some();
            let shared = r.unit.as_deref().unwrap_or("mm");
            let with_u = |t: &str| {
                if mixed && split_stored(t).1.is_none() && !shared.is_empty() {
                    format!("{t} {shared}")
                } else {
                    t.to_string()
                }
            };
            let text = format!("{} × {} to {}", r.count.max(1), with_u(&r.min), with_u(&r.max));
            if mixed || shared.is_empty() { text } else { format!("{text} {shared}") }
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

/// One CSV cell of a stored number: its digits, and its own unit or else `shared`.
pub fn csv_number(v: Option<&str>, shared: Option<&str>) -> String {
    let Some(v) = v.map(str::trim).filter(|v| !v.is_empty()) else { return String::new() };
    match (split_stored(v).1, shared.map(str::trim).filter(|s| !s.is_empty())) {
        (None, Some(u)) => format!("{v} {u}"),
        _ => v.to_string(),
    }
}

/// Openings from the clamping-range list notation of one CSV cell:
/// `N × MIN to MAX unit`, several openings separated by `|`; the count and `×` may be
/// left out (count 1). `×`, `x` and `X` are read; the range word is `to` (or `bis`,
/// `à`, `a`), in any case. Each end is one number with an optional unit. A comma is
/// always a decimal comma. Empty text is an empty list. `Err` describes what is not read.
pub fn parse_clamping_text(text: &str) -> Result<Vec<ClampingRange>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for piece in text.split('|') {
        let piece = piece.trim();
        if piece.is_empty() {
            return Err(format!("empty opening in '{text}'"));
        }
        out.push(parse_one_range(piece)?);
    }
    Ok(out)
}

fn parse_one_range(text: &str) -> Result<ClampingRange, String> {
    let bad = || format!("'{text}' is not N × MIN to MAX unit");
    let (count, rest) = split_count(text).ok_or_else(bad)?;
    let lower = rest.to_lowercase();
    let mut split = None;
    for word in ["to", "bis", "à", "a"] {
        let mut from = 0;
        while let Some(i) = lower[from..].find(word).map(|i| i + from) {
            let end = i + word.len();
            let before = lower[..i].chars().next_back();
            let after = lower[end..].chars().next();
            if before.is_some_and(char::is_whitespace) && after.is_some_and(char::is_whitespace) {
                split = Some((i, end));
                break;
            }
            from = end;
        }
        if split.is_some() {
            break;
        }
    }
    let (a, b) = split.ok_or_else(bad)?;
    let min = parse_number_unit(&rest[..a]).map_err(|e| format!("'{text}': {e}"))?.ok_or_else(bad)?;
    let max = parse_number_unit(&rest[b..]).map_err(|e| format!("'{text}': {e}"))?.ok_or_else(bad)?;
    let (stored, unit) = store_numbers(&[Some(min), Some(max)], "");
    Ok(ClampingRange { count, min: stored[0].clone().unwrap_or_default(), max: stored[1].clone().unwrap_or_default(), unit })
}

/// The count of `N × …`; `None` if a count is written but not readable.
fn split_count(text: &str) -> Option<(u32, &str)> {
    let text = text.trim();
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return Some((1, text));
    }
    let rest = text[digits..].trim_start();
    let Some(after) = rest.strip_prefix(['x', 'X', '×']) else {
        return Some((1, text));
    };
    let n = text[..digits].parse::<u32>().ok().filter(|n| *n >= 1)?;
    Some((n, after.trim_start()))
}

/// A length as printed in a technical-data line (`6,3 mm`, `0.25 in`).
fn printed_length(value: &str) -> Option<(String, Option<String>)> {
    let n = parse_number_unit(value).ok()??;
    Some((n.digits, n.unit))
}

/// Millimetres of a technical-data line (`6,3 mm`, `0.25 in`), otherwise a bare number
/// as older gland data wrote it (`4`).
fn tech_mm(part: &Part, key: &str) -> Option<f32> {
    let (body, unit) = printed_length(part.tech_value(key)?)?;
    let f = unit_mm(unit.as_deref().unwrap_or(""))?;
    Some((num(&body)? * f) as f32)
}

impl Part {
    /// Outer diameter in mm: the typed value, otherwise the technical data
    /// `Outer diameter`. Limits without a value give no single diameter.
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
                let ends = [Some(NumberUnit { digits: min, unit: u1 }), Some(NumberUnit { digits: max, unit: u2 })];
                let (stored, unit) = store_numbers(&ends, "");
                self.clamping_range = vec![ClampingRange { count: 1, min: stored[0].clone().unwrap_or_default(), max: stored[1].clone().unwrap_or_default(), unit }];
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
