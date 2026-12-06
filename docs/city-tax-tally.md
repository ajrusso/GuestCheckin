# City-tax year tally (Magnolia Sheets)

Script: [`scripts/city_tax_year_tally.py`](../scripts/city_tax_year_tally.py).

Computes **taxable guest-nights** and Kč for a calendar year from the Google Sheets listed in local `config.toml`.

## Rules

| Item | Rule |
|------|------|
| Rate | 50 Kč per taxable guest-night |
| Age | Completed age **≥ 18** on each **night date** (DOB vs night, not only check-in). Under 18: 0 |
| Night | Half-open `[check_in, check_out)` — check-out day is not a night stayed |
| Year | Only nights whose calendar date falls in `--year` |
| Metric | Taxable guest-nights (not unique heads) |

Kept IDUBs: `100201778901`, `100401778901`, `100501778901`. Deleted IDUBs still in config are reported when data exists (`100101778901`, `100301778901`); pass `--exclude-deleted` to omit them.

## Run

From the repo root (or `dist\GuestCheckin`) with local SA key and `config.toml`:

```powershell
pip install google-api-python-client google-auth tomli   # tomli only if Python < 3.11
python scripts\city_tax_year_tally.py --year 2026
python scripts\city_tax_year_tally.py --year 2026 -o city-tax-2026.md
python scripts\city_tax_year_tally.py --year 2026 --config .\config.toml --exclude-deleted
```

Default `--year` is the current calendar year. Config search order: `--config` → `./config.toml` → `src/config/config.toml` → `dist/GuestCheckin/config.toml`.

Unit tests (no Sheets access):

```powershell
python scripts\test_city_tax_year_tally.py
```

Do not commit `config.toml` or `service_account_key.json`.
