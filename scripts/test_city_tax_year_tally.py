"""Unit tests for city_tax_year_tally age / night / auth / dedupe logic (no Google API)."""

from datetime import date, datetime
import unittest

from city_tax_year_tally import (
    GuestStay,
    Listing,
    ListingTally,
    TAX_RATE_CZK,
    age_on,
    apply_checkout_fix,
    apply_stay_to_tally,
    find_header_index,
    format_report,
    guest_identity_key,
    is_registered_with_auth,
    is_taxable_guest_in_year,
    is_taxable_on_night,
    iter_nights,
    merge_overlapping_stays,
    ranges_overlap,
    taxable_nights_in_year,
)


def _listing(lid: str = "100201778901") -> Listing:
    return Listing(
        id=lid,
        name="Test Listing",
        address="Praha",
        spreadsheet_id="sheet",
        sheet_name="Form Responses 1",
    )


def _stay(
    check_in: date,
    check_out: date,
    birth_date: date,
    row: int = 2,
    surname: str = "Test",
    first_name: str = "Guest",
    document_number: str = "",
) -> GuestStay:
    return GuestStay(
        row=row,
        check_in=check_in,
        check_out=check_out,
        birth_date=birth_date,
        surname=surname,
        first_name=first_name,
        document_number=document_number,
    )


class AgeAndNightsTests(unittest.TestCase):
    def test_age_on_birthday(self):
        dob = date(2000, 6, 15)
        self.assertEqual(age_on(dob, date(2018, 6, 14)), 17)
        self.assertEqual(age_on(dob, date(2018, 6, 15)), 18)
        self.assertEqual(age_on(dob, date(2018, 6, 16)), 18)

    def test_taxable_from_18th_birthday(self):
        dob = date(2008, 3, 1)
        self.assertFalse(is_taxable_on_night(dob, date(2026, 2, 28)))
        self.assertTrue(is_taxable_on_night(dob, date(2026, 3, 1)))

    def test_iter_nights_half_open(self):
        nights = list(iter_nights(date(2026, 1, 1), date(2026, 1, 4)))
        self.assertEqual(nights, [date(2026, 1, 1), date(2026, 1, 2), date(2026, 1, 3)])

    def test_year_boundary_and_underage_nights(self):
        stay = _stay(
            check_in=date(2025, 12, 30),
            check_out=date(2026, 1, 5),
            birth_date=date(2008, 1, 2),
        )
        nights, by_month = taxable_nights_in_year(stay, 2026)
        self.assertEqual(nights, 3)
        self.assertEqual(by_month, {1: 3})
        self.assertTrue(is_taxable_guest_in_year(stay, 2026))

        nights_2025, by_month_2025 = taxable_nights_in_year(stay, 2025)
        self.assertEqual(nights_2025, 0)
        self.assertEqual(by_month_2025, {})
        self.assertFalse(is_taxable_guest_in_year(stay, 2025))


class AuthAndDedupeTests(unittest.TestCase):
    def test_is_registered_with_auth(self):
        self.assertTrue(is_registered_with_auth("TRUE"))
        self.assertTrue(is_registered_with_auth("true"))
        self.assertTrue(is_registered_with_auth("TRUE (Requested Resubmit)"))
        self.assertFalse(is_registered_with_auth("FALSE"))
        self.assertFalse(is_registered_with_auth(""))
        self.assertFalse(is_registered_with_auth("no"))

    def test_find_auth_header_index(self):
        headers = [
            "Timestamp",
            "Check in date",
            "Registered With Authorities",
        ]
        self.assertEqual(find_header_index(headers, "registered with authorit"), 2)

    def test_identity_prefers_document(self):
        stay = _stay(
            date(2026, 1, 1),
            date(2026, 1, 3),
            date(1990, 1, 1),
            document_number="ab-123",
        )
        self.assertTrue(guest_identity_key(stay).startswith("doc:"))
        nameless = _stay(
            date(2026, 1, 1),
            date(2026, 1, 3),
            date(1990, 1, 1),
            document_number="N/A",
        )
        self.assertTrue(guest_identity_key(nameless).startswith("name:"))

    def test_merge_overlapping_same_guest_unions_nights(self):
        a = _stay(
            date(2026, 6, 1),
            date(2026, 6, 5),
            date(1990, 1, 1),
            row=2,
            document_number="P1",
        )
        b = _stay(
            date(2026, 6, 3),
            date(2026, 6, 8),
            date(1990, 1, 1),
            row=3,
            document_number="P1",
        )
        merged, merges = merge_overlapping_stays([a, b])
        self.assertEqual(merges, 1)
        self.assertEqual(len(merged), 1)
        self.assertEqual(merged[0].check_in, date(2026, 6, 1))
        self.assertEqual(merged[0].check_out, date(2026, 6, 8))
        nights, _ = taxable_nights_in_year(merged[0], 2026)
        self.assertEqual(nights, 7)  # union, not 4+5

    def test_non_overlapping_same_guest_not_merged(self):
        a = _stay(
            date(2026, 1, 1),
            date(2026, 1, 3),
            date(1990, 1, 1),
            row=2,
            document_number="P1",
        )
        b = _stay(
            date(2026, 7, 1),
            date(2026, 7, 2),
            date(1990, 1, 1),
            row=3,
            document_number="P1",
        )
        merged, merges = merge_overlapping_stays([a, b])
        self.assertEqual(merges, 0)
        self.assertEqual(len(merged), 2)
        self.assertTrue(ranges_overlap(date(2026, 1, 1), date(2026, 1, 5), date(2026, 1, 4), date(2026, 1, 6)))
        self.assertFalse(ranges_overlap(date(2026, 1, 1), date(2026, 1, 3), date(2026, 1, 3), date(2026, 1, 5)))


class TaxableGuestTallyTests(unittest.TestCase):
    def test_underage_only_stay_is_not_taxable_guest(self):
        stay = _stay(
            check_in=date(2026, 6, 1),
            check_out=date(2026, 6, 4),
            birth_date=date(2015, 1, 1),
        )
        self.assertFalse(is_taxable_guest_in_year(stay, 2026))
        result = ListingTally(listing=_listing(), status="kept")
        apply_stay_to_tally(result, stay, 2026)
        self.assertEqual(result.stays_overlapping_year, 1)
        self.assertEqual(result.taxable_guests, 0)
        self.assertEqual(result.taxable_guest_nights, 0)

    def test_adult_stay_counts_one_taxable_guest(self):
        stay = _stay(
            check_in=date(2026, 6, 1),
            check_out=date(2026, 6, 4),
            birth_date=date(1990, 1, 1),
        )
        result = ListingTally(listing=_listing(), status="kept")
        apply_stay_to_tally(result, stay, 2026)
        self.assertEqual(result.taxable_guests, 1)
        self.assertEqual(result.taxable_guest_nights, 3)

    def test_non_overlapping_same_person_still_two_guests(self):
        stay_a = _stay(
            check_in=date(2026, 1, 1),
            check_out=date(2026, 1, 3),
            birth_date=date(1990, 1, 1),
            row=2,
            document_number="P1",
        )
        stay_b = _stay(
            check_in=date(2026, 7, 1),
            check_out=date(2026, 7, 2),
            birth_date=date(1990, 1, 1),
            row=3,
            document_number="P1",
        )
        merged, merges = merge_overlapping_stays([stay_a, stay_b])
        self.assertEqual(merges, 0)
        result = ListingTally(listing=_listing(), status="kept")
        for stay in merged:
            apply_stay_to_tally(result, stay, 2026)
        self.assertEqual(result.taxable_guests, 2)
        self.assertEqual(result.taxable_guest_nights, 3)

    def test_format_report_promotes_grand_totals(self):
        listing_a = _listing("100201778901")
        listing_b = Listing(
            id="100401778901",
            name="Other",
            address="Praha",
            spreadsheet_id="sheet2",
            sheet_name="Form Responses 1",
        )
        tallies = [
            ListingTally(
                listing=listing_a,
                status="kept",
                taxable_guests=10,
                taxable_guest_nights=20,
                tax_czk=20 * TAX_RATE_CZK,
                excluded_auth_false=3,
                dedupe_merges=1,
                auth_column_index=12,
                auth_column_header="Registered With Authorities",
            ),
            ListingTally(
                listing=listing_b,
                status="deleted",
                taxable_guests=5,
                taxable_guest_nights=7,
                tax_czk=7 * TAX_RATE_CZK,
                excluded_auth_false=2,
                dedupe_merges=0,
            ),
        ]
        report = format_report(tallies, 2026, datetime(2026, 12, 2, 17, 0))
        self.assertIn("## Grand total (all accommodations)", report)
        self.assertIn("**15** taxable guests", report)
        self.assertIn("**27** taxable guest-nights", report)
        self.assertIn(f"**{27 * TAX_RATE_CZK}** Kč", report)
        self.assertIn("## Auth exclusions and dedupe", report)
        self.assertIn("| **All** | | **5** | **1** |", report)
        self.assertNotIn("| Status | IDUB |", report)

    def test_apply_checkout_fix_overrides_in_memory(self):
        stay = _stay(
            check_in=date(2025, 8, 31),
            check_out=date(2026, 9, 6),
            birth_date=date(2003, 8, 9),
            row=179,
        )
        fixed = apply_checkout_fix(
            stay,
            "100101778901",
            {("100101778901", 179): date(2025, 9, 6)},
        )
        self.assertEqual(fixed.check_out, date(2025, 9, 6))
        untouched = apply_checkout_fix(stay, "100101778901", {})
        self.assertEqual(untouched.check_out, date(2026, 9, 6))
        nights_fixed, _ = taxable_nights_in_year(fixed, 2026)
        self.assertEqual(nights_fixed, 0)

    def test_format_report_notes_virtual_fixes(self):
        listing = _listing("100101778901")
        tallies = [
            ListingTally(
                listing=listing,
                status="deleted",
                taxable_guests=1,
                taxable_guest_nights=2,
                tax_czk=100,
            )
        ]
        fixes = {("100101778901", 179): date(2025, 9, 6)}
        report = format_report(tallies, 2026, datetime(2026, 12, 2, 18, 0), fixes)
        self.assertIn("Virtual date fixes applied in memory only", report)
        self.assertIn("## Virtual checkout year-slip fixes", report)
        self.assertIn("| `100101778901` | 179 | 06.09.2025 |", report)


if __name__ == "__main__":
    unittest.main()
