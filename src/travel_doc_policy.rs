//! Travel-document quality gates before UNL/SOAP submit.
//!
//! PCR Doklad charset is alphanumeric only (`[a-zA-Z0-9]*`). Blocked values
//! fail validation hard; Suspicious values also fail submit in v1 but use a
//! distinct label so lists/heuristics can grow independently.

/// Exact (case-insensitive, after trim) travel docs that are always blocked.
/// Expand as PCR / ops report new placeholders.
pub const BLOCKED_TRAVEL_DOCS: &[&str] = &[
    "XXXXX",
    "1234567890",
    "0123456789",
    "9876543210",
    "123456789",
    "NONE",
    "NA",
    "NULL",
    "UNKNOWN",
    "TEST",
    "PASSPORT",
];

/// Exact suspicious placeholders (fail submit in v1, labeled separately).
/// Prefer non–all-same values — all-same strings are Blocked first.
pub const SUSPICIOUS_TRAVEL_DOCS: &[&str] = &[];

/// Fraction of characters that are the same (or zeros) marking Suspicious.
pub const MOSTLY_SAME_CHAR_RATIO: f64 = 0.80;

/// Longest run of the same character that marks the doc Suspicious.
pub const SAME_CHAR_RUN_THRESHOLD: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TravelDocVerdict {
    Ok,
    /// Hard reject — do not submit (check-in issue).
    Blocked(&'static str),
    /// Soft-labeled reject — also do not submit in v1.
    Suspicious(&'static str),
}

impl TravelDocVerdict {
    pub fn is_reject(self) -> bool {
        !matches!(self, TravelDocVerdict::Ok)
    }

    /// Field label for `GuestError::InvalidInput` / SES check-in issues.
    pub fn error_field(self) -> Option<&'static str> {
        match self {
            TravelDocVerdict::Ok => None,
            TravelDocVerdict::Blocked("non_alphanumeric") => {
                Some("travel doc number (blocked: non-alphanumeric)")
            }
            TravelDocVerdict::Blocked("all_same_char") => {
                Some("travel doc number (blocked: all same character)")
            }
            TravelDocVerdict::Blocked("all_zeros") => {
                Some("travel doc number (blocked: all zeros)")
            }
            TravelDocVerdict::Blocked("blocked_list") => {
                Some("travel doc number (blocked: placeholder list)")
            }
            TravelDocVerdict::Blocked(_) => Some("travel doc number (blocked)"),
            TravelDocVerdict::Suspicious("mostly_same_char") => {
                Some("travel doc number (suspicious: mostly same character)")
            }
            TravelDocVerdict::Suspicious("mostly_zeros") => {
                Some("travel doc number (suspicious: mostly zeros)")
            }
            TravelDocVerdict::Suspicious("same_char_run") => {
                Some("travel doc number (suspicious: repeated character run)")
            }
            TravelDocVerdict::Suspicious("suspicious_list") => {
                Some("travel doc number (suspicious: placeholder list)")
            }
            TravelDocVerdict::Suspicious(_) => Some("travel doc number (suspicious)"),
        }
    }
}

/// Classify a raw sheet travel-document value.
/// Trims ends only — internal spaces/dashes fail the alphanumeric gate.
/// Length checks remain in `Guest::check_format_travel_doc_number`.
pub fn classify_travel_doc(raw: &str) -> TravelDocVerdict {
    let doc = raw.trim();
    if doc.is_empty() {
        return TravelDocVerdict::Ok;
    }

    if !doc.chars().all(|c| c.is_ascii_alphanumeric()) {
        return TravelDocVerdict::Blocked("non_alphanumeric");
    }

    let upper = doc.to_ascii_uppercase();

    if is_all_same_char(&upper) {
        return if upper.starts_with('0') {
            TravelDocVerdict::Blocked("all_zeros")
        } else {
            // Known list placeholders that are all-same (e.g. XXXXX) keep list label.
            if list_contains_ignore_case(BLOCKED_TRAVEL_DOCS, &upper) {
                TravelDocVerdict::Blocked("blocked_list")
            } else {
                TravelDocVerdict::Blocked("all_same_char")
            }
        };
    }

    if list_contains_ignore_case(BLOCKED_TRAVEL_DOCS, &upper) {
        return TravelDocVerdict::Blocked("blocked_list");
    }

    if list_contains_ignore_case(SUSPICIOUS_TRAVEL_DOCS, &upper) {
        return TravelDocVerdict::Suspicious("suspicious_list");
    }

    match dominant_char_and_share(&upper) {
        Some(('0', share)) if share >= MOSTLY_SAME_CHAR_RATIO => {
            return TravelDocVerdict::Suspicious("mostly_zeros");
        }
        Some((_, share)) if share >= MOSTLY_SAME_CHAR_RATIO => {
            return TravelDocVerdict::Suspicious("mostly_same_char");
        }
        _ => {}
    }

    if has_long_same_char_run(&upper, SAME_CHAR_RUN_THRESHOLD) {
        return TravelDocVerdict::Suspicious("same_char_run");
    }

    TravelDocVerdict::Ok
}

fn list_contains_ignore_case(list: &[&str], upper: &str) -> bool {
    list.iter().any(|p| p.eq_ignore_ascii_case(upper))
}

fn is_all_same_char(doc: &str) -> bool {
    let mut chars = doc.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    chars.all(|c| c == first)
}

/// Dominant character and its share of `doc` (ASCII alphanumeric, already uppercased).
fn dominant_char_and_share(doc: &str) -> Option<(char, f64)> {
    if doc.is_empty() {
        return None;
    }
    let mut counts = [0u32; 36];
    let mut total = 0u32;
    for c in doc.chars() {
        let idx = match c {
            '0'..='9' => (c as u8 - b'0') as usize,
            'A'..='Z' => 10 + (c as u8 - b'A') as usize,
            _ => return None,
        };
        counts[idx] += 1;
        total += 1;
    }
    let (best_idx, max) = counts
        .iter()
        .copied()
        .enumerate()
        .max_by_key(|(_, n)| *n)
        .unwrap_or((0, 0));
    let best = if best_idx < 10 {
        char::from(b'0' + best_idx as u8)
    } else {
        char::from(b'A' + (best_idx - 10) as u8)
    };
    Some((best, f64::from(max) / f64::from(total)))
}

fn has_long_same_char_run(doc: &str, threshold: usize) -> bool {
    let mut prev: Option<char> = None;
    let mut run = 0usize;
    for c in doc.chars() {
        if Some(c) == prev {
            run += 1;
        } else {
            prev = Some(c);
            run = 1;
        }
        if run >= threshold {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_all_zeros_any_length() {
        assert_eq!(
            classify_travel_doc("0000000000"),
            TravelDocVerdict::Blocked("all_zeros")
        );
        assert_eq!(
            classify_travel_doc(" 00000 "),
            TravelDocVerdict::Blocked("all_zeros")
        );
        assert_eq!(
            classify_travel_doc("000000"),
            TravelDocVerdict::Blocked("all_zeros")
        );
    }

    #[test]
    fn blocks_all_same_letter() {
        assert_eq!(
            classify_travel_doc("AAAAAA"),
            TravelDocVerdict::Blocked("all_same_char")
        );
        assert_eq!(
            classify_travel_doc("XXXXXX"),
            TravelDocVerdict::Blocked("all_same_char")
        );
    }

    #[test]
    fn blocks_non_alphanumeric() {
        assert_eq!(
            classify_travel_doc("AB-1234567"),
            TravelDocVerdict::Blocked("non_alphanumeric")
        );
        assert_eq!(
            classify_travel_doc("AB 1234567"),
            TravelDocVerdict::Blocked("non_alphanumeric")
        );
        assert_eq!(
            classify_travel_doc("N/A"),
            TravelDocVerdict::Blocked("non_alphanumeric")
        );
        assert_eq!(
            classify_travel_doc("ABC.123"),
            TravelDocVerdict::Blocked("non_alphanumeric")
        );
    }

    #[test]
    fn blocks_list_placeholders() {
        assert_eq!(
            classify_travel_doc("XXXXX"),
            TravelDocVerdict::Blocked("blocked_list")
        );
        assert_eq!(
            classify_travel_doc("1234567890"),
            TravelDocVerdict::Blocked("blocked_list")
        );
        assert_eq!(
            classify_travel_doc("9876543210"),
            TravelDocVerdict::Blocked("blocked_list")
        );
        assert_eq!(
            classify_travel_doc("none"),
            TravelDocVerdict::Blocked("blocked_list")
        );
    }

    #[test]
    fn suspicious_mostly_zeros() {
        assert_eq!(
            classify_travel_doc("0000000012"),
            TravelDocVerdict::Suspicious("mostly_zeros")
        );
    }

    #[test]
    fn suspicious_mostly_same_letter() {
        assert_eq!(
            classify_travel_doc("AAAAAAAA12"),
            TravelDocVerdict::Suspicious("mostly_same_char")
        );
    }

    #[test]
    fn blocks_all_same_digit_not_on_zeros_path() {
        assert_eq!(
            classify_travel_doc("1111111111"),
            TravelDocVerdict::Blocked("all_same_char")
        );
        assert_eq!(
            classify_travel_doc("2222222222"),
            TravelDocVerdict::Blocked("all_same_char")
        );
    }

    #[test]
    fn suspicious_same_char_run() {
        assert_eq!(
            classify_travel_doc("A3333333B"),
            TravelDocVerdict::Suspicious("same_char_run")
        );
        assert_eq!(
            classify_travel_doc("ABXXXXXX1"),
            TravelDocVerdict::Suspicious("same_char_run")
        );
    }

    #[test]
    fn accepts_normal_passport() {
        assert_eq!(classify_travel_doc("A82933946"), TravelDocVerdict::Ok);
        assert_eq!(classify_travel_doc("S25094413"), TravelDocVerdict::Ok);
        assert_eq!(classify_travel_doc("331195593ZZ2"), TravelDocVerdict::Ok);
    }

    #[test]
    fn error_field_labels_differ() {
        let blocked = classify_travel_doc("0000000000");
        let suspicious = classify_travel_doc("0000000012");
        let non_alnum = classify_travel_doc("AB-12");
        assert!(blocked.error_field().unwrap().contains("blocked"));
        assert!(suspicious.error_field().unwrap().contains("suspicious"));
        assert!(non_alnum.error_field().unwrap().contains("non-alphanumeric"));
        assert!(blocked.is_reject());
        assert!(suspicious.is_reject());
        assert!(non_alnum.is_reject());
    }

    #[test]
    fn below_mostly_zero_threshold_is_ok() {
        assert_eq!(classify_travel_doc("0000010012"), TravelDocVerdict::Ok);
    }

    #[test]
    fn short_same_char_run_is_ok() {
        assert_eq!(classify_travel_doc("A33333B9"), TravelDocVerdict::Ok);
        assert_eq!(classify_travel_doc("AXXXXX9"), TravelDocVerdict::Ok);
    }

    #[test]
    fn empty_after_trim_is_ok_here() {
        assert_eq!(classify_travel_doc(""), TravelDocVerdict::Ok);
        assert_eq!(classify_travel_doc("   "), TravelDocVerdict::Ok);
    }

    #[test]
    fn blocked_list_is_case_insensitive() {
        assert_eq!(
            classify_travel_doc("xxxxx"),
            TravelDocVerdict::Blocked("blocked_list")
        );
        assert_eq!(
            classify_travel_doc("Null"),
            TravelDocVerdict::Blocked("blocked_list")
        );
        assert_eq!(
            classify_travel_doc("0123456789"),
            TravelDocVerdict::Blocked("blocked_list")
        );
        assert_eq!(
            classify_travel_doc("TEST"),
            TravelDocVerdict::Blocked("blocked_list")
        );
    }

    #[test]
    fn leading_trailing_whitespace_still_classifies() {
        assert_eq!(classify_travel_doc("  A82933946  "), TravelDocVerdict::Ok);
        assert_eq!(
            classify_travel_doc("\t0000000000\n"),
            TravelDocVerdict::Blocked("all_zeros")
        );
    }

    #[test]
    fn suspicious_list_stays_expandable() {
        assert!(SUSPICIOUS_TRAVEL_DOCS.is_empty());
    }
}
