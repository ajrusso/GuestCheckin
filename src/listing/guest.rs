use std::error::Error;
use std::fmt;

use chrono::{Datelike, NaiveDate, Utc};
use log::warn;

use guest_checkin::citizenship::normalize_citizenship_code;
use guest_checkin::travel_doc_policy::classify_travel_doc;
use guest_checkin::transliteration::{is_valid_unl_name, sanitize_address, sanitize_doc_number, sanitize_name};

#[derive(Clone, Debug)]
pub struct Guest {
    pub row: String,
    pub timestamp: String,
    pub purpose_of_stay: String,
    pub check_in: String,
    pub check_out: String,
    pub surname: String,
    pub first_name: String,
    pub birth_date: String,
    pub country_of_citizenship: String,
    travel_doc_number: String,
    visa_number: String,
    pub address_abroad: String,
    pub full_name: String,
    pub data_errors: Vec<GuestError>
}

impl fmt::Display for Guest {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Row: {}, Timestamp: {}, Purpose_of_Stay: {}, Check_In: {}, Check_Out: {}, Surname: {}, First_Name: {}, Birth_Date: {}, Country_of_Citizenship: {}, Address_Abroad: {}, Full_Name: {}",
               self.row, self.timestamp, self.purpose_of_stay, self.check_in, self.check_out, self.surname, self.first_name, self.birth_date, self.country_of_citizenship, self.address_abroad, self.full_name)
    }
}

#[derive(Clone, Debug)]
pub enum GuestError {
    InvalidInput(String),
}

impl fmt::Display for GuestError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            GuestError::InvalidInput(field) => write!(f, "Invalid input provided for {}", field),
        }
    }
}

impl Error for GuestError {}

impl Guest {
    pub fn new(row: &String, timestamp: String, purpose_of_stay: String, check_in: String, check_out: String, surname: String, first_name: String, birth_date: String,
               country_of_citizenship: String, travel_doc_number: String, visa_number: String, address_abroad: String, full_name: String) -> Self {
        let mut guest = Guest {
            row: row.to_string(),
            timestamp,
            purpose_of_stay,
            check_in,
            check_out,
            surname,
            first_name,
            birth_date,
            // PCR territory→metro (Šindýlek appendix, Dec 2026) before UNL/SOAP.
            country_of_citizenship: normalize_citizenship_code(&country_of_citizenship),
            travel_doc_number,
            visa_number,
            address_abroad,
            full_name,
            data_errors: Vec::new(),
        };

        guest.check_input_format();

        guest
    }

    pub fn travel_doc_number(&self) -> &str {
        &self.travel_doc_number
    }

    pub fn visa_number(&self) -> &str {
        &self.visa_number
    }

    pub fn get_u_record(&self) -> String {
        format!(
            "U|{}|{}|{}|{}||{}|||{}|{}|{}|{}|{}||",
            self.check_in,
            self.check_out,
            sanitize_name(&self.surname),
            sanitize_name(&self.first_name),
            self.birth_date,
            self.country_of_citizenship,
            sanitize_address(&self.address_abroad),
            sanitize_doc_number(&self.travel_doc_number),
            sanitize_doc_number(&self.visa_number),
            self.purpose_of_stay
        )
    }

    /// Map to CheckIn GuestInput for soap submit mode.
    pub fn to_guest_input(&self) -> guest_checkin::guest_input::GuestInput {
        guest_checkin::guest_input::map_sheet_guest(
            &self.surname,
            &self.first_name,
            &self.birth_date,
            &self.check_in,
            &self.check_out,
            &self.country_of_citizenship,
            &self.travel_doc_number,
            &self.visa_number,
            &self.address_abroad,
            &self.purpose_of_stay,
        )
    }
   
    fn check_input_format(&mut self) {

        if let Err(e) = self.check_format_check_in() {
            warn!("Row {}, {} {}: {}", self.row, self.first_name, self.surname, e);
            self.data_errors.push(e)
        }; 
        if let Err(e) = self.check_format_check_out() {
            warn!("Row {}, {} {}: {}", self.row, self.first_name, self.surname, e);
            self.data_errors.push(e)
        };
        if let Err(e) = self.check_format_surname() {
            warn!("Row {}, {} {}: {}", self.row, self.first_name, self.surname, e);
            self.data_errors.push(e)
        };
        if let Err(e) = self.check_format_first_name() {
            warn!("Row {}, {} {}: {}", self.row, self.first_name, self.surname, e);
            self.data_errors.push(e)
        };
        if let Err(e) = self.check_format_dob() {
            warn!("Row {}, {} {}: {}", self.row, self.first_name, self.surname, e);
            self.data_errors.push(e)
        };
        if let Err(e) = self.check_format_country_of_citizenship() {
            warn!("Row {}, {} {}: {}", self.row, self.first_name, self.surname, e);
            self.data_errors.push(e)
        };
        if let Err(e) = self.check_format_address_abroad() {
            warn!("Row {}, {} {}: {}", self.row, self.first_name, self.surname, e);
            self.data_errors.push(e)
        };
        if let Err(e) = self.check_format_travel_doc_number() {
            warn!("Row {}, {} {}: {}", self.row, self.first_name, self.surname, e);
            self.data_errors.push(e)
        };
        if let Err(e) = self.check_format_visa_number() {
            warn!("Row {}, {} {}: {}", self.row, self.first_name, self.surname, e);
            self.data_errors.push(e)
        };
        if let Err(e) = self.check_format_purpose_of_stay() {
            warn!("Row {}, {} {}: {}", self.row, self.first_name, self.surname, e);
            self.data_errors.push(e)
        };
        if let Err(e) = self.check_format_unl_names() {
            warn!("Row {}, {} {}: {}", self.row, self.first_name, self.surname, e);
            self.data_errors.push(e)
        };
    }

    fn check_format_unl_names(&self) -> Result<(), GuestError> {
        let surname = sanitize_name(&self.surname);
        let first_name = sanitize_name(&self.first_name);

        if !is_valid_unl_name(&surname) {
            return Err(GuestError::InvalidInput(String::from("surname (UbyPort characters)")));
        }
        if !first_name.is_empty() && !is_valid_unl_name(&first_name) {
            return Err(GuestError::InvalidInput(String::from("first name (UbyPort characters)")));
        }
        Ok(())
    }
    
    pub fn get_data_errors(&self) -> String {
        if !self.data_errors.is_empty() {
            let mut msg = String::from("Input error found in field(s): ");
            
            for(index, error) in self.data_errors.iter().enumerate() {
                match error {
                    GuestError::InvalidInput(e) => {
                        if index == self.data_errors.len() - 1 {
                            msg.push_str(&format!("{}", e));
                        } else {
                            msg.push_str(&format!("{}, ", e));
                        }
                    },
                };
            }

            return msg
        }

        String::from("No guest input errors found")
    }

    fn check_format_check_in(&self) -> Result<(), GuestError> {
        if !NaiveDate::parse_from_str(&self.check_in, "%d.%m.%Y").is_ok() {
            return Err(GuestError::InvalidInput(String::from("check in date")));
        }
        Ok(())
    }

    fn check_format_check_out(&self) -> Result<(), GuestError> {
        if !NaiveDate::parse_from_str(&self.check_out, "%d.%m.%Y").is_ok() {
            return Err(GuestError::InvalidInput(String::from("check out date")));
        }
        Ok(())
    }

    fn check_format_surname(&self) -> Result<(), GuestError> {
        match self.surname.chars().count() {
            1..=50 => Ok(()),
            _ => return Err(GuestError::InvalidInput(String::from("surname"))),
        } 
    }

    fn check_format_first_name(&self) -> Result<(), GuestError> {
        match self.first_name.chars().count() {
            0..=24 => Ok(()),
            _ => return Err(GuestError::InvalidInput(String::from("first name"))),
        } 
    }

    fn check_format_dob(&self) -> Result<(), GuestError> {
        let format = "%d.%m.%Y";
        let dob = NaiveDate::parse_from_str(&self.birth_date, format);
        let current_year = Utc::now().year();

        // Check DOB datetime format
        if !dob.is_ok() {
            return Err(GuestError::InvalidInput(String::from("date of birth format incorrect")));
        // Ensure DOB year is not the current year
        } else if (dob.unwrap().year() == current_year) {
            return Err(GuestError::InvalidInput(String::from(format!("date of birth year is {}", current_year))));
        }
        Ok(())
    }

    fn check_format_country_of_citizenship(&self) -> Result<(), GuestError> {
        match self.country_of_citizenship.chars().count() {
            3 => Ok(()),
            _ => return Err(GuestError::InvalidInput(String::from("country of citizenship"))),
        } 
    }

    fn check_format_address_abroad(&self) -> Result<(), GuestError> {
        match self.address_abroad.chars().count() {
            0..=255 => Ok(()),
            _ => return Err(GuestError::InvalidInput(String::from("address abroad"))),
        } 
    }

    fn check_format_travel_doc_number(&self) -> Result<(), GuestError> {
        // Classify on raw (trim-only inside) so spaces/dashes fail charset first.
        let verdict = classify_travel_doc(&self.travel_doc_number);
        if let Some(field) = verdict.error_field() {
            return Err(GuestError::InvalidInput(String::from(field)));
        }
        let doc = self.travel_doc_number.trim();
        match doc.chars().count() {
            6..=30 => Ok(()),
            _ => Err(GuestError::InvalidInput(String::from("travel doc number"))),
        }
    }

    fn check_format_visa_number(&self) -> Result<(), GuestError> {
        let visa = sanitize_doc_number(&self.visa_number);
        match visa.chars().count() {
            0..=15 => Ok(()),
            _ => return Err(GuestError::InvalidInput(String::from("visa number"))),
        }
    }

    fn check_format_purpose_of_stay(&self) -> Result<(), GuestError> {
        match self.purpose_of_stay.chars().count() {
            2 => Ok(()),
            _ => return Err(GuestError::InvalidInput(String::from("purpose of stay"))),
        } 
    }
}

#[cfg(test)]
mod travel_doc_policy_wiring_tests {
    use super::*;

    fn sample_guest(travel_doc: &str) -> Guest {
        Guest::new(
            &String::from("835"),
            String::from("12/2/2026 1:00:00"),
            String::from("10"),
            String::from("21.09.2026"),
            String::from("24.09.2026"),
            String::from("Reznicek"),
            String::from("Vilem"),
            String::from("01.08.1972"),
            String::from("SVK - SLOVAKIA"),
            travel_doc.to_string(),
            String::new(),
            String::from("Bratislava"),
            String::from("Vilem Reznicek"),
        )
    }

    #[test]
    fn all_zeros_surfaces_blocked_checkin_issue() {
        let guest = sample_guest("0000000000");
        let errors = guest.get_data_errors();
        assert!(
            errors.contains("blocked: all zeros"),
            "expected blocked label, got: {errors}"
        );
    }

    #[test]
    fn mostly_zeros_surfaces_suspicious_checkin_issue() {
        let guest = sample_guest("0000000012");
        let errors = guest.get_data_errors();
        assert!(
            errors.contains("suspicious: mostly zeros"),
            "expected suspicious label, got: {errors}"
        );
    }

    #[test]
    fn short_blocked_list_hit_not_generic_length_error() {
        let guest = sample_guest("XXXXX");
        let errors = guest.get_data_errors();
        assert!(
            errors.contains("blocked: placeholder list"),
            "expected blocked list label before length, got: {errors}"
        );
        // Bare length failure would be exactly "travel doc number" with no reason tag.
        assert!(
            !errors
                .split(", ")
                .any(|part| part.trim() == "travel doc number"),
            "expected policy label, not bare length error: {errors}"
        );
    }

    #[test]
    fn normal_passport_has_no_travel_doc_error() {
        let guest = sample_guest("A82933946");
        let errors = guest.get_data_errors();
        assert!(
            !errors.to_lowercase().contains("travel doc"),
            "unexpected travel-doc error: {errors}"
        );
    }

    #[test]
    fn non_alphanumeric_surfaces_blocked_checkin_issue() {
        let guest = sample_guest("AB-1234567");
        let errors = guest.get_data_errors();
        assert!(
            errors.contains("blocked: non-alphanumeric"),
            "expected non-alphanumeric label, got: {errors}"
        );
    }

    #[test]
    fn all_same_letter_surfaces_blocked_checkin_issue() {
        let guest = sample_guest("AAAAAA");
        let errors = guest.get_data_errors();
        assert!(
            errors.contains("blocked: all same character"),
            "expected all-same label, got: {errors}"
        );
    }
}
