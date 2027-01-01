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
    /// IEC 61360 / ECLASS level type NOM.
    #[serde(default, deserialize_with = "printed_text", skip_serializing_if = "Option::is_none")]
    pub nominal: Option<String>,
    /// Typical or approximate outer diameter as printed (`5.8`); missing = not known.
    /// IEC 61360 / ECLASS level type TYP (`approx.`, `ca.`, `~`, `typ.`).
    #[serde(default, deserialize_with = "printed_text", skip_serializing_if = "Option::is_none")]
    pub typical: Option<String>,
    /// Upper deviation as printed (`0.3`, `0,2`), relative to `nominal`; missing = not known.
    #[serde(default, deserialize_with = "printed_text", skip_serializing_if = "Option::is_none")]
    pub plus: Option<String>,
    /// Lower deviation as printed, without sign (`0.2`, `0`), relative to `nominal`; missing = not known.
    #[serde(default, deserialize_with = "printed_text", skip_serializing_if = "Option::is_none")]
    pub minus: Option<String>,
    /// Smallest outer diameter as printed, for limits without a nominal; missing = not known.
    #[serde(default, deserialize_with = "printed_text", skip_serializing_if = "Option::is_none")]
    pub min: Option<String>,
    /// Largest outer diameter as printed, for limits without a nominal; missing = not known.
    #[serde(default, deserialize_with = "printed_text", skip_serializing_if = "Option::is_none")]
    pub max: Option<String>,
    /// Shared unit as printed (`mm`, `in`, `mil`, `µm`); missing = mm. Only a number
    /// whose unit differs from this carries its own unit in its string (`"1 µm"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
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
        self.nominal.is_none() && self.typical.is_none() && self.plus.is_none() && self.minus.is_none() && self.min.is_none() && self.max.is_none()
    }

    /// Millimetres per unit of the shared `unit`; missing = mm.
    fn factor(&self) -> f64 {
        unit_mm(self.unit.as_deref().unwrap_or("")).unwrap_or(1.0)
    }

    /// A stored number in mm: its own unit if it carries one (`"1 µm"`), otherwise
    /// the shared `unit`. `None` if the number or its unit is not readable.
    fn value_mm(&self, v: &Option<String>) -> Option<f64> {
        let (digits, own) = split_stored(v.as_deref()?);
        let n = num(digits)?;
        Some(match own {
            Some(u) => n * unit_mm(u)?,
            None => n * self.factor(),
        })
    }

    /// Nominal outer diameter in mm, if one is known.
    pub fn nominal_mm(&self) -> Option<f64> {
        self.value_mm(&self.nominal)
    }

    /// Typical outer diameter in mm, if one is known.
    pub fn typical_mm(&self) -> Option<f64> {
        self.value_mm(&self.typical)
    }

    /// Upper deviation in mm, if one is known.
    pub fn plus_mm(&self) -> Option<f64> {
        self.value_mm(&self.plus)
    }

    /// Lower deviation in mm, if one is known.
    pub fn minus_mm(&self) -> Option<f64> {
        self.value_mm(&self.minus)
    }

    /// Stored minimum outer diameter in mm, if given directly.
    pub fn min_value_mm(&self) -> Option<f64> {
        self.value_mm(&self.min)
    }

    /// Stored maximum outer diameter in mm, if given directly.
    pub fn max_value_mm(&self) -> Option<f64> {
        self.value_mm(&self.max)
    }

    /// Lower end of the diameter band in mm: the minimum, otherwise the nominal
    /// minus the lower deviation, otherwise the nominal, otherwise the typical.
    pub fn min_mm(&self) -> Option<f64> {
        if self.min.is_some() {
            return self.value_mm(&self.min);
        }
        if let Some(n) = self.nominal_mm() {
            return Some(n - self.value_mm(&self.minus).unwrap_or(0.0));
        }
        self.typical_mm()
    }

    /// Upper end of the diameter band in mm: the maximum, otherwise the nominal
    /// plus the upper deviation, otherwise the nominal, otherwise the typical.
    pub fn max_mm(&self) -> Option<f64> {
        if self.max.is_some() {
            return self.value_mm(&self.max);
        }
        if let Some(n) = self.nominal_mm() {
            return Some(n + self.value_mm(&self.plus).unwrap_or(0.0));
        }
        self.typical_mm()
    }

    /// Every known value in mm, with the name of its field, for checks.
    pub fn values_mm(&self) -> Vec<(&'static str, &str, Option<f64>)> {
        [("nominal", &self.nominal), ("typical", &self.typical), ("plus", &self.plus), ("minus", &self.minus), ("min", &self.min), ("max", &self.max)]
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
        for v in [&self.nominal, &self.typical, &self.plus, &self.minus, &self.min, &self.max].into_iter().flatten() {
            if let (_, Some(u)) = split_stored(v) {
                if unit_mm(u).is_none() {
                    out.push(u.to_string());
                }
            }
        }
        out
    }
}

/// Units that may follow a printed number, longest first.
const UNITS: &[&str] = & ["mils", "mil", "km", "cm", "mm", "ft", "in", "µm", "μm", "um", "m", "\""];

/// A printed number: its decimal text and the unit printed right after it, if any.
#[derive(Clone, Debug, Default, PartialEq)]
struct Piece {
    digits: String,
    unit: Option<String>,
}

/// Splits `text` into pieces: the text between numbers, then each number with the
/// unit printed after it. `15 mm ± 1 µm` gives ["", " ± ", ""], 15 mm and 1 µm.
fn scan(text: &str) -> (Vec<String>, Vec<Piece>) {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut seps = Vec::new();
    let mut pieces = Vec::new();
    let mut sep = String::new();
    let mut i = 0;
    while i < chars.len() {
        let (at, c) = chars[i];
        if c.is_ascii_digit() {
            let start = at;
            while i < chars.len() && (chars[i].1.is_ascii_digit() || ((chars[i].1 == '.' || chars[i].1 == ',') && chars.get(i + 1).is_some_and(|n| n.1.is_ascii_digit()))) {
                i += 1;
            }
            let end = chars.get(i).map_or(text.len(), |n| n.0);
            let digits = text[start..end].to_string();
            let mut j = i;
            while j < chars.len() && chars[j].1.is_whitespace() {
                j += 1;
            }
            let uat = chars.get(j).map_or(text.len(), |n| n.0);
            let rest = &text[uat..];
            let mut unit = None;
            if let Some(u) = UNITS.iter().find(|u| {
                rest.strip_prefix(**u).is_some_and(|after| !after.starts_with(|c: char| c.is_alphabetic() || c == 'µ' || c == 'μ'))
            }) {
                unit = Some(text[uat..uat + u.len()].to_string());
                i = j + u.chars().count();
            }
            seps.push(std::mem::take(&mut sep));
            pieces.push(Piece { digits, unit });
            continue;
        }
        sep.push(c);
        i += 1;
    }
    seps.push(sep);
    (seps, pieces)
}

/// The text of `text` without its printed units (for splitting on separators).
fn without_units(text: &str) -> String {
    let (seps, pieces) = scan(text);
    let mut out = String::new();
    for (k, p) in pieces.iter().enumerate() {
        out.push_str(&seps[k]);
        out.push_str(&p.digits);
    }
    out.push_str(seps.last().map_or("", String::as_str));
    out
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

/// How the units of the printed numbers are stored: a shared `unit` when every
/// number with a unit has the same one (the normal case); when units differ, the
/// first unit becomes the shared `unit` and only a differing number carries its own
/// unit in its string (`"1 µm"`). Returns the stored strings and the shared unit.
fn store_units(pieces: &[Piece]) -> (Vec<Option<String>>, Option<String>) {
    let with_unit: Vec<&str> = pieces.iter().filter_map(|p| p.unit.as_deref()).collect();
    let Some(&first) = with_unit.first() else {
        return (pieces.iter().map(|p| Some(p.digits.clone())).collect(), None);
    };
    if with_unit.iter().all(|&u| u == first) {
        (pieces.iter().map(|p| Some(p.digits.clone())).collect(), Some(first.to_string()))
    } else {
        let stored = pieces
            .iter()
            .map(|p| {
                Some(match p.unit.as_deref() {
                    Some(u) if u != first => format!("{} {u}", p.digits),
                    _ => p.digits.clone(),
                })
            })
            .collect();
        (stored, Some(first.to_string()))
    }
}

/// Removes every printed unit from `text` and returns the text without them and the
/// last unit found (for a single printed length).
fn take_units(text: &str) -> (String, String) {
    let (_, pieces) = scan(text);
    let unit = pieces.iter().rev().find_map(|p| p.unit.clone()).unwrap_or_default();
    (without_units(text), unit)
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
fn strip_typical_prefix(s: &str) -> Option<&str> {
    for prefix in ["approx.", "approx", "typical", "typ.", "típ.", "ca.", "≈", "~"] {
        if let Some(rest) = s.strip_prefix(prefix) {
            return Some(rest.trim_start());
        }
    }
    None
}

pub fn parse_outer_diameter_text(text: &str) -> Option<OuterDiameter> {
    let mut t = text.trim().replace('\u{2212}', "-");
    if t.is_empty() {
        return Some(OuterDiameter::default());
    }
    // Optional trailing "(typ. 5.8 mm)" when a data sheet gives both nominal/limits and typical.
    let mut trailing_typ: Option<Piece> = None;
    if let Some(open) = t.rfind('(') {
        if t.ends_with(')') {
            let inside = t[open + 1..t.len() - 1].trim();
            if let Some(rest) = strip_typical_prefix(inside) {
                let (_, tp) = scan(rest);
                let tbody = without_units(rest);
                decimal(tbody.trim())?;
                if tp.len() != 1 {
                    return None;
                }
                trailing_typ = tp.into_iter().next();
                t = t[..open].trim().to_string();
            }
        }
    }
    let mut is_typical = false;
    loop {
        let mut hit = false;
        if let Some(rest) = strip_typical_prefix(&t) {
            is_typical = true;
            t = rest.to_string();
            hit = true;
        } else {
            for (prefix, reset) in [("nominal", true), ("nom.", true), ("Ø", false), ("ø", false)] {
                if let Some(rest) = t.strip_prefix(prefix) {
                    if reset {
                        is_typical = false;
                    }
                    t = rest.trim_start().to_string();
                    hit = true;
                    break;
                }
            }
        }
        if !hit {
            break;
        }
    }
    let (_, mut pieces) = scan(&t);
    let body = without_units(&t);
    let body = body.trim();
    // Which pieces fill nominal, typical, plus, minus, min and max, by position.
    let mut fields: [Option<usize>; 6] = [None; 6];
    let mut n = 0;
    // One limit: `≤ 8.5 mm`, `<= 8.5 mm`, `max. 8.5 mm`, `≥ 6.6 mm`, `min. 6.6 mm`.
    let mut one_limit = false;
    for (words, is_max) in [(["≤", "<=", "maximum", "max"].as_slice(), true), (["≥", ">=", "minimum", "min"].as_slice(), false)] {
        for word in words {
            let Some(rest) = body.strip_prefix(word) else { continue };
            if word.chars().all(char::is_alphabetic) && rest.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
                continue;
            }
            decimal(rest.trim_start_matches(['.', ':', '=']))?;
            fields[if is_max { 5 } else { 4 }] = Some(0);
            n = 1;
            one_limit = true;
            break;
        }
        if one_limit {
            break;
        }
    }
    if !one_limit {
        let mut done = false;
        // Nominal with a symmetric tolerance.
        for sep in ["±", "+/-", "-/+"] {
            if let Some((nominal, tol)) = body.split_once(sep) {
                decimal(nominal)?;
                decimal(tol)?;
                fields = [Some(0), None, Some(1), Some(1), None, None];
                n = 2;
                done = true;
                break;
            }
        }
        if !done {
            if let Some((nominal, rest)) = body.split_once('+') {
                decimal(nominal)?;
                if let Some((plus, minus)) = rest.split_once('/') {
                    decimal(plus)?;
                    decimal(minus.trim().trim_start_matches('-'))?;
                    fields = [Some(0), None, Some(1), Some(2), None, None];
                    n = 3;
                } else {
                    // Nominal with an upper deviation only: `8.2 +0.3 mm`.
                    decimal(rest)?;
                    fields = [Some(0), None, Some(1), None, None, None];
                    n = 2;
                }
            } else if let Some(i) = body.char_indices().skip(1).find(|&(i, c)| c == '-' && !body[i + 1..].starts_with(char::is_whitespace)).map(|(i, _)| i) {
                // Nominal with a lower deviation only: `8.2 −0.2 mm` (no space after the minus).
                decimal(&body[..i])?;
                decimal(&body[i + 1..])?;
                fields = [Some(0), None, None, Some(1), None, None];
                n = 2;
            } else {
                let mut range = false;
                // Limits without a nominal.
                for sep in [" to ", " bis ", " à ", " a ", "…", "...", " - ", " – ", "-", "–"] {
                    if let Some((min, max)) = body.split_once(sep) {
                        decimal(min)?;
                        decimal(max)?;
                        fields = [None, None, None, None, Some(0), Some(1)];
                        n = 2;
                        range = true;
                        break;
                    }
                }
                if !range {
                    decimal(body)?;
                    fields[if is_typical { 1 } else { 0 }] = Some(0);
                    n = 1;
                }
            }
        }
    }
    if pieces.len() != n {
        return None;
    }
    if let Some(tp) = trailing_typ {
        if fields[1].is_some() {
            return None;
        }
        fields[1] = Some(pieces.len());
        pieces.push(tp);
    }
    let (stored, unit) = store_units(&pieces);
    let get = |k: Option<usize>| k.and_then(|k| stored[k].clone());
    Some(OuterDiameter {
        nominal: get(fields[0]),
        typical: get(fields[1]),
        plus: get(fields[2]),
        minus: get(fields[3]),
        min: get(fields[4]),
        max: get(fields[5]),
        unit,
    })
}

fn is_zero_text(t: &str) -> bool {
    num(split_stored(t).0) == Some(0.0)
}

/// The outer diameter in the ISO 129 / ASME deviation style, with the stored digits
/// and unit: `8.2 mm` (nominal only), `12.5 ± 0.8 mm` (symmetric),
/// `8.2 +0.4/−0.2 mm` (asymmetric), `6,2 +0,2/0 mm` (a zero deviation without
/// sign), `2.1 to 2.6 mm` (limits without a nominal), `≤ 8.5 mm` or `≥ 6.6 mm`
/// (one limit), `8.2 +0.3 mm` or `8.2 −0.2 mm` (nominal and one deviation).
/// Empty when nothing is known.
pub fn outer_diameter_text(d: &OuterDiameter) -> String {
    // When all numbers share the same unit, it is written once at the end. When any
    // number carries its own differing unit (`15 mm ± 1 µm`), every non-zero number
    // without its own unit shows the shared unit next to it.
    let mixed = [&d.nominal, &d.typical, &d.plus, &d.minus, &d.min, &d.max].into_iter().flatten().any(|v| split_stored(v).1.is_some());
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
        (None, _, _, None, None) => String::new(),
    };
    let finish = |body: String| if mixed || shared.is_empty() { body } else { format!("{body} {shared}") };
    match (main.is_empty(), &d.typical) {
        (true, None) => String::new(),
        (true, Some(t)) => finish(format!("typ. {}", with_u(t))),
        (false, None) => finish(main),
        (false, Some(t)) => format!("{} (typ. {})", finish(main), finish(with_u(t))),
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

    /// A stored end in mm: its own unit if it carries one (`"0.31 in"`), otherwise
    /// the shared `unit` (missing = mm).
    fn end_mm(&self, v: &str) -> Option<f64> {
        let (digits, own) = split_stored(v);
        let n = num(digits)?;
        Some(match own {
            Some(u) => n * unit_mm(u)?,
            None => n * unit_mm(self.unit.as_deref().unwrap_or(""))?,
        })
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
    let (_, pieces) = scan(rest);
    let body = without_units(rest);
    let (min, max) = split_window(body.trim())?;
    decimal(min)?;
    decimal(max)?;
    if pieces.len() != 2 {
        return None;
    }
    let (stored, unit) = store_units(&pieces);
    Some(ClampingRange { count, min: stored[0].clone()?, max: stored[1].clone()?, unit })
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
