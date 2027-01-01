# ADR 0021: Cable dimensions keep the printed digits and unit

| | |
| --- | --- |
| **Status** | Accepted 2026-12-31 (decided by the maintainer; recorded with the change in the fork pull request #11) |
| **Roadmap item** | Parts database: typed cable outer diameter and clamping range |

## Context

Cable data sheets give the outer diameter in several forms: a nominal only (Belden 2412 `0.224 in`,
Lapp ÖLFLEX 190 `6.4 mm`), a nominal with a symmetric tolerance (Prysmian BFOU(I) `12.5 ± 0.8 mm`,
Molex `5,5 +/-0,2 mm`), an asymmetric tolerance with a printed zero (Molex `6,2 +0,2/-0 mm`), limits
without a nominal (Helukabel HELUTHERM 400 `2.1 - 2.6 mm`) or one limit (igus CF880.05.12 `max. 8.5 mm`).
Units differ too: Heraeus gold bonding wire is given as `15 µm ± 1 µm` and `0.60 mil ± 0.04 mil`.
Clamping ranges of glands and grommets are printed as `4 × 6.5 to 9.0 mm` or
`1 × 1 to 9.5 mm | 4 × 1 to 14.5 mm`.

The first version of the typed fields stored nominal, minimum and maximum as floating-point numbers in
mm, with 0 meaning "not known". That lost information: `0.60` became 0.6, `0.224 in` became a converted
millimetre value, a tolerance became computed limits (`12.5 ± 0.8` became 11.7 and 13.3, so the printed
`0.8` was gone), and a printed deviation of 0 could not be told from a missing one.

## Decision

- **Printed digits.** Every outer-diameter and clamping-range number is stored as the decimal text
  exactly as printed (a JSON string such as `"8.20"`, `"0.60"`, `"5,5"`), never rounded or trimmed. A
  decimal comma is kept. Numbers are parsed only to check or compare them. There is no rounding to
  0.001 mm and no trimming of trailing zeros.
- **Printed unit.** The unit printed next to the values is stored (`mm`, `cm`, `m`, `in`, `ft`, `mil`,
  `µm`; `um` is read as µm). It is converted to millimetres only for comparison: the gland fit check,
  the quality checks and the diameter copied onto a cable. A missing unit means mm.
- **Unknown is missing.** A value that is not known is left out of the JSON (or `null`), never 0. A
  stored `0` is a real zero, as in the lower deviation of Molex `6,2 +0,2/-0 mm`.
- **Stored as printed: nominal plus deviations.** `outer_diameter` holds `nominal`, `plus`, `minus`,
  `min`, `max` and `unit`, all optional strings. A tolerance is kept as the printed deviations, so
  `12.5 ± 0.8 mm` is `{"nominal":"12.5","plus":"0.8","minus":"0.8","unit":"mm"}` and
  `6,2 +0,2/-0 mm` is `{"nominal":"6,2","plus":"0,2","minus":"0","unit":"mm"}`. Limits without a
  nominal use `min` and `max`. A diameter printed as approximate keeps that
  marker: `approx. 5.8 mm` is `{"nominal":"5.8","unit":"mm","approx":true}` and is
  written back as `approx. 5.8 mm`. This is the simplest model that gives every data-sheet form above back
  unchanged in its digits and form: text → JSON → text keeps `0.8`, `0`, `0.60` and `approx.`. A unit printed after each number (`15 µm ± 1 µm`) is stored once and written once at the end (`15 ± 1 µm`), which is the notation used throughout. Storing nominal, min and
  max would lose the digits of the deviations and could not tell a printed 0 deviation from none.
- **Clamping range.** Each opening stores `count` (missing means 1), `min` and `max` as printed text,
  and `unit`.
- **Notation.** Ranges use `to` instead of a dash, which can be read as a minus: `2.1 to 2.6 mm`,
  `4 × 6.5 to 9.0 mm`, several openings separated by ` | `. Tolerances use the deviation style:
  `12.5 ± 0.8 mm`, `8.2 +0.4/−0.2 mm` (U+2212), a zero deviation as plain `0` without sign
  (`6,2 +0,2/0 mm`), one limit `≤ 8.5 mm` or `≥ 6.6 mm`. The parser also accepts ASCII input
  (`x`, `-`, `+/-`, `<=`, `>=`), `max.`, `min.` and `approx.`. The read-only combined display in the
  editor, the part summary and the properties `part.outer_diameter` and `part.clamping_range` use
  this notation.
- **Range word in the user's language.** `to` is English. Stored text and CSV stay
  canonical with `to`. The parser also reads the range words `bis`, `à` and `a`, and
  the ASCII and en dash forms. Wherever the combined text is shown to users (the
  editor display and fields, the part summary, the properties `part.outer_diameter`
  and `part.clamping_range`, and the clamping hint), the range word is translated
  with `tr`: German `bis`, French `à`, Spanish `a`. Decimal separators are not
  changed for the language: the app localizes computed numbers elsewhere, but these
  digits are the printed ones and are shown as stored.
- **CSV.** One text cell `Outer diameter` holds the notation, which carries the digits and the unit,
  and one cell `Clamping range`; this is lossless. Older separate min / max columns are still read.

## Consequences

- Positive: what the data sheet prints can be shown again exactly, including trailing zeros, decimal
  commas, units and zero deviations; checks still work in millimetres.
- Negative: readers must parse the text to compute; comparisons use binary floating point, which is
  fine for checks but not a stored value. Older files of this unmerged branch that stored numbers are
  read as text, but a JSON number has already lost trailing zeros.
- Rules out: 0 as "not known" for these fields; storing converted millimetre values; storing a
  tolerance only as computed limits.

## Alternatives considered

- **Nominal, min and max as numbers in mm.** Simple for checks, but lossy for digits, units and the
  printed deviations.
- **Nominal, min and max as text.** Keeps digits of limits, but `± 0.8` and `+0,2/-0` would be stored
  as computed limits and could not be written back as printed.
- **Entered text plus derived numbers** (as InvenTree does). Keeps the text, but stores every value
  twice and the two can disagree.
- **A form discriminator.** Not needed: which fields are present tells the form.

## Precedents

- Part-DB stores parameters with nullable `value_min`, `value_typical` and `value_max` plus a unit:
  [AbstractParameter.php](https://github.com/Part-DB/Part-DB-server/blob/master/src/Entity/Parameters/AbstractParameter.php).
- IEC 61360 / ECLASS give values level types MIN, NOM, TYP and MAX:
  [level type](https://eclass.eu/support/technical-specification/structure-and-elements/level-type).
- The AAS JSON mapping writes Range `min` / `max` as JSON strings, and ranges with only min or only
  max are valid: [aas-specs](https://github.com/admin-shell-io/aas-specs).
- InvenTree keeps the entered text and a derived numeric value:
  [units](https://docs.inventree.org/en/latest/concepts/units/).
- SolidCraft models DimensionTolerance as PlusMinus or Limits and notes that `25` and `25.0` mean
  different tolerances: [solidcraft](https://github.com/tangency-labs/solidcraft).
- ASME Y14.5-2018, 5.3.1: in millimetres a zero deviation is written as a single 0, and tolerances
  have the same number of decimal places.
- NIST SP 811, section 7: use "to" instead of a dash in ranges; trailing zeros are significant:
  [NIST SP 811 chapter 7](https://www.nist.gov/pml/special-publication-811/nist-guide-si-chapter-7-rules-and-style-conventions-expressing-values).
- RFC 8259 lets implementations limit JSON numbers to IEEE 754 binary64, so a JSON number cannot be
  relied on to keep the printed digits.

## Links

- [Parts feature documentation](../features/parts.md)
- Fork pull request [ukanuk/OpenECraft#11](https://github.com/ukanuk/OpenECraft/pull/11)
