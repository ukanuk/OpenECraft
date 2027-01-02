# ADR 0021: Cable outer diameters and clamping ranges stored as printed decimal text with units

- **Status:** Accepted
- **Date:** 2027-01-01 (revised 2027-01-02)

## Context

Cable data sheets state outer diameters in several forms:

- Nominal only: Belden 2412 `0.224 in`, Lapp ÖLFLEX 190 602002 `6.4 mm`.
- Typical / approximate: Helukabel UNIPUR 18120 `approx. 5.8 mm` (also printed `ca.`, `~`, `≈`, `typ.`).
- Symmetric deviation: Prysmian BFOU(I) 20110639 `12.5 ± 0.8 mm`, Molex 1210180467 `5,5 +/-0,2 mm`,
  Balluff cordsets such as BCC030L `4.30 mm ±0.20 mm`, Heraeus gold bonding wire `15 µm ± 1 µm` and `0.60 mil ± 0.04 mil`.
- Asymmetric deviation: Molex 1210180032 `6,2 +0,2/-0 mm` and 1210180022 `5,1 +0,2/-0 mm`.
- Limits without a nominal: Helukabel HELUTHERM 400 50901 `2.1 - 2.6 mm`.
- One limit only: igus chainflex CF880.05.12 `max. 8.5 mm`.
- Mixed units in one dimension: precision drawings write e.g. `15 mm ± 1 µm`.

Storing these as binary floating-point numbers in millimetres loses three things:

1. **Significant digits.** Trailing zeros carry tolerance information (`0.60 mil` vs `0.6 mil`,
   `9.0 mm` vs `9 mm`, Balluff `4.30 mm ±0.20 mm`). Rounding to 0.001 mm also collapses sub-millimetre wires such as bonding
   wires (8–500 µm).
2. **Real zeros vs unknown.** Treating `0` as "not known" cannot distinguish an omitted value from
   a printed zero deviation such as Molex's `+0,2/-0`.
3. **Printed units and form.** Converting `0.224 in` or `15 µm` to mm on save destroys the printed
   number, and converting `± 0.8` to min/max destroys the printed deviation. OpenECraft does not
   require millimetres: [docs/architecture/properties.md](../architecture/properties.md) already states
   that "Values carry their unit (`10 A`, `2.5 mm²`)" and "values are converted to SI before
   calculating". Storing printed units and converting only when comparing matches the rest of the
   property system.

### Why there is no separate typical value

An earlier draft of this ADR stored typical / approximate diameters in a separate `typical` field next
to `nominal`, mirroring the IEC 61360 / ECLASS level types MIN, NOM, TYP and MAX. That was dropped on
2027-01-02:

- No real data sheet found gives both a nominal and a typical outer diameter for the same cable
  (about 30 catalog searches, plus the machine-readable samples below).
- ECLASS 17.0 defines the cable outer diameter as one plain measured value, "Outer diameter of the
  cable" (`0173-1#02-BAD974#007`, REAL_MEASURE). None of the cable classes checked uses separate
  MIN / NOM / TYP / MAX levels for it. The ECLASS property "Nominal diameter of the cable" that some
  classes list is defined like the conductor size, not as a second outer-diameter value.
- The only real manufacturer data files obtained, Coroplast Coroflex cables published by the
  [VWS4LS project](https://github.com/VWS4LS/vws4ls-subproject-results), store the outer diameter as
  one text with the tolerance inside it (`6.2 mm (± 0.2)`, `14.4 (-0.6)`).
- Every calculation that uses the diameter (gland fit, conduit fill, bend radius) needs one value
  plus its tolerance or limits. Whether the data sheet wrote "approx." or "typ." is wording, not
  engineering data.

So a diameter printed as approximate or typical is stored as the plain value: Helukabel
`approx. 5.8 mm` is `nominal` `"5.8"`. The field keeps the name `nominal` because that is the
name already used by the stored data, the CSV column and the property `part.outer_diameter_nominal`;
it means "the diameter value as printed", whether or not the data sheet calls it nominal.

### Why entry is field by field

An earlier draft let the user type data-sheet notation such as `typ. 8.2 ± 0.3 mm` or
`2.1 - 2.6 mm` into one text box, and a parser split it into the fields. Splitting notation is a can
of worms: a spaced `-` was read as a range, `.5 mm` was stored as `5`, `typ.` was dropped when
combined with a tolerance, words and units were case-sensitive, and CSV import silently dropped an
unreadable value. The owner asked for a simple parser, so each value is now entered in its own field.

## Decision

### Storage

1. **Every number is stored as its printed decimal text (a JSON string), never rounded or trimmed.**
   Decimal commas (`5,5`) and trailing zeros (`0.60`, `9.0`) stay as printed. Older JSON files with
   plain numbers still deserialize and are written back as strings.
2. **Missing means unknown; `0` is a real zero.** Every field is optional (blank in the editor).
3. **One shared toleranced type for cable diameters, `TolerancedDiameter`** (`OuterDiameter` is its
   name for the cable outer diameter). Its fields are `nominal`, `plus`, `minus`, `min`, `max`
   and `unit`.
   - `plus` and `minus` are relative to `nominal`, keeping tolerances as printed deviations.
   - Limits without a value use `min` and `max`; one limit only uses `max` or `min`.
   - It is used for cable diameters only, not for cable lengths. A clamping opening keeps its own
     `{count, min, max, unit}` record, but its `min` and `max` use the same printed-text rules,
     the same number-and-unit parser and the same compact unit rule.
   - Files from the earlier draft that hold `typical` still load: `typical` becomes `nominal`
     when there is no `nominal`; when both are present, `nominal` wins. The value is written back
     as `nominal`.
4. **Compact per-number units.**
   - In the normal case where all numbers have the same unit (including repeated units such as
     Heraeus `15 µm ± 1 µm` or `0.60 mil ± 0.04 mil`), one shared `unit` field holds it and every
     number stores only its digits.
   - When units differ within one dimension (e.g. `15 mm ± 1 µm` or `1 × 0.5 in to 20 mm`), the
     shared unit is the unit field if one was given, otherwise the unit of the first number that has
     one, and only a number whose unit differs carries its own unit in its string
     (`{"nominal":"15","plus":"1 µm","minus":"1 µm","unit":"mm"}`). Units that name the same unit
     (`mm` and `MM`, `µm`, `μm` and `um`) count as the same.
   - Numbers are converted to millimetres only for checks and comparisons (`mil = 0.0254 mm`,
     `µm = 0.001 mm`).
5. **Clamping ranges** store a list of `{count, min, max, unit}` openings with the same printed
   decimal text and compact per-number unit rule (`count: 1` omitted from JSON). Several openings
   are separated by ` | ` in text and CSV; a comma is always a decimal comma. This matches ECLASS,
   where a cable gland's clamping range is two separate properties, "min. sealing range"
   (`AAH508`) and "max. sealing range" (`AAH509`).
6. **No invented midpoint.** When a cable has limits without a value, selecting the cable part
   does not invent a midpoint or use a single limit.

### Entry

1. **Editor, outer diameter:** separate fields for the value (`nominal`), upper deviation, lower
   deviation, minimum, maximum and the shared unit (blank = mm). The combined text is shown
   read-only under them.
2. **Editor, clamping range:** a small table with one row per opening: count, minimum, maximum and
   unit, with Add and Remove. The combined notation is shown read-only under the table.
3. **CSV, outer diameter:** one column per value: `Outer diameter` (the value), `Outer diameter
   plus`, `Outer diameter minus`, `Outer diameter min` and `Outer diameter max`. On export, each
   non-empty cell holds the digits and the unit that applies to that number (its own unit, otherwise
   the shared unit), so the unit is not lost. On import, each cell is read by the number-and-unit
   parser.
4. **CSV, clamping range:** one `Clamping range` cell with the list notation
   `N × MIN to MAX unit`, several openings separated by `|` only. The count and `×` may be left
   out (count 1). Older separate `Clamping range min` / `Clamping range max` columns are still read.
5. **Unreadable input is never silently dropped.** An outer-diameter cell or clamping cell that
   cannot be read stops the CSV import with an error naming the part, the column and the text. In
   the editor, an unreadable field is shown in red and the stored value is kept until the field is
   readable again.

### The number-and-unit parser

The only parser for a diameter is `parse_number_unit`: one number with an optional unit. The
clamping CSV cell uses it for each end.

**Accepted**

- A whole number or decimal: `8`, `8.2`, `8.20`, `0.60`.
- A decimal comma: `5,5`, `6,2`. The comma or point is kept as typed.
- A leading decimal separator with no digit before it: `.5`, `,5`. It is kept as typed and read as
  0.5 (an earlier draft stored `.5 mm` as `5`).
- An optional unit after the number, with or without spaces: `8.2 mm`, `8.2mm`, `0.224 in`,
  `15 µm`, `0.60 mil`, `0.25 "`. Known length units: `mm`, `cm`, `m`, `km`, `µm` / `μm` /
  `um`, `in` / `"`, `ft`, `mil` / `mils`.
- Blank text (or only spaces): read as "not known", stored as missing, never as 0.

**Ignored**

- Spaces before and after the whole text, and spaces between the number and its unit.
- The case of the unit: `MM`, `In`, `MIL` are read as `mm`, `in`, `mil`. The unit is stored as
  typed.

**Rejected** (the editor marks the field; CSV import reports an error)

- More than one number, or any notation around the number: `8.2 ± 0.3 mm`, `8.2 +0.3/-0.2`,
  `2.1 - 2.6 mm`, `2.1 to 2.6 mm`, `max. 8.5`, `≤ 8.5`, `8.2 mm (7.9 - 8.5 mm)`.
- Words: `approx. 5.8`, `typ. 5.8`, `about`.
- Signs: `-1`, `+1`, `−1`.
- A trailing separator or a separator alone: `8.`, `5,`, `.`.
- More than one separator: `1.2.3`, `8,2,1`.
- Fractions (`1/2 in`), percentages (`4%`), thousands separators.
- A unit that is not a known length unit: `8 nm`, `8 kg`. (`nm` is not in the length unit list;
  supporting every SI prefix for every unit is a separate units issue.)
- Text after the unit: `8.2 mm max`.

The clamping CSV cell additionally accepts `N ×` (also `x`, `X`) before the window, the range word
`to` (also `bis`, `à`, `a`, any case) between the ends, and `|` between openings. It rejects a
dash between the ends, `;` or a line break between openings, and an empty opening.

### Display and read-only properties

1. **Ranges of measured values use `to`** (`2.1 to 2.6 mm`, `4 × 6.5 to 9.0 mm`), following NIST
   SP 811 §7.7 ("because the dash could be misinterpreted as a minus sign"). Stored text and CSV
   keep English `to`; on screen it is translated (`bis`, `à`, `a`). An en dash remains fine
   between designations that cannot be read as signed numbers, such as thread names (`M3–M10`,
   `PG 7–PG 21`), matching general style guides such as the Chicago Manual of Style. Counts use
   the Unicode multiplication sign `×`.
2. **Deviations follow ISO 129 / ASME Y14.5** (`12.5 ± 0.8 mm`, `6,2 +0,2/0 mm` with plain `0` for
   a zero deviation, `≤ 8.5 mm`, `≥ 6.6 mm`). When units differ, every non-zero number shows its
   unit (`15 mm ± 1 µm`).
3. **Read-only properties for custom project formats.** Alongside the combined text properties
   `part.outer_diameter` and `part.clamping_range`, each outer-diameter field is exposed as its own
   read-only length property: `part.outer_diameter_nominal`,
   `part.outer_diameter_plus`, `part.outer_diameter_minus`, `part.outer_diameter_min` and
   `part.outer_diameter_max`. Formats can apply `convert()`, `unit_of()`, `round()` and `format()`
   to build any project-specific notation. Built-in property id 554 was
   `part.outer_diameter_typical`; it is kept as a reserved slot (`part.reserved_554`) so the ids
   after it do not move, and it is not reused.
4. **Combined display default left unchanged for now.** The owner leans toward a compact
   `8.2±0.3mm` default for tight drawings, whereas NIST SP 811 §7.7 recommends
   `63.2 m ± 0.1 m` or `(63.2 ± 0.1) m` ("but not `63.2 ± 0.1 m`"). Leaving the current default
   unchanged while providing the separate length properties lets projects customize the display
   without blocking the storage model.

## Alternatives considered

- **Floating-point millimetres (rounded to 0.001 mm).** Loses trailing zeros, collapses µm wires,
  and cannot distinguish unknown from 0.
- **Separate `nominal` and `typical` fields, or `approx: bool` / `level: nominal | typical`.**
  No data sheet or ECLASS data found gives both, and calculations need only one value. Dropped.
- **One text box with a notation parser.** Splitting notation is error-prone (see above); field by
  field entry avoids it.
- **Repeating the unit on every number whenever printed twice.** Adds JSON noise for typesetting
  differences (`15 µm ± 1 µm` vs `15 ± 1 µm`) that carry no extra data.
- **Nominal, min and max as text without deviations.** Loses the printed deviation (`± 0.8`,
  `+0,2/-0`).
- **Entered text plus derived numbers** (as InvenTree does). Stores every value twice and the two
  can disagree.

## Precedents

- Part-DB stores parameters with nullable `value_min`, `value_typical` and `value_max` plus a unit:
  [AbstractParameter.php](https://github.com/Part-DB/Part-DB-server/blob/master/src/Entity/Parameters/AbstractParameter.php).
- IEC 61360 / ECLASS give values level types MIN, NOM, TYP and MAX:
  [level type](https://eclass.eu/support/technical-specification/structure-and-elements/level-type).
  ECLASS 17.0 cable outer diameter `0173-1#02-BAD974#007` is a single REAL_MEASURE.
- The AAS JSON mapping writes Range `min` / `max` as JSON strings, and ranges with only min or only
  max are valid: [aas-specs](https://github.com/admin-shell-io/aas-specs).
- InvenTree keeps the entered text and a derived numeric value:
  [units](https://docs.inventree.org/en/latest/concepts/units/).
- SolidCraft models DimensionTolerance as PlusMinus or Limits and notes that `25` and `25.0` mean
  different tolerances: [solidcraft](https://github.com/tangency-labs/solidcraft).
- ASME Y14.5-2018, 5.3.1: in millimetres a zero deviation is written as a single 0, and tolerances
  have the same number of decimal places.
- NIST SP 811, section 7: use "to" instead of a dash in ranges; trailing zeros are significant;
  section 7.7 on repeating units or parenthesizing tolerances:
  [NIST SP 811 chapter 7](https://www.nist.gov/pml/special-publication-811/nist-guide-si-chapter-7-rules-and-style-conventions-expressing-values).
- RFC 8259 lets implementations limit JSON numbers to IEEE 754 binary64, so a JSON number cannot be
  relied on to keep the printed digits.

## Links

- [Parts feature documentation](../features/parts.md)
- [Properties architecture](../architecture/properties.md)
- Fork pull request [ukanuk/OpenECraft#11](https://github.com/ukanuk/OpenECraft/pull/11)
