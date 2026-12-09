# Travel document Blocked / Suspicious policy

GuestCheckin rejects placeholder travel-document numbers **before** UNL write or SOAP submit. Rejects land in the SES **check-in issues** table (same path as other `Guest` validation failures) and are **not** marked Registered With Authorities.

## Verdicts (v1)

| Verdict | Submit? | Examples |
|---------|---------|----------|
| **Blocked** | No | All zeros after trim (`0000000000`, `00000`, …); exact list hits (`XXXXX`, `1234567890`, `NONE`, `N/A`, …) |
| **Suspicious** | No (v1) | Exact suspicious list; ≥80% of digit chars are `0`; run of ≥6 identical digits |
| **Ok** | Yes (if length 6..=30 and other fields valid) | Normal passport / ID numbers |

Blocked vs Suspicious use **different issue labels** so ops can grow the lists independently. In v1 both fail submit.

## Expandable lists

Constants in `src/travel_doc_policy.rs`:

- `BLOCKED_TRAVEL_DOCS`
- `SUSPICIOUS_TRAVEL_DOCS`
- `MOSTLY_ZERO_DIGIT_RATIO` (default `0.80`)
- `SAME_DIGIT_RUN_THRESHOLD` (default `6`)

All-zeros is hard-coded (any length of only `0` after `sanitize_doc_number`), not only the ten-digit PCR case.

## Length check

Length `6..=30` still applies after the policy gate. Short Blocked list values (e.g. `XXXXX`) are reported as Blocked, not as a generic length error.

## Testing

```powershell
cargo test travel_doc_policy
cargo test travel_doc_policy_wiring
```

| Area | Location | Covers |
|------|----------|--------|
| Classifier unit tests | `src/travel_doc_policy.rs` (`#[cfg(test)]`) | All-zeros; blocked/suspicious lists (case-insensitive); mostly-zeros ≥80%; same-digit run ≥6; below-threshold OK; empty OK here; normal passports; distinct error labels |
| Guest wiring | `src/listing/guest.rs` (`travel_doc_policy_wiring_tests`) | `Guest::new` → check-in issue strings for Blocked all-zeros, Suspicious mostly-zeros, short list hit `XXXXX` (not generic length), normal passport clean |

## Related

PCR zero-doc warning (Řezníček / Big+Comfy row 835): placeholder passed length-10 validation historically; this policy closes that gap. Do **not** invent a replacement passport in the Sheet — wait for a real document number.
