"""Unit tests for city_tax_year_tally age / night logic (no Google API)."""

from datetime import date
import unittest

from city_tax_year_tally import (
    GuestStay,
    age_on,
    is_taxable_on_night,
    iter_nights,
    taxable_nights_in_year,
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
        stay = GuestStay(
            row=2,
            check_in=date(2025, 12, 30),
            check_out=date(2026, 1, 5),
            birth_date=date(2008, 1, 2),
            surname="Test",
            first_name="Guest",
        )
        nights, by_month = taxable_nights_in_year(stay, 2026)
        # 2026 nights: Jan 1 (17), Jan 2–4 (18) → 3 taxable
        self.assertEqual(nights, 3)
        self.assertEqual(by_month, {1: 3})

        nights_2025, by_month_2025 = taxable_nights_in_year(stay, 2025)
        # 2025 nights Dec 30–31: still 17 → 0 taxable
        self.assertEqual(nights_2025, 0)
        self.assertEqual(by_month_2025, {})


if __name__ == "__main__":
    unittest.main()
