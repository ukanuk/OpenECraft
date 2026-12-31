//! Typed threads of a part and the pre-threaded hubs of an enclosure. A gland, locknut
//! or similar fitting lists its threads; an enclosure lists hubs as a thread plus a
//! count. [`crate::Part::fits_thread`] and [`crate::Part::fits_hubs_of`] match them
//! beside the clamping fit of a cable gland.

use crate::{length_mm, Part};
use serde::{Deserialize, Serialize};

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

fn count_one() -> u32 {
    1
}

fn is_one(v: &u32) -> bool {
    *v == 1
}

/// Keys of the technical data that the typed thread fields replace.
pub const THREAD_KEYS: [&str; 3] = ["Thread", "Threads", "Hubs"];

/// Standard of a thread: NPT, ISO metric, or PG.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThreadStandard {
    /// ASME B1.20.1 pipe thread.
    #[serde(alias = "NPT", alias = "npt")]
    Npt,
    /// ISO metric thread, with pitch in millimetres (`M20x1.5`).
    #[default]
    #[serde(
        alias = "Metric",
        alias = "ISO",
        alias = "iso",
        alias = "metric",
        alias = "m"
    )]
    Metric,
    /// Stahlpanzerrohr thread (`PG 13.5`).
    #[serde(alias = "PG", alias = "Pg", alias = "pg")]
    Pg,
}

/// Whether a thread is cut on the outside of a fitting or on the inside of a hole.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThreadGender {
    /// Male thread, as on the entry of a cable gland.
    #[default]
    #[serde(alias = "External", alias = "external", alias = "male")]
    External,
    /// Female thread, as in a locknut or an enclosure hub.
    #[serde(alias = "Internal", alias = "internal", alias = "female")]
    Internal,
}

impl ThreadGender {
    /// The other gender: external into internal.
    pub fn complementary(self) -> Self {
        match self {
            ThreadGender::External => ThreadGender::Internal,
            ThreadGender::Internal => ThreadGender::External,
        }
    }

    fn key(self) -> &'static str {
        match self {
            ThreadGender::External => "external",
            ThreadGender::Internal => "internal",
        }
    }
}

/// One thread of a part: standard, size, pitch, length and gender.
///
/// Pitch is millimetres for a metric thread and threads per inch for NPT and PG.
/// Length is millimetres; 0 means it is not given. Size is the designation without
/// the standard (`20`, `1/2`, `13.5`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Thread {
    pub standard: ThreadStandard,
    pub size: String,
    /// Pitch: mm for metric, TPI for NPT and PG; 0 = not given.
    #[serde(skip_serializing_if = "is_zero")]
    pub pitch: f32,
    /// Thread length, mm; 0 = not given.
    #[serde(skip_serializing_if = "is_zero")]
    pub length: f32,
    pub gender: ThreadGender,
}

impl Default for Thread {
    fn default() -> Self {
        Self {
            standard: ThreadStandard::Metric,
            size: String::new(),
            pitch: 0.0,
            length: 0.0,
            gender: ThreadGender::External,
        }
    }
}

impl Thread {
    /// Whether the size is empty.
    pub fn is_empty(&self) -> bool {
        self.size.trim().is_empty()
    }

    /// Canonical designation: `1/2" NPT`, `1/2-14 NPT`, `M20x1.5`, `PG 13.5`.
    pub fn designation(&self) -> String {
        match self.standard {
            ThreadStandard::Npt => {
                let size = npt_size(&self.size);
                match npt_tpi(&size) {
                    Some(tpi) if pitches_agree(self.pitch, tpi) || self.pitch == 0.0 => {
                        format!("{size}\" NPT")
                    }
                    _ if self.pitch > 0.0 => format!("{size}-{} NPT", fmt_num(self.pitch)),
                    _ => format!("{size}\" NPT"),
                }
            }
            ThreadStandard::Metric => {
                let size = metric_size(&self.size);
                if self.pitch > 0.0 {
                    format!("M{size}x{}", fmt_num(self.pitch))
                } else {
                    format!("M{size}")
                }
            }
            ThreadStandard::Pg => format!("PG {}", pg_size(&self.size)),
        }
    }

    /// Designation with gender and optional length, as CSV and the editor write it.
    pub fn text(&self) -> String {
        let mut out = format!("{} {}", self.designation(), self.gender.key());
        if self.length > 0.0 {
            out.push(' ');
            out.push_str(&fmt_num(self.length));
            out.push_str(" mm");
        }
        out
    }

    /// Whether `other` has the same standard, size and pitch and the complementary gender.
    pub fn mates(&self, other: &Thread) -> bool {
        self.standard == other.standard
            && sizes_agree(self.standard, &self.size, &other.size)
            && pitches_agree(self.pitch, other.pitch)
            && self.gender == other.gender.complementary()
    }
}

/// One hub of an enclosure: a thread and how many openings of that thread it has.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hub {
    pub thread: Thread,
    /// How many hubs of this thread. Missing in a file means 1.
    #[serde(default = "count_one", skip_serializing_if = "is_one")]
    pub count: u32,
}

impl Default for Hub {
    fn default() -> Self {
        Self {
            thread: Thread {
                gender: ThreadGender::Internal,
                ..Thread::default()
            },
            count: 1,
        }
    }
}

impl Hub {
    /// Whether the thread size is empty.
    pub fn is_empty(&self) -> bool {
        self.thread.is_empty()
    }
}

/// Threads in CSV / editor notation, separated by ` | `.
pub fn threads_text(threads: &[Thread]) -> String {
    threads
        .iter()
        .filter(|t| !t.is_empty())
        .map(Thread::text)
        .collect::<Vec<_>>()
        .join(" | ")
}

/// Hubs in CSV / editor notation: `2 x 1/2" NPT internal`.
pub fn hubs_text(hubs: &[Hub]) -> String {
    hubs.iter()
        .filter(|h| !h.is_empty())
        .map(|h| format!("{} x {}", h.count.max(1), h.thread.text()))
        .collect::<Vec<_>>()
        .join(" | ")
}

/// Threads from [`threads_text`], or from designations without gender (then external).
pub fn parse_threads_text(text: &str) -> Option<Vec<Thread>> {
    parse_list(text, |piece| {
        parse_thread_text(piece, ThreadGender::External)
    })
}

/// Hubs from [`hubs_text`]. A missing gender is internal; a missing count is 1.
pub fn parse_hubs_text(text: &str) -> Option<Vec<Hub>> {
    parse_list(text, parse_hub_text)
}

/// One thread from a designation such as `1/2" NPT`, `1/2-14 NPT`, `M20x1.5`, `PG 13.5`.
pub fn parse_thread_text(text: &str, default_gender: ThreadGender) -> Option<Thread> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let (rest, length) = split_length(text);
    let (rest, gender) = split_gender(rest, default_gender);
    let (rest, length) = if length > 0.0 {
        (rest, length)
    } else {
        split_length(rest)
    };
    let mut thread = parse_designation(rest)?;
    thread.gender = gender;
    thread.length = length;
    Some(thread)
}

fn parse_hub_text(text: &str) -> Option<Hub> {
    let (count, rest) = split_count(text);
    let thread = parse_thread_text(rest, ThreadGender::Internal)?;
    Some(Hub { thread, count })
}

fn parse_list<T>(text: &str, parse: impl Fn(&str) -> Option<T>) -> Option<Vec<T>> {
    let text = text.trim();
    if text.is_empty() {
        return Some(Vec::new());
    }
    let pieces: Vec<&str> = if text.contains('|') {
        text.split('|').collect()
    } else if text.contains(';') {
        text.split(';').collect()
    } else {
        text.split('\n').collect()
    };
    let mut out = Vec::new();
    for piece in pieces {
        let piece = piece.trim();
        if piece.is_empty() {
            continue;
        }
        out.push(parse(piece)?);
    }
    (!out.is_empty()).then_some(out)
}

fn parse_designation(text: &str) -> Option<Thread> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let upper = text.to_ascii_uppercase();
    if upper.contains("NPT") {
        return parse_npt(text);
    }
    if upper.starts_with("PG") {
        return parse_pg(text);
    }
    if upper.starts_with('M') && upper.chars().nth(1).is_some_and(|c| c.is_ascii_digit()) {
        return parse_metric(text);
    }
    None
}

fn parse_npt(text: &str) -> Option<Thread> {
    let cleaned = text.replace('"', " ").replace("''", " ");
    let upper = cleaned.to_ascii_uppercase();
    let body = upper.replace("NPT", " ");
    let body = body.split_whitespace().collect::<Vec<_>>().join(" ");
    if body.is_empty() {
        return None;
    }
    let (size, pitch) = split_npt_size_pitch(&body)?;
    let size = npt_size(&size);
    let pitch = if pitch > 0.0 {
        pitch
    } else {
        npt_tpi(&size).unwrap_or(0.0)
    };
    Some(Thread {
        standard: ThreadStandard::Npt,
        size,
        pitch,
        ..Thread::default()
    })
}

fn split_npt_size_pitch(body: &str) -> Option<(String, f32)> {
    let body = body.trim();
    if let Some((size, pitch)) = body.rsplit_once('-') {
        if pitch.chars().all(|c| c.is_ascii_digit() || c == '.')
            && size.chars().any(|c| c.is_ascii_digit())
            && !size.ends_with('/')
        {
            let pitch = pitch
                .parse::<f32>()
                .ok()
                .filter(|v| v.is_finite() && *v > 0.0)?;
            return Some((size.trim().to_string(), pitch));
        }
    }
    Some((body.to_string(), 0.0))
}

fn parse_metric(text: &str) -> Option<Thread> {
    let rest = text.trim().trim_start_matches(['M', 'm']).trim();
    let rest = rest.replace(',', ".");
    let (size, pitch) = if let Some((size, pitch)) = rest.split_once(['x', 'X']) {
        let pitch = pitch
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && *v > 0.0)?;
        (size.trim().to_string(), pitch)
    } else {
        (rest, 0.0)
    };
    let size = metric_size(&size);
    if size.is_empty() || !size.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return None;
    }
    Some(Thread {
        standard: ThreadStandard::Metric,
        size,
        pitch,
        ..Thread::default()
    })
}

fn parse_pg(text: &str) -> Option<Thread> {
    let rest = text.trim().get(2..)?.trim().replace(',', ".");
    let size = pg_size(&rest);
    if size.is_empty() || !size.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return None;
    }
    let pitch = pg_tpi(&size).unwrap_or(0.0);
    Some(Thread {
        standard: ThreadStandard::Pg,
        size,
        pitch,
        ..Thread::default()
    })
}

fn split_gender(text: &str, default: ThreadGender) -> (&str, ThreadGender) {
    let trimmed = text.trim();
    for (word, gender) in [
        ("external", ThreadGender::External),
        ("internal", ThreadGender::Internal),
        ("male", ThreadGender::External),
        ("female", ThreadGender::Internal),
    ] {
        if let Some(rest) = strip_suffix_ignore_ascii_case(trimmed, word) {
            return (rest.trim_end(), gender);
        }
        if let Some(rest) = strip_prefix_ignore_ascii_case(trimmed, word) {
            return (rest.trim_start(), gender);
        }
    }
    (trimmed, default)
}

fn split_length(text: &str) -> (&str, f32) {
    let text = text.trim();
    let Some((head, last)) = text.rsplit_once(char::is_whitespace) else {
        return (text, 0.0);
    };
    if let Some(mm) = length_mm(last).filter(|v| v.is_finite() && *v > 0.0) {
        if last.chars().any(|c| c.is_ascii_alphabetic()) {
            return (head.trim_end(), mm);
        }
    }
    if last.eq_ignore_ascii_case("mm")
        || last.eq_ignore_ascii_case("cm")
        || last.eq_ignore_ascii_case("in")
    {
        if let Some((head, num)) = head.rsplit_once(char::is_whitespace) {
            if let Some(mm) =
                length_mm(&format!("{num} {last}")).filter(|v| v.is_finite() && *v > 0.0)
            {
                return (head.trim_end(), mm);
            }
        }
    }
    (text, 0.0)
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

fn strip_suffix_ignore_ascii_case<'a>(text: &'a str, suffix: &str) -> Option<&'a str> {
    let n = suffix.len();
    if text.len() >= n && text[text.len() - n..].eq_ignore_ascii_case(suffix) {
        let rest = &text[..text.len() - n];
        if rest.is_empty() || rest.ends_with(char::is_whitespace) {
            return Some(rest);
        }
    }
    None
}

fn strip_prefix_ignore_ascii_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    if text.len() >= prefix.len() && text[..prefix.len()].eq_ignore_ascii_case(prefix) {
        let rest = &text[prefix.len()..];
        if rest.is_empty() || rest.starts_with(char::is_whitespace) {
            return Some(rest);
        }
    }
    None
}

fn npt_size(size: &str) -> String {
    let s = size
        .trim()
        .trim_matches('"')
        .replace([' ', '_'], "-")
        .replace("--", "-");
    s.trim_matches('-').to_string()
}

fn metric_size(size: &str) -> String {
    size.trim().trim_start_matches(['M', 'm']).replace(',', ".")
}

fn pg_size(size: &str) -> String {
    size.trim().replace(',', ".")
}

fn sizes_agree(standard: ThreadStandard, a: &str, b: &str) -> bool {
    match standard {
        ThreadStandard::Npt => npt_size(a).eq_ignore_ascii_case(&npt_size(b)),
        ThreadStandard::Metric => metric_size(a) == metric_size(b),
        ThreadStandard::Pg => pg_size(a) == pg_size(b),
    }
}

fn pitches_agree(a: f32, b: f32) -> bool {
    a == 0.0 || b == 0.0 || (a - b).abs() < 1e-3
}

fn npt_tpi(size: &str) -> Option<f32> {
    Some(match npt_size(size).as_str() {
        "1/16" | "1/8" => 27.0,
        "1/4" | "3/8" => 18.0,
        "1/2" | "3/4" => 14.0,
        "1" | "1-1/4" | "1-1/2" | "2" => 11.5,
        "2-1/2" | "3" | "3-1/2" | "4" | "5" | "6" => 8.0,
        _ => return None,
    })
}

fn pg_tpi(size: &str) -> Option<f32> {
    Some(match pg_size(size).as_str() {
        "7" => 20.0,
        "9" | "11" | "13.5" | "16" => 18.0,
        "21" | "29" | "36" | "42" | "48" => 16.0,
        _ => return None,
    })
}

fn fmt_num(v: f32) -> String {
    if (v - v.round()).abs() < 1e-4 {
        format!("{}", v.round() as i32)
    } else {
        let s = format!("{v:.3}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

impl Part {
    /// Whether some thread of this part mates with `thread`. `None` when the part has none.
    pub fn fits_thread(&self, thread: &Thread) -> Option<bool> {
        (!self.threads.is_empty()).then(|| self.threads.iter().any(|t| t.mates(thread)))
    }

    /// Whether some thread of this part mates with some hub of `enclosure`. `None` when
    /// either side has no threads or hubs.
    pub fn fits_hubs_of(&self, enclosure: &Part) -> Option<bool> {
        if self.threads.is_empty() || enclosure.hubs.is_empty() {
            return None;
        }
        Some(
            self.threads
                .iter()
                .any(|t| enclosure.hubs.iter().any(|h| t.mates(&h.thread))),
        )
    }

    /// Moves `Thread`, `Threads` and `Hubs` from the technical data into the typed fields.
    /// A typed value already set is kept. Returns how many lines moved.
    pub(crate) fn migrate_thread_data(&mut self) -> usize {
        let mut moved = 0;
        if self.threads.is_empty() {
            if let Some(text) = self
                .tech_value("Threads")
                .or_else(|| self.tech_value("Thread"))
                .map(str::to_string)
            {
                if let Some(threads) = parse_threads_text(&text)
                    .or_else(|| parse_thread_text(&text, ThreadGender::External).map(|t| vec![t]))
                {
                    self.threads = threads;
                    self.set_tech_value("Threads", None);
                    self.set_tech_value("Thread", None);
                    moved += 1;
                }
            }
        }
        if self.hubs.is_empty() {
            if let Some(text) = self.tech_value("Hubs").map(str::to_string) {
                if let Some(hubs) = parse_hubs_text(&text) {
                    self.hubs = hubs;
                    self.set_tech_value("Hubs", None);
                    moved += 1;
                }
            }
        }
        moved
    }
}

#[cfg(test)]
mod tests;
