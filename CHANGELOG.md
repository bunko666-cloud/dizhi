# Changelog

## 0.2.0 — 2026-12-22

### Added
- `dizhi_irr(cashflows numeric[], guess numeric DEFAULT 0.1)`: periodic internal rate of return.
- `dizhi_xirr(cashflows numeric[], dates date[], guess numeric DEFAULT 0.1)`: irregular-date internal rate of return, actual/365 from the earliest date.
- `dizhi_mirr(cashflows numeric[], finance_rate numeric, reinvest_rate numeric)`: modified internal rate of return.

All three are `IMMUTABLE STRICT PARALLEL SAFE`. Invalid inputs raise SQLSTATE `22023`. Results are rounded to 8 decimal places.

### Upgrade
- Install the 0.2.0 library, then `ALTER EXTENSION dizhi UPDATE TO '0.2.0';`.
- Upgrade script: [`sql/dizhi--0.1.0--0.2.0.sql`](sql/dizhi--0.1.0--0.2.0.sql).
