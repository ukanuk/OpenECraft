# ADR 0021: Cable outer diameters and clamping ranges stored as printed decimal text with units

- **Status:** Accepted
- **Date:** 2027-01-01

## Context

Cable data sheets state outer diameters in several forms:

- Nominal only: Belden 2412 `0.224 in`, Lapp ÖLFLEX 190 602002 `6.4 mm`.
- Typical / approximate: Helukabel UNIPUR 18120 `approx. 5.8 mm` (also printed `ca.`, `~`, `≈`, `typ.`).
- Symmetric deviation: Prysmian BFOU(I) 20110639 `12.5 ± 0.8 mm`, Molex 1210180467 `5,5 +/-0,2 mm`,
  Heraeus gold bonding wire `15 µm ± 1 µm` and `0.60 mil ± 0.04 mil`.
- Asymmetric deviation: Molex 1210180032 `6,2 +0,2/-0 mm` and 1210180022 `5,1 +0,2/-0 mm`.
- Limits without a nominal: Helukabel HELUTHERM 400 50901 `2.1 - 2.6 mm`.
- One limit only: igus chainflex CF880.05.12 `max. 8.5 mm`.
- Mixed units in one dimension: precision drawings write e.g. `15 mm ± 1 µm`.

Storing these as binary floating-point numbers in millimetres loses four things:

1. **Significant digits.** Trailing zeros carry tolerance information (`0.60 mil` vs `0.6 mil`,
   `9.0 mm` vs `9 mm`). Rounding to 0.001 mm also collapses sub-millimetre wires such as bonding
   wires (8–500 µm).
2. **Real zeros vs unknown.** Treating `0` as "not known" cannot distinguish an omitted value from
   a printed zero deviation such as Molex's `+0,2/-0`.
3. **Printed units and form.** Converting `0.224 in` or `15 µm` to mm on save destroys the printed
   number, and converting `± 0.8` to min/max destroys the printed deviation. OpenECraft does not
   require millimetres: [docs/architecture/properties.md](../architecture/properties.md) already states
   that "Values carry their unit (`10 A`, `2.5 mm²`)" and "values are converted to SI before
   calculating". Storing printed units and converting only when comparing matches the rest of the
   property system.
4. **Nominal vs typical.** IEC 61360 / ECLASS distinguish NOM ("value as designated") from TYP
   ("value as typically present"), and a data sheet may state both.

## Decision

### Storage

1. **Every number is stored as its printed decimal text (a JSON string), never rounded or trimmed.**
   Decimal commas (`5,5`) and trailing zeros (`0.60`, `9.0`) stay as printed. Older JSON files with
   plain numbers still deserialize and are written back as strings.
2. **Missing means unknown; `0` is a real zero.** Every field of `OuterDiameter` is optional.
3. **Separate fields mirroring IEC 61360 / ECLASS (MIN, NOM, TYP, MAX).**
   - `nominal`, `typical`, `plus`, `minus`, `min`, `max`, `unit`.
   - `plus` and `minus` are relative to `nominal`, keeping tolerances as printed deviations.
   - `typical` is a separate field next to `nominal`, not a boolean `approx` or a `level` enum,
     so a data sheet can give both a nominal and a typical value without conflating them.
     `approx.`, `approx`, `ca.`, `~`, `≈`, `typ.` and `typical` parse into `typical`;
     `nom.`, `nominal` and bare numbers parse into `nominal`.
4. **Compact per-number units.**
   - In the normal case where all numbers have the same unit (including repeated units such as
     Heraeus `15 µm ± 1 µm` or `0.60 mil ± 0.04 mil`), one shared `unit` field holds it and every
     number stores only its digits.
   - When units differ within one dimension (e.g. `15 mm ± 1 µm` or `1 × 0.5 in to 20 mm`), the
     first unit becomes the shared `unit` and only a differing number carries its own unit in its
     string (`{"nominal":"15","plus":"1 µm","minus":"1 µm","unit":"mm"}`).
   - Numbers are converted to millimetres only for checks and comparisons (`mil = 0.0254 mm`,
     `µm = 0.001 mm`).
5. **Clamping ranges** store a list of `{count, min, max, unit}` openings with the same printed
   decimal text and compact per-number unit rule (`count: 1` omitted from JSON). Several openings
   are separated by ` | ` in text and CSV; a comma is always a decimal comma.
6. **No invented midpoint.** When a cable has limits without a nominal, selecting the cable part
   does not invent a midpoint or use a single limit.

### Display and read-only properties

1. **Ranges of measured values use `to`** (`2.1 to 2.6 mm`, `4 × 6.5 to 9.0 mm`), following NIST
   SP 811 §7.7 ("because the dash could be misinterpreted as a minus sign"). Stored text and CSV
   keep English `to`; on screen it is translated (`bis`, `à`, `a`). An en dash remains fine
   between designations that cannot be read as signed numbers, such as thread names (`M3–M10`,
   `PG 7–PG 21`), matching general style guides such as the Chicago Manual of Style.
2. **Deviations follow ISO 129 / ASME Y14.5** (`12.5 ± 0.8 mm`, `6,2 +0,2/0 mm` with plain `0` for
   a zero deviation, `≤ 8.5 mm`, `≥ 6.6 mm`, `typ. 5.8 mm`). When units differ, every non-zero
   number shows its unit (`15 mm ± 1 µm`).
3. **Read-only properties for custom project formats.** Alongside the combined text properties
   `part.outer_diameter` and `part.clamping_range`, each outer-diameter field is exposed as its own
   read-only length property: `part.outer_diameter_nominal`, `part.outer_diameter_typical`,
   `part.outer_diameter_plus`, `part.outer_diameter_minus`, `part.outer_diameter_min` and
   `part.outer_diameter_max`. Formats can apply `convert()`, `unit_of()`, `round()` and `format()`
   to build any project-specific notation.
4. **Combined display default left unchanged for now.** The owner leans toward a compact
   `8.2±0.3mm` default for tight drawings, whereas NIST SP 811 §7.7 recommends
   `63.2 m ± 0.1 m` or `(63.2 ± 0.1) m` ("but not `63.2 ± 0.1 m`"). Leaving the current default
   unchanged while providing the separate length properties lets projects customize the display
   without blocking the storage model.

## Alternatives considered

- **Floating-point millimetres (rounded to 0.001 mm).** Loses trailing zeros, collapses µm wires,
  and cannot distinguish unknown from 0.
- **`approx: bool` or `level: nominal | typical`.** Cannot represent a part that specifies both a
  nominal and a typical value, and splits what ECLASS models as separate level values.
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
