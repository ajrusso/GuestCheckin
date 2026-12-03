"""Unit tests for city_tax_year_tally age / night / taxable-guest logic (no Google API)."""

from datetime import date
import unittest

from city_tax_year_tally import (
    GuestStay,
    Listing,
    ListingTally,
    TAX_RATE_CZK,
    age_on,
    apply_checkout_fix,
    apply_stay_to_tally,
    format_report,
    is_taxable_guest_in_year,
    is_taxable_on_night,
    iter_nights,
    taxable_nights_in_year,
)
from datetime import datetime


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
) -> GuestStay:
    return GuestStay(
        row=row,
        check_in=check_in,
        check_out=check_out,
        birth_date=birth_date,
        surname="Test",
        first_name="Guest",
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
        # Turns 18 mid-stay on 2026-01-02; stay crosses from 2025 into 2026.
        stay = _stay(
            check_in=date(2025, 12, 30),
            check_out=date(2026, 1, 5),
            birth_date=date(2008, 1, 2),
        )
        nights, by_month = taxable_nights_in_year(stay, 2026)
        # 2026 nights: Jan 1 (17), Jan 2–4 (18) → 3 taxable
        self.assertEqual(nights, 3)
        self.assertEqual(by_month, {1: 3})
        self.assertTrue(is_taxable_guest_in_year(stay, 2026))

        nights_2025, by_month_2025 = taxable_nights_in_year(stay, 2025)
        # 2025 nights Dec 30–31: still 17 → 0 taxable
        self.assertEqual(nights_2025, 0)
        self.assertEqual(by_month_2025, {})
        self.assertFalse(is_taxable_guest_in_year(stay, 2025))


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

    def test_two_rows_same_person_count_as_two_guests(self):
        # Taxable guests are sheet rows, not unique heads.
        stay_a = _stay(
            check_in=date(2026, 1, 1),
            check_out=date(2026, 1, 3),
            birth_date=date(1990, 1, 1),
            row=2,
        )
        stay_b = _stay(
            check_in=date(2026, 7, 1),
            check_out=date(2026, 7, 2),
            birth_date=date(1990, 1, 1),
            row=3,
        )
        result = ListingTally(listing=_listing(), status="kept")
        apply_stay_to_tally(result, stay_a, 2026)
        apply_stay_to_tally(result, stay_b, 2026)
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
            ),
            ListingTally(
                listing=listing_b,
                status="deleted",
                taxable_guests=5,
                taxable_guest_nights=7,
                tax_czk=7 * TAX_RATE_CZK,
            ),
        ]
        report = format_report(tallies, 2026, datetime(2026, 12, 2, 17, 0))
        self.assertIn("## Grand total (all accommodations)", report)
        self.assertIn("**15** taxable guests", report)
        self.assertIn("**27** taxable guest-nights", report)
        self.assertIn(f"**{27 * TAX_RATE_CZK}** Kč", report)
        self.assertIn("| Taxable guests | Taxable guest-nights | Tax (Kč) |", report)
        self.assertIn("| IDUB | Name | Taxable guests | Taxable guest-nights | Tax (Kč) |", report)
        # Status column removed from the main per-accommodation table.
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
        self.assertEqual(fixed.check_in, stay.check_in)
        # Without a matching fix, stay is unchanged.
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
