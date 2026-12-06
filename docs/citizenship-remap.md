# PCR territory → metropolitan citizenship remap

Before **UNL** and **SOAP** export, GuestCheckin normalizes the Sheet **Country of citizenship** cell and remaps known territories/dependencies to their metropolitan state.

Code: [`src/citizenship.rs`](../src/citizenship.rs) (`normalize_citizenship_code`).

**Source:** PCR Šindýlek appendix, December 2026.

## What happens

1. The Sheet value is trimmed (quotes/whitespace).
2. The **first three characters** become an alpha-3 code (uppercased).  
   Example: `PRI - PUERTO RICO` → `PRI`.
3. If that code is in the territory table below, it is remapped to the metropolitan code.  
   Example: `PRI` → `USA`. Codes not listed are left unchanged (e.g. `USA` stays `USA`).

The Magnolia Sheet cell itself is **not** edited.

## Territory table

| Territory / dependency | Metropolitan |
| --- | --- |
| ALA | FIN |
| GRL, FRO | DNK |
| SJM, BVT | NOR |
| MYT, GLP, MTQ, GUF, REU, SPM, BLM, MAF, WLF, PYF, NCL, ATF | FRA |
| GIB, BMU, CYM, FLK, AIA, MSR, TCA, VGB, SHN, PCN, SGS, IOT, GGY, JEY, IMN | GBR |
| ABW, CUW, SXM, BES | NLD |
| HKG, MAC | CHN |
| HMD, CCK, NFK, CXR | AUS |
| NIU, COK, TKL | NZL |
| GUM, PRI, VIR, ASM, MNP, UMI | USA |

## Where it applies

| Path | Role |
|------|------|
| Sheet ingest (`reservation.rs`) | Truncate + remap when building the guest |
| `Guest::new` | Ensures UNL U-records use the remapped code |
| SOAP `map_sheet_guest` | Ensures CheckIn nationality uses the remapped code |

## Tests

```powershell
cargo test citizenship:: --lib
```
