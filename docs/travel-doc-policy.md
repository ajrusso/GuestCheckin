# Travel document Blocked / Suspicious policy

GuestCheckin rejects placeholder and invalid travel-document numbers **before** UNL write or SOAP submit. Rejects land in the SES **check-in issues** table (same path as other `Guest` validation failures) and are **not** marked Registered With Authorities.

## Verdicts (v1)

| Verdict | Submit? | Examples |
|---------|---------|----------|
| **Blocked** | No | Non-alphanumeric chars (spaces, dashes, punctuation); all zeros; all identical characters (`XXXXXX`, `AAAAAA`); exact list hits (`XXXXX`, `1234567890`, `NONE`, …) |
| **Suspicious** | No (v1) | Exact suspicious list (expandable); ≥80% zeros; ≥80% same character; run of ≥6 identical characters |
| **Ok** | Yes (if length 6..=30 and other fields valid) | Normal passport / ID numbers (`A82933946`) |

Blocked vs Suspicious use **different issue labels** so ops can grow the lists independently. In v1 both fail submit.

## Charset (PCR Doklad)

Travel-document numbers may contain **letters and digits only** (`A–Z` / `a–z` / `0–9`). Leading/trailing sheet whitespace is trimmed; **internal** spaces, dashes, slashes, and other punctuation are **Blocked** (`non-alphanumeric`). Values like `N/A` fail this gate (not the placeholder list).

## Expandable lists / thresholds

Constants in `src/travel_doc_policy.rs`:

- `BLOCKED_TRAVEL_DOCS`
- `SUSPICIOUS_TRAVEL_DOCS` (start empty — all-same digit strings are Blocked via the full-char rule)
- `MOSTLY_SAME_CHAR_RATIO` (default `0.80`)
- `SAME_CHAR_RUN_THRESHOLD` (default `6`)

Heuristics scan **every** character (not only the digit subset). All-zeros keeps a dedicated Blocked label; other all-same strings use `all same character` unless they are also on the blocked list (e.g. `XXXXX`).

## Length check

Length `6..=30` still applies after the policy gate. Short Blocked list values (e.g. `XXXXX`) are reported as Blocked, not as a generic length error.

## Testing

```powershell
cargo test travel_doc_policy
cargo test travel_doc_policy_wiring
```

| Area | Location | Covers |
|------|----------|--------|
| Classifier unit tests | `src/travel_doc_policy.rs` (`#[cfg(test)]`) | Non-alphanumeric; all-zeros; all-same letters; blocked list; mostly-zeros / mostly-same ≥80%; same-char run ≥6; below-threshold OK; empty OK here; normal passports |
| Guest wiring | `src/listing/guest.rs` (`travel_doc_policy_wiring_tests`) | `Guest::new` → check-in issue strings for Blocked/Suspicious cases including dash and all-same letter |

## Related

PCR zero-doc warning (Řezníček / Big+Comfy row 835): placeholder passed length-10 validation historically; this policy closes that gap. Do **not** invent a replacement passport in the Sheet — wait for a real document number.

Keep conceptually parallel with CheckIn `backend/src/ubyport/travelDocQuality.ts`.
