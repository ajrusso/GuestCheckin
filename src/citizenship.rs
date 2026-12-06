//! Citizenship code normalization for UNL and SOAP export.
//!
//! Sheet values are often `"CODE - NAME"` (e.g. `PRI - PUERTO RICO`). We take the
//! first three characters as an alpha-3 code, then remap PCR territories to their
//! metropolitan state.
//!
//! Source: PCR Šindýlek appendix, December 2026.

use phf::phf_map;

/// Territory / dependency alpha-3 → metropolitan state (PCR Šindýlek appendix, Dec 2026).
static TERRITORY_TO_METRO: phf::Map<&'static str, &'static str> = phf_map! {
    "ALA" => "FIN",
    "GRL" => "DNK",
    "FRO" => "DNK",
    "SJM" => "NOR",
    "BVT" => "NOR",
    "MYT" => "FRA",
    "GLP" => "FRA",
    "MTQ" => "FRA",
    "GUF" => "FRA",
    "REU" => "FRA",
    "SPM" => "FRA",
    "BLM" => "FRA",
    "MAF" => "FRA",
    "WLF" => "FRA",
    "PYF" => "FRA",
    "NCL" => "FRA",
    "ATF" => "FRA",
    "GIB" => "GBR",
    "BMU" => "GBR",
    "CYM" => "GBR",
    "FLK" => "GBR",
    "AIA" => "GBR",
    "MSR" => "GBR",
    "TCA" => "GBR",
    "VGB" => "GBR",
    "SHN" => "GBR",
    "PCN" => "GBR",
    "SGS" => "GBR",
    "IOT" => "GBR",
    "GGY" => "GBR",
    "JEY" => "GBR",
    "IMN" => "GBR",
    "ABW" => "NLD",
    "CUW" => "NLD",
    "SXM" => "NLD",
    "BES" => "NLD",
    "HKG" => "CHN",
    "MAC" => "CHN",
    "HMD" => "AUS",
    "CCK" => "AUS",
    "NFK" => "AUS",
    "CXR" => "AUS",
    "NIU" => "NZL",
    "COK" => "NZL",
    "TKL" => "NZL",
    "GUM" => "USA",
    "PRI" => "USA",
    "VIR" => "USA",
    "ASM" => "USA",
    "MNP" => "USA",
    "UMI" => "USA",
};

/// Normalize a Sheet citizenship cell to the 3-letter code used in UNL/SOAP.
///
/// 1. Trim whitespace/quotes and take the first three characters (uppercased).
/// 2. Remap known PCR territories to their metropolitan state.
pub fn normalize_citizenship_code(raw: &str) -> String {
    let code = extract_alpha3(raw);
    TERRITORY_TO_METRO
        .get(code.as_str())
        .copied()
        .unwrap_or(code.as_str())
        .to_string()
}

fn extract_alpha3(raw: &str) -> String {
    let cleaned = raw.trim().trim_matches('"').trim();
    cleaned.chars().take(3).collect::<String>().to_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pri_maps_to_usa() {
        assert_eq!(normalize_citizenship_code("PRI"), "USA");
    }

    #[test]
    fn hkg_maps_to_chn() {
        assert_eq!(normalize_citizenship_code("HKG"), "CHN");
    }

    #[test]
    fn usa_unchanged() {
        assert_eq!(normalize_citizenship_code("USA"), "USA");
    }

    #[test]
    fn sheet_pri_puerto_rico_maps_to_usa() {
        assert_eq!(normalize_citizenship_code("PRI - PUERTO RICO"), "USA");
    }

    #[test]
    fn quoted_sheet_value_maps() {
        assert_eq!(normalize_citizenship_code("\"PRI - PUERTO RICO\""), "USA");
    }

    #[test]
    fn lowercase_territory_maps() {
        assert_eq!(normalize_citizenship_code("pri - puerto rico"), "USA");
    }

    #[test]
    fn every_territory_in_table_maps_to_its_metro() {
        assert!(
            !TERRITORY_TO_METRO.is_empty(),
            "territory map must not be empty"
        );
        for (territory, metro) in TERRITORY_TO_METRO.entries() {
            assert_eq!(
                normalize_citizenship_code(territory),
                *metro,
                "{territory} should remap to {metro}"
            );
        }
    }
}
