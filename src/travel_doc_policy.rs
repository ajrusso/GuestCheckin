//! Travel-document quality gates before UNL/SOAP submit.
//!
//! PCR rejected all-zero placeholders (`cislocd=0000000000`). Blocked values
//! fail validation hard; Suspicious values also fail submit in v1 but use a
//! distinct label so lists/heuristics can grow independently.

use crate::transliteration::sanitize_doc_number;

/// Exact (case-insensitive, after trim + whitespace strip) travel docs that are
/// always blocked. Expand this list as PCR / ops report new placeholders.
pub const BLOCKED_TRAVEL_DOCS: &[&str] = &[
    "XXXXX",
    "1234567890",
    "0123456789",
    "NONE",
    "N/A",
    "NA",
    "NULL",
    "UNKNOWN",
    "TEST",
    "PASSPORT",
];

/// Exact values treated as suspicious placeholders (fail submit in v1, labeled
/// differently from Blocked). Expand as needed.
pub const SUSPICIOUS_TRAVEL_DOCS: &[&str] = &[
    "1111111111",
    "2222222222",
    "9999999999",
];

/// Among digit characters, this fraction of `0`s marks the doc Suspicious.
pub const MOSTLY_ZERO_DIGIT_RATIO: f64 = 0.80;

/// Longest run of the same digit that marks the doc Suspicious.
pub const SAME_DIGIT_RUN_THRESHOLD: usize = 6;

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
            TravelDocVerdict::Blocked("all_zeros") => {
                Some("travel doc number (blocked: all zeros)")
            }
            TravelDocVerdict::Blocked("blocked_list") => {
                Some("travel doc number (blocked: placeholder list)")
            }
            TravelDocVerdict::Blocked(_) => Some("travel doc number (blocked)"),
            TravelDocVerdict::Suspicious("mostly_zeros") => {
                Some("travel doc number (suspicious: mostly zeros)")
            }
            TravelDocVerdict::Suspicious("same_digit_run") => {
                Some("travel doc number (suspicious: repeated digit run)")
            }
            TravelDocVerdict::Suspicious("suspicious_list") => {
                Some("travel doc number (suspicious: placeholder list)")
            }
            TravelDocVerdict::Suspicious(_) => Some("travel doc number (suspicious)"),
        }
    }
}

/// Classify a raw sheet travel-document value (whitespace-stripped via
/// `sanitize_doc_number`). Length checks remain in `Guest::check_format_travel_doc_number`.
pub fn classify_travel_doc(raw: &str) -> TravelDocVerdict {
    let doc = sanitize_doc_number(raw);
    if doc.is_empty() {
        return TravelDocVerdict::Ok;
    }

    let upper = doc.to_ascii_uppercase();

    // Any string that is only `0` after trim/sanitize (e.g. 0000000000).
    if !upper.is_empty() && upper.chars().all(|c| c == '0') {
        return TravelDocVerdict::Blocked("all_zeros");
    }

    if BLOCKED_TRAVEL_DOCS
        .iter()
        .any(|p| upper == p.to_ascii_uppercase())
    {
        return TravelDocVerdict::Blocked("blocked_list");
    }

    if SUSPICIOUS_TRAVEL_DOCS
        .iter()
        .any(|p| upper == p.to_ascii_uppercase())
    {
        return TravelDocVerdict::Suspicious("suspicious_list");
    }

    if mostly_zero_digits(&upper) {
        return TravelDocVerdict::Suspicious("mostly_zeros");
    }

    if has_long_same_digit_run(&upper, SAME_DIGIT_RUN_THRESHOLD) {
        return TravelDocVerdict::Suspicious("same_digit_run");
    }

    TravelDocVerdict::Ok
}

fn mostly_zero_digits(doc: &str) -> bool {
    let digits: Vec<char> = doc.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return false;
    }
    let zeros = digits.iter().filter(|&&c| c == '0').count();
    (zeros as f64) / (digits.len() as f64) >= MOSTLY_ZERO_DIGIT_RATIO
}

fn has_long_same_digit_run(doc: &str, threshold: usize) -> bool {
    let mut prev: Option<char> = None;
    let mut run = 0usize;
    for c in doc.chars() {
        if c.is_ascii_digit() {
            if Some(c) == prev {
                run += 1;
            } else {
                prev = Some(c);
                run = 1;
            }
            if run >= threshold {
                return true;
            }
        } else {
            prev = None;
            run = 0;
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
            classify_travel_doc("none"),
            TravelDocVerdict::Blocked("blocked_list")
        );
        assert_eq!(
            classify_travel_doc("N/A"),
            TravelDocVerdict::Blocked("blocked_list")
        );
    }

    #[test]
    fn suspicious_mostly_zeros() {
        // 8/10 digits are 0 → 80%
        assert_eq!(
            classify_travel_doc("0000000012"),
            TravelDocVerdict::Suspicious("mostly_zeros")
        );
    }

    #[test]
    fn suspicious_same_digit_run() {
        assert_eq!(
            classify_travel_doc("1111111111"),
            TravelDocVerdict::Suspicious("suspicious_list")
        );
        // Not on exact list but long run of 3s
        assert_eq!(
            classify_travel_doc("A3333333B"),
            TravelDocVerdict::Suspicious("same_digit_run")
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
        assert!(blocked.error_field().unwrap().contains("blocked"));
        assert!(suspicious.error_field().unwrap().contains("suspicious"));
        assert!(blocked.is_reject());
        assert!(suspicious.is_reject());
    }

    #[test]
    fn below_mostly_zero_threshold_is_ok() {
        // 7/10 zeros = 70% < 80%, and no run of 6+ zeros (max run 5).
        assert_eq!(classify_travel_doc("0000010012"), TravelDocVerdict::Ok);
    }

    #[test]
    fn short_same_digit_run_is_ok() {
        assert_eq!(classify_travel_doc("A33333B9"), TravelDocVerdict::Ok); // run of 5
    }

    #[test]
    fn empty_after_sanitize_is_ok_here() {
        // Length rejection stays in Guest validation.
        assert_eq!(classify_travel_doc(""), TravelDocVerdict::Ok);
        assert_eq!(classify_travel_doc("   "), TravelDocVerdict::Ok);
    }

    #[test]
    fn blocked_and_suspicious_lists_are_case_insensitive() {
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
            classify_travel_doc("2222222222"),
            TravelDocVerdict::Suspicious("suspicious_list")
        );
    }
}
