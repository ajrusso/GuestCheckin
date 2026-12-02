#!/usr/bin/env python3
"""Yearly Prague city-tax (lázeňský / local accommodation) tally from Magnolia Sheets.

Rate: 50 Kč per taxable guest-night. A guest-night is taxable when the guest's
completed age on that night date is >= 18 (on or after their 18th birthday).

Nights are half-open [check_in, check_out). Only nights whose calendar date
falls in the requested year are counted.

Config / SA: uses local GuestCheckin config.toml (same listings as the agent).
Does not print or write secrets, passport numbers, or full guest PII by default.
"""

from __future__ import annotations

import argparse
import sys
from dataclasses import dataclass, field
from datetime import date, datetime, timedelta
from pathlib import Path
from typing import Iterable, Optional

try:
    import tomllib  # Python 3.11+
except ModuleNotFoundError:  # pragma: no cover
    import tomli as tomllib  # type: ignore

from google.oauth2 import service_account
from googleapiclient.discovery import build

TAX_RATE_CZK = 50
SCOPES = ["https://www.googleapis.com/auth/spreadsheets.readonly"]

# Vincent (13 Nov 2026): keep these three; optionally still report deleted if data exists.
KEPT_LISTING_IDS = {
    "100201778901",
    "100401778901",
    "100501778901",
}
DELETED_LISTING_IDS = {
    "100101778901",
    "100301778901",
}

# Sheet columns (1-based / 0-based index) — same mapping as Reservation scanner.
COL_CHECK_IN = 2
COL_CHECK_OUT = 3
COL_SURNAME = 4
COL_FIRST_NAME = 5
COL_BIRTH_DATE = 6


@dataclass
class Listing:
    id: str
    name: str
    address: str
    spreadsheet_id: str
    sheet_name: str


@dataclass
class GuestStay:
    row: int
    check_in: date
    check_out: date
    birth_date: date
    surname: str
    first_name: str


@dataclass
class ListingTally:
    listing: Listing
    status: str  # kept | deleted | other
    taxable_guest_nights: int = 0
    tax_czk: int = 0
    guest_rows_scanned: int = 0
    stays_overlapping_year: int = 0
    skipped_rows: list[str] = field(default_factory=list)
    by_month: dict[int, int] = field(default_factory=dict)  # month -> taxable nights


def parse_sheet_date(raw: str) -> date:
    """Parse Magnolia sheet dates (dd.mm.yyyy), optionally with a trailing time."""
    text = (raw or "").strip().strip('"')
    if not text:
        raise ValueError("empty date")
    # Forms sometimes append " HH:MM:SS"
    date_part = text.split()[0]
    for fmt in ("%d.%m.%Y", "%d/%m/%Y", "%Y-%m-%d"):
        try:
            return datetime.strptime(date_part, fmt).date()
        except ValueError:
            continue
    raise ValueError(f"unrecognized date: {raw!r}")


def age_on(dob: date, on_day: date) -> int:
    """Completed years of age on on_day (birthday advances age that calendar day)."""
    years = on_day.year - dob.year
    if (on_day.month, on_day.day) < (dob.month, dob.day):
        years -= 1
    return years


def is_taxable_on_night(dob: date, night: date) -> bool:
    """True when guest is age >= 18 on the night date (preferred brief rule)."""
    return age_on(dob, night) >= 18


def iter_nights(check_in: date, check_out: date) -> Iterable[date]:
    """Half-open stay nights: check-in night through the night before check-out."""
    if check_out <= check_in:
        return
    d = check_in
    while d < check_out:
        yield d
        d += timedelta(days=1)


def taxable_nights_in_year(
    stay: GuestStay, year: int
) -> tuple[int, dict[int, int]]:
    """Return (taxable night count in year, month -> nights)."""
    year_start = date(year, 1, 1)
    year_end = date(year, 12, 31)
    total = 0
    by_month: dict[int, int] = {}
    for night in iter_nights(stay.check_in, stay.check_out):
        if night < year_start or night > year_end:
            continue
        if not is_taxable_on_night(stay.birth_date, night):
            continue
        total += 1
        by_month[night.month] = by_month.get(night.month, 0) + 1
    return total, by_month


def resolve_config_path(explicit: Optional[Path]) -> Path:
    if explicit is not None:
        return explicit
    env = Path(__file__).resolve().parents[1]
    candidates = [
        env / "config.toml",
        env / "src" / "config" / "config.toml",
        env / "dist" / "GuestCheckin" / "config.toml",
        Path.cwd() / "config.toml",
    ]
    for path in candidates:
        if path.is_file():
            return path
    raise FileNotFoundError(
        "No config.toml found. Pass --config or place config.toml in the repo root."
    )


def load_listings(config_path: Path) -> tuple[list[Listing], Path]:
    with config_path.open("rb") as f:
        cfg = tomllib.load(f)

    sa_raw = cfg.get("service_account_key_filepath", "./service_account_key.json")
    sa_path = Path(sa_raw)
    if not sa_path.is_absolute():
        sa_path = (config_path.parent / sa_path).resolve()

    listings: list[Listing] = []
    for block in cfg.get("listing", []):
        lid = str(block.get("id", "")).strip()
        sid = str(block.get("google_spreadsheet_id", "")).strip()
        if not lid or not sid:
            continue
        listings.append(
            Listing(
                id=lid,
                name=str(block.get("name", "")).strip(),
                address=str(block.get("address", "")).strip(),
                spreadsheet_id=sid,
                sheet_name=str(block.get("google_sheet_name", "Form Responses 1")).strip()
                or "Form Responses 1",
            )
        )
    if not listings:
        raise ValueError(f"No [[listing]] entries in {config_path}")
    return listings, sa_path


def listing_status(listing_id: str) -> str:
    if listing_id in KEPT_LISTING_IDS:
        return "kept"
    if listing_id in DELETED_LISTING_IDS:
        return "deleted"
    return "other"


def cell(row: list, idx: int) -> str:
    if idx >= len(row):
        return ""
    return str(row[idx]).strip()


def parse_guest_row(row_num: int, values: list) -> GuestStay:
    return GuestStay(
        row=row_num,
        check_in=parse_sheet_date(cell(values, COL_CHECK_IN)),
        check_out=parse_sheet_date(cell(values, COL_CHECK_OUT)),
        birth_date=parse_sheet_date(cell(values, COL_BIRTH_DATE)),
        surname=cell(values, COL_SURNAME),
        first_name=cell(values, COL_FIRST_NAME),
    )


def fetch_sheet_rows(sheets_api, listing: Listing) -> list[list]:
    # Quote sheet title for names with spaces.
    title = listing.sheet_name.replace("'", "''")
    range_a1 = f"'{title}'!A2:L"
    resp = (
        sheets_api.values()
        .get(spreadsheetId=listing.spreadsheet_id, range=range_a1)
        .execute()
    )
    return resp.get("values", [])


def tally_listing(sheets_api, listing: Listing, year: int) -> ListingTally:
    result = ListingTally(listing=listing, status=listing_status(listing.id))
    raw_rows = fetch_sheet_rows(sheets_api, listing)
    result.guest_rows_scanned = len(raw_rows)

    for offset, values in enumerate(raw_rows):
        row_num = offset + 2  # header is row 1
        # Skip blank / partial rows
        if not any(str(c).strip() for c in values):
            continue
        try:
            stay = parse_guest_row(row_num, values)
        except ValueError as e:
            result.skipped_rows.append(f"row {row_num}: {e}")
            continue

        nights, by_month = taxable_nights_in_year(stay, year)
        if nights == 0 and not any(
            year == n.year for n in iter_nights(stay.check_in, stay.check_out)
        ):
            continue
        # Count stay as overlapping year if any night in year (taxable or not)
        year_nights = [
            n
            for n in iter_nights(stay.check_in, stay.check_out)
            if n.year == year
        ]
        if not year_nights:
            continue
        result.stays_overlapping_year += 1
        result.taxable_guest_nights += nights
        for month, count in by_month.items():
            result.by_month[month] = result.by_month.get(month, 0) + count

    result.tax_czk = result.taxable_guest_nights * TAX_RATE_CZK
    return result


def format_report(tallies: list[ListingTally], year: int, generated: datetime) -> str:
    kept = [t for t in tallies if t.status == "kept"]
    deleted = [t for t in tallies if t.status == "deleted"]
    other = [t for t in tallies if t.status == "other"]

    def section_total(items: list[ListingTally]) -> tuple[int, int]:
        nights = sum(t.taxable_guest_nights for t in items)
        return nights, nights * TAX_RATE_CZK

    all_nights, all_czk = section_total(tallies)
    kept_nights, kept_czk = section_total(kept)

    lines: list[str] = []
    lines.append(f"# Magnolia city-tax year tally — {year}")
    lines.append("")
    lines.append(f"Generated: {generated.strftime('%Y-%m-%d %H:%M')} (America/Phoenix local machine time).")
    lines.append("")
    lines.append("## Rules")
    lines.append("")
    lines.append(f"- **Rate:** {TAX_RATE_CZK} Kč per taxable guest-night.")
    lines.append(
        "- **Who pays:** guests with completed age **≥ 18** on the night date "
        "(on or after their 18th birthday). Under 18: 0 Kč."
    )
    lines.append(
        "- **Age rule:** compare date of birth to **each night date** "
        "(not only check-in). Age advances on the birthday calendar day."
    )
    lines.append(
        "- **Night definition:** half-open interval `[check_in, check_out)` — "
        "the check-out calendar day is not a night stayed."
    )
    lines.append(
        f"- **Year filter:** only nights whose date falls in calendar year {year}."
    )
    lines.append(
        "- **Metric:** taxable guest-nights (not unique heads). Stays that cross "
        "year boundaries contribute only the nights inside the year."
    )
    lines.append("")
    lines.append("## Per accommodation")
    lines.append("")
    lines.append(
        "| Status | IDUB | Name | Taxable guest-nights | Tax (Kč) | Stays in year | Rows scanned | Skipped |"
    )
    lines.append("| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |")

    for t in sorted(tallies, key=lambda x: x.listing.id):
        lines.append(
            f"| {t.status} | `{t.listing.id}` | {t.listing.name} | "
            f"{t.taxable_guest_nights} | {t.tax_czk} | {t.stays_overlapping_year} | "
            f"{t.guest_rows_scanned} | {len(t.skipped_rows)} |"
        )

    lines.append("")
    lines.append("## Totals")
    lines.append("")
    lines.append(f"| Scope | Taxable guest-nights | Tax (Kč) |")
    lines.append("| --- | ---: | ---: |")
    lines.append(f"| Kept listings only | {kept_nights} | {kept_czk} |")
    if deleted:
        dn, dc = section_total(deleted)
        lines.append(f"| Deleted listings (data still present) | {dn} | {dc} |")
    if other:
        on, oc = section_total(other)
        lines.append(f"| Other listings | {on} | {oc} |")
    lines.append(f"| **All accommodations in config** | **{all_nights}** | **{all_czk}** |")
    lines.append("")

    lines.append("## Monthly breakdown (taxable guest-nights)")
    lines.append("")
    header = "| Accommodation |" + "".join(f" {m:02d} |" for m in range(1, 13)) + " Year |"
    lines.append(header)
    lines.append("| --- |" + " ---: |" * 12 + " ---: |")
    for t in sorted(tallies, key=lambda x: x.listing.id):
        cells = "".join(f" {t.by_month.get(m, 0)} |" for m in range(1, 13))
        # IDUBs share a trailing facility code; first 6 digits distinguish listings.
        short = t.listing.id[:6] if len(t.listing.id) >= 6 else t.listing.id
        lines.append(
            f"| `{short}` ({t.status}) |{cells} {t.taxable_guest_nights} |"
        )
    month_totals = {
        m: sum(t.by_month.get(m, 0) for t in tallies) for m in range(1, 13)
    }
    cells = "".join(f" {month_totals[m]} |" for m in range(1, 13))
    lines.append(f"| **All** |{cells} **{all_nights}** |")
    lines.append("")

    skip_notes = [(t.listing.id, t.skipped_rows) for t in tallies if t.skipped_rows]
    if skip_notes:
        lines.append("## Data notes")
        lines.append("")
        lines.append(
            "Rows skipped because check-in, check-out, or DOB could not be parsed "
            "(counts above exclude them):"
        )
        lines.append("")
        for lid, notes in skip_notes:
            lines.append(f"- `{lid}`: {len(notes)} row(s)")
            for note in notes[:20]:
                lines.append(f"  - {note}")
            if len(notes) > 20:
                lines.append(f"  - … {len(notes) - 20} more")
        lines.append("")

    lines.append("## Listings reference")
    lines.append("")
    for t in sorted(tallies, key=lambda x: x.listing.id):
        lines.append(
            f"- `{t.listing.id}` ({t.status}) — {t.listing.name} — {t.listing.address}"
        )
    lines.append("")
    return "\n".join(lines)


def build_sheets_service(sa_path: Path):
    if not sa_path.is_file():
        raise FileNotFoundError(f"Service account key not found: {sa_path}")
    creds = service_account.Credentials.from_service_account_file(
        str(sa_path), scopes=SCOPES
    )
    return build("sheets", "v4", credentials=creds, cache_discovery=False)


def run(year: int, config: Optional[Path], output: Optional[Path], include_deleted: bool) -> str:
    config_path = resolve_config_path(config)
    listings, sa_path = load_listings(config_path)
    if not include_deleted:
        listings = [L for L in listings if listing_status(L.id) != "deleted"]

    sheets = build_sheets_service(sa_path).spreadsheets()
    tallies = [tally_listing(sheets, listing, year) for listing in listings]
    report = format_report(tallies, year, datetime.now())

    if output is not None:
        output.parent.mkdir(parents=True, exist_ok=True)
        output.write_text(report, encoding="utf-8")
        print(f"Wrote {output}", file=sys.stderr)
    return report


def main(argv: Optional[list[str]] = None) -> int:
    parser = argparse.ArgumentParser(
        description="Yearly Magnolia Sheets city-tax tally (50 Kč / taxable guest-night)."
    )
    parser.add_argument(
        "--year",
        type=int,
        default=date.today().year,
        help="Calendar year to tally (default: current year).",
    )
    parser.add_argument(
        "--config",
        type=Path,
        default=None,
        help="Path to GuestCheckin config.toml (default: search common local paths).",
    )
    parser.add_argument(
        "--output",
        "-o",
        type=Path,
        default=None,
        help="Write Markdown report to this path (also prints to stdout).",
    )
    parser.add_argument(
        "--exclude-deleted",
        action="store_true",
        help="Omit deleted IDUBs (100101, 100301) even if still in config.",
    )
    args = parser.parse_args(argv)

    report = run(
        year=args.year,
        config=args.config,
        output=args.output,
        include_deleted=not args.exclude_deleted,
    )
    print(report)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
