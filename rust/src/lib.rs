//! 帝雉 (dizhi) 0.2.0 — Commercial allocation, Taiwan VAT, progressive tiered fees,
//! installment amortization, NPV/CAGR, Taiwan uppercase currency, reconciliation & day proration
//! for PostgreSQL in Rust (pgrx 0.19.5).
//!
//! All 19 public functions are IMMUTABLE + PARALLEL SAFE + STRICT pure functions.

use pgrx::prelude::*;
use pgrx::AnyNumeric;
use std::str::FromStr;

mod decimal;
mod finance;

use decimal::{BigDec, ParamError};

::pgrx::pg_module_magic!(name, version);

fn fail(msg: String) -> ! {
    ereport!(
        ERROR,
        PgSqlErrorCode::ERRCODE_INVALID_PARAMETER_VALUE,
        format!("dizhi: {msg}")
    );
}

fn ok<T>(r: Result<T, ParamError>) -> T {
    match r {
        Ok(v) => v,
        Err(ParamError(m)) => fail(m),
    }
}

fn num_to_dec(n: &AnyNumeric) -> BigDec {
    let s = n.to_string();
    ok(BigDec::parse(&s))
}

fn dec_to_num(d: &BigDec) -> AnyNumeric {
    let s = d.to_string_exact();
    AnyNumeric::from_str(&s).unwrap_or_else(|e| fail(format!("failed to convert '{s}' to numeric: {e}")))
}

fn array_to_decs(arr: Array<AnyNumeric>, name: &str) -> Vec<BigDec> {
    let mut out = Vec::with_capacity(arr.len());
    for elem in arr {
        match elem {
            Some(v) => out.push(num_to_dec(&v)),
            None => fail(format!("{name} array must not contain NULL elements")),
        }
    }
    out
}

// =========================================================================
// Group A: Exact Commercial Allocation & Rounding (4)
// =========================================================================

#[pg_extern(immutable, parallel_safe)]
fn dizhi_allocate_exact(
    total: AnyNumeric,
    weights: Array<AnyNumeric>,
    scale: default!(i32, "0"),
) -> Vec<AnyNumeric> {
    let t = num_to_dec(&total);
    let w = array_to_decs(weights, "weights");
    let res = ok(finance::allocate_exact(&t, &w, scale));
    res.iter().map(dec_to_num).collect()
}

#[pg_extern(immutable, parallel_safe)]
fn dizhi_allocate_equal(
    total: AnyNumeric,
    parts: i32,
    scale: default!(i32, "0"),
) -> Vec<AnyNumeric> {
    let t = num_to_dec(&total);
    let res = ok(finance::allocate_equal(&t, parts, scale));
    res.iter().map(dec_to_num).collect()
}

#[pg_extern(immutable, parallel_safe)]
fn dizhi_round_half_even(
    val: AnyNumeric,
    scale: default!(i32, "0"),
) -> AnyNumeric {
    let v = num_to_dec(&val);
    let res = ok(finance::round_half_even(&v, scale));
    dec_to_num(&res)
}

#[pg_extern(immutable, parallel_safe)]
fn dizhi_round_tw_tax(val: AnyNumeric) -> i64 {
    let v = num_to_dec(&val);
    ok(finance::round_tw_tax(&v))
}

// =========================================================================
// Group B: Taiwan VAT & Tiered Progressive Fees (4)
// =========================================================================

#[pg_extern(immutable, parallel_safe)]
fn dizhi_tw_vat_split(
    gross_amount: AnyNumeric,
    tax_rate: default!(AnyNumeric, "0.05"),
) -> pgrx::JsonB {
    let g = num_to_dec(&gross_amount);
    let r = num_to_dec(&tax_rate);
    pgrx::JsonB(ok(finance::tw_vat_split(&g, &r)))
}

#[pg_extern(immutable, parallel_safe)]
fn dizhi_tw_vat_add(
    net_amount: AnyNumeric,
    tax_rate: default!(AnyNumeric, "0.05"),
) -> pgrx::JsonB {
    let n = num_to_dec(&net_amount);
    let r = num_to_dec(&tax_rate);
    pgrx::JsonB(ok(finance::tw_vat_add(&n, &r)))
}

#[pg_extern(immutable, parallel_safe)]
fn dizhi_tiered_fee(
    amount: AnyNumeric,
    brackets: Array<AnyNumeric>,
    rates: Array<AnyNumeric>,
) -> AnyNumeric {
    let a = num_to_dec(&amount);
    let b = array_to_decs(brackets, "brackets");
    let r = array_to_decs(rates, "rates");
    let res = ok(finance::tiered_fee(&a, &b, &r));
    dec_to_num(&res)
}

#[pg_extern(immutable, parallel_safe)]
fn dizhi_effective_rate(
    amount: AnyNumeric,
    brackets: Array<AnyNumeric>,
    rates: Array<AnyNumeric>,
) -> AnyNumeric {
    let a = num_to_dec(&amount);
    let b = array_to_decs(brackets, "brackets");
    let r = array_to_decs(rates, "rates");
    let res = ok(finance::effective_rate(&a, &b, &r));
    dec_to_num(&res)
}

// =========================================================================
// Group C: Installment Amortization, NPV & CAGR (5)
// =========================================================================

#[pg_extern(immutable, parallel_safe)]
fn dizhi_pmt(
    principal: AnyNumeric,
    annual_rate: AnyNumeric,
    periods: i32,
    scale: default!(i32, "0"),
) -> AnyNumeric {
    let p = num_to_dec(&principal);
    let r = num_to_dec(&annual_rate);
    let res = ok(finance::pmt(&p, &r, periods, scale));
    dec_to_num(&res)
}

#[pg_extern(immutable, parallel_safe)]
fn dizhi_amortize_summary(
    principal: AnyNumeric,
    annual_rate: AnyNumeric,
    periods: i32,
    scale: default!(i32, "0"),
) -> pgrx::JsonB {
    let p = num_to_dec(&principal);
    let r = num_to_dec(&annual_rate);
    pgrx::JsonB(ok(finance::amortize_summary(&p, &r, periods, scale)))
}

#[pg_extern(immutable, parallel_safe)]
fn dizhi_amortize_period(
    principal: AnyNumeric,
    annual_rate: AnyNumeric,
    periods: i32,
    target_period: i32,
    scale: default!(i32, "0"),
) -> pgrx::JsonB {
    let p = num_to_dec(&principal);
    let r = num_to_dec(&annual_rate);
    pgrx::JsonB(ok(finance::amortize_period(&p, &r, periods, target_period, scale)))
}

#[pg_extern(immutable, parallel_safe)]
fn dizhi_npv(
    rate: AnyNumeric,
    cashflows: Array<AnyNumeric>,
) -> AnyNumeric {
    let r = num_to_dec(&rate);
    let cf = array_to_decs(cashflows, "cashflows");
    let res = ok(finance::npv(&r, &cf));
    dec_to_num(&res)
}

#[pg_extern(immutable, parallel_safe)]
fn dizhi_cagr(
    begin_val: AnyNumeric,
    end_val: AnyNumeric,
    years: AnyNumeric,
) -> AnyNumeric {
    let b = num_to_dec(&begin_val);
    let e = num_to_dec(&end_val);
    let y = num_to_dec(&years);
    let res = ok(finance::cagr(&b, &e, &y));
    dec_to_num(&res)
}

// =========================================================================
// Group D: Taiwan Uppercase Currency, Reconciliation & Day Proration (3)
// =========================================================================

#[pg_extern(immutable, parallel_safe)]
fn dizhi_tw_amount_upper(amount: i64) -> String {
    ok(finance::tw_amount_upper(amount))
}

#[pg_extern(immutable, parallel_safe)]
fn dizhi_reconcile_diff(
    expected: AnyNumeric,
    actual: AnyNumeric,
    tolerance: default!(AnyNumeric, "0"),
) -> pgrx::JsonB {
    let e = num_to_dec(&expected);
    let a = num_to_dec(&actual);
    let t = num_to_dec(&tolerance);
    pgrx::JsonB(ok(finance::reconcile_diff(&e, &a, &t)))
}

#[pg_extern(immutable, parallel_safe)]
fn dizhi_prorate_days(
    amount: AnyNumeric,
    used_days: i32,
    total_days: i32,
    scale: default!(i32, "0"),
) -> AnyNumeric {
    let a = num_to_dec(&amount);
    let res = ok(finance::prorate_days(&a, used_days, total_days, scale));
    dec_to_num(&res)
}


// =========================================================================
// Group E (0.2.0): IRR, XIRR, MIRR
// =========================================================================

#[pg_extern(immutable, parallel_safe)]
fn dizhi_irr(
    cashflows: Array<AnyNumeric>,
    guess: default!(AnyNumeric, "0.1"),
) -> AnyNumeric {
    let cf = array_to_decs(cashflows, "cashflows");
    let g = num_to_dec(&guess);
    let res = ok(finance::irr(&cf, &g));
    dec_to_num(&res)
}

#[pg_extern(immutable, parallel_safe)]
fn dizhi_xirr(
    cashflows: Array<AnyNumeric>,
    dates: Array<pgrx::datum::Date>,
    guess: default!(AnyNumeric, "0.1"),
) -> AnyNumeric {
    let cf = array_to_decs(cashflows, "cashflows");
    let mut days = Vec::with_capacity(dates.len());
    for item in dates {
        match item {
            Some(d) => {
                if !d.is_finite() {
                    fail("dates array must not contain infinity or -infinity".to_string());
                }
                days.push(d.to_pg_epoch_days());
            }
            None => fail("dates array must not contain NULL elements".to_string()),
        }
    }
    let g = num_to_dec(&guess);
    let res = ok(finance::xirr(&cf, &days, &g));
    dec_to_num(&res)
}

#[pg_extern(immutable, parallel_safe)]
fn dizhi_mirr(
    cashflows: Array<AnyNumeric>,
    finance_rate: AnyNumeric,
    reinvest_rate: AnyNumeric,
) -> AnyNumeric {
    let cf = array_to_decs(cashflows, "cashflows");
    let fr = num_to_dec(&finance_rate);
    let rr = num_to_dec(&reinvest_rate);
    let res = ok(finance::mirr(&cf, &fr, &rr));
    dec_to_num(&res)
}

// =========================================================================
// Unit Tests
// =========================================================================

#[cfg(test)]
mod tests {
    use crate::decimal::BigDec;
    use crate::finance::*;

    fn d(s: &str) -> BigDec {
        BigDec::parse(s).unwrap()
    }

    fn ds(vals: &[BigDec]) -> Vec<String> {
        vals.iter().map(|v| v.to_string_exact()).collect()
    }

    #[test]
    fn test_bigdec_parse_and_errors() {
        assert_eq!(d("0").to_string_exact(), "0");
        assert_eq!(d("-0.00").to_string_exact(), "0.00");
        assert_eq!(d("1.23e4").to_string_exact(), "12300");
        assert_eq!(d("123e-2").to_string_exact(), "1.23");
        assert!(BigDec::parse("NaN").is_err());
        assert!(BigDec::parse("Infinity").is_err());
        assert!(BigDec::parse("-Infinity").is_err());
        assert!(BigDec::parse("").is_err());
    }

    #[test]
    fn test_allocate_exact_basic_and_ties() {
        // Equal weights -> tie-breaking by lowest index
        let r = allocate_exact(&d("100"), &[d("1"), d("1"), d("1")], 0).unwrap();
        assert_eq!(ds(&r), vec!["34", "33", "33"]);

        // Negative total symmetry
        let rn = allocate_exact(&d("-100"), &[d("1"), d("1"), d("1")], 0).unwrap();
        assert_eq!(ds(&rn), vec!["-34", "-33", "-33"]);

        // Scale 2
        let r2 = allocate_exact(&d("100"), &[d("1"), d("2"), d("3")], 2).unwrap();
        assert_eq!(ds(&r2), vec!["16.67", "33.33", "50.00"]);

        // Zero weight allowed when sum > 0
        let rz = allocate_exact(&d("100"), &[d("0"), d("1"), d("1")], 0).unwrap();
        assert_eq!(ds(&rz), vec!["0", "50", "50"]);

        // Decimal weights
        let rd = allocate_exact(&d("1000"), &[d("0.15"), d("0.35"), d("0.50")], 0).unwrap();
        assert_eq!(ds(&rd), vec!["150", "350", "500"]);

        // Zero total
        let r0 = allocate_exact(&d("0"), &[d("1"), d("2")], 2).unwrap();
        assert_eq!(ds(&r0), vec!["0.00", "0.00"]);
    }

    #[test]
    fn test_allocate_exact_errors() {
        assert!(allocate_exact(&d("100"), &[], 0).is_err());
        assert!(allocate_exact(&d("100"), &[d("0"), d("0")], 0).is_err());
        assert!(allocate_exact(&d("100"), &[d("1"), d("-1")], 0).is_err());
        assert!(allocate_exact(&d("100"), &[d("1")], -1).is_err());
        assert!(allocate_exact(&d("100"), &[d("1")], 7).is_err());
    }

    #[test]
    fn test_allocate_equal() {
        assert_eq!(ds(&allocate_equal(&d("100"), 3, 0).unwrap()), vec!["34", "33", "33"]);
        assert_eq!(ds(&allocate_equal(&d("-100"), 3, 0).unwrap()), vec!["-34", "-33", "-33"]);
        assert_eq!(ds(&allocate_equal(&d("100"), 3, 2).unwrap()), vec!["33.34", "33.33", "33.33"]);
        assert_eq!(ds(&allocate_equal(&d("10"), 4, 0).unwrap()), vec!["3", "3", "2", "2"]);
        assert!(allocate_equal(&d("100"), 0, 0).is_err());
        assert!(allocate_equal(&d("100"), 3, 7).is_err());
    }

    #[test]
    fn test_round_half_even() {
        assert_eq!(round_half_even(&d("2.5"), 0).unwrap().to_string_exact(), "2");
        assert_eq!(round_half_even(&d("3.5"), 0).unwrap().to_string_exact(), "4");
        assert_eq!(round_half_even(&d("-2.5"), 0).unwrap().to_string_exact(), "-2");
        assert_eq!(round_half_even(&d("-3.5"), 0).unwrap().to_string_exact(), "-4");
        assert_eq!(round_half_even(&d("2.500001"), 0).unwrap().to_string_exact(), "3");
        assert_eq!(round_half_even(&d("1.225"), 2).unwrap().to_string_exact(), "1.22");
        assert_eq!(round_half_even(&d("1.235"), 2).unwrap().to_string_exact(), "1.24");
        assert_eq!(round_half_even(&d("125"), -1).unwrap().to_string_exact(), "120");
        assert_eq!(round_half_even(&d("135"), -1).unwrap().to_string_exact(), "140");
        assert!(round_half_even(&d("1"), -7).is_err());
        assert!(round_half_even(&d("1"), 13).is_err());
    }

    #[test]
    fn test_round_tw_tax() {
        assert_eq!(round_tw_tax(&d("2.5")).unwrap(), 3);
        assert_eq!(round_tw_tax(&d("-2.5")).unwrap(), -3);
        assert_eq!(round_tw_tax(&d("2.499999999")).unwrap(), 2);
        assert_eq!(round_tw_tax(&d("-2.499999999")).unwrap(), -2);
        assert_eq!(round_tw_tax(&d("0")).unwrap(), 0);
    }

    #[test]
    fn test_tw_vat_split_and_add() {
        let s = tw_vat_split(&d("105"), &d("0.05")).unwrap();
        assert_eq!(s["gross"].as_i64().unwrap(), 105);
        assert_eq!(s["net"].as_i64().unwrap(), 100);
        assert_eq!(s["tax"].as_i64().unwrap(), 5);

        let s2 = tw_vat_split(&d("100"), &d("0.05")).unwrap();
        assert_eq!(s2["gross"].as_i64().unwrap(), 100);
        assert_eq!(s2["net"].as_i64().unwrap(), 95);
        assert_eq!(s2["tax"].as_i64().unwrap(), 5);

        let a = tw_vat_add(&d("100"), &d("0.05")).unwrap();
        assert_eq!(a["net"].as_i64().unwrap(), 100);
        assert_eq!(a["tax"].as_i64().unwrap(), 5);
        assert_eq!(a["gross"].as_i64().unwrap(), 105);

        let a2 = tw_vat_add(&d("10"), &d("0.05")).unwrap();
        assert_eq!(a2["tax"].as_i64().unwrap(), 1); // 0.5 -> 1
        assert_eq!(a2["gross"].as_i64().unwrap(), 11);

        assert!(tw_vat_split(&d("100"), &d("-0.05")).is_err());
        assert!(tw_vat_add(&d("100"), &d("-0.01")).is_err());
    }

    #[test]
    fn test_tiered_fee_and_effective_rate() {
        let b = vec![d("1000"), d("5000")];
        let r_open = vec![d("0.01"), d("0.02"), d("0.03")];
        let r_cap = vec![d("0.01"), d("0.02")];

        // 0
        assert_eq!(tiered_fee(&d("0"), &b, &r_open).unwrap().to_string_exact(), "0.000000");
        assert_eq!(effective_rate(&d("0"), &b, &r_open).unwrap().to_string_exact(), "0.000000");

        // 10000: 1000*0.01 + 4000*0.02 + 5000*0.03 = 10 + 80 + 150 = 240
        assert_eq!(tiered_fee(&d("10000"), &b, &r_open).unwrap().to_string_exact(), "240.000000");
        assert_eq!(effective_rate(&d("10000"), &b, &r_open).unwrap().to_string_exact(), "0.024000");

        // Capped (len(rates) == len(brackets)): 1000*0.01 + 4000*0.02 = 90
        assert_eq!(tiered_fee(&d("10000"), &b, &r_cap).unwrap().to_string_exact(), "90.000000");
        assert_eq!(effective_rate(&d("10000"), &b, &r_cap).unwrap().to_string_exact(), "0.009000");

        // Validation errors
        assert!(tiered_fee(&d("-1"), &b, &r_open).is_err());
        assert!(tiered_fee(&d("100"), &[d("5000"), d("1000")], &r_cap).is_err());
        assert!(tiered_fee(&d("100"), &[d("0"), d("1000")], &r_cap).is_err());
        assert!(tiered_fee(&d("100"), &b, &[d("0.01")]).is_err());
    }

    #[test]
    fn test_pmt_and_amortization() {
        // 0% rate
        assert_eq!(pmt(&d("12000"), &d("0"), 12, 0).unwrap().to_string_exact(), "1000");
        // 1000000 at 2.4% annual (0.2% monthly) for 12 months
        let p = pmt(&d("1000000"), &d("0.024"), 12, 0).unwrap();
        assert_eq!(p.to_string_exact(), "84421");

        let sum = amortize_summary(&d("1000000"), &d("0.024"), 12, 0).unwrap();
        let tp = BigDec::parse(&sum["total_payment"].to_string()).unwrap();
        let ti = BigDec::parse(&sum["total_interest"].to_string()).unwrap();
        assert_eq!(tp.sub(&ti), d("1000000"));

        let last = amortize_period(&d("1000000"), &d("0.024"), 12, 12, 0).unwrap();
        assert_eq!(last["end_balance"].to_string(), "0");
        assert_eq!(last["payment"].to_string(), sum["last_payment"].to_string());

        assert!(amortize_period(&d("1000000"), &d("0.024"), 12, 0, 0).is_err());
        assert!(amortize_period(&d("1000000"), &d("0.024"), 12, 13, 0).is_err());
    }

    #[test]
    fn test_npv_and_cagr() {
        // NPV at 10%: -1000 + 500/1.1 + 600/1.21 + 300/1.331 = 175.807663
        let v = npv(&d("0.10"), &[d("-1000"), d("500"), d("600"), d("300")]).unwrap();
        assert_eq!(v.to_string_exact(), "175.807663");
        assert!(npv(&d("-1"), &[d("100")]).is_err());
        assert!(npv(&d("0.1"), &[]).is_err());

        // CAGR: 100 -> 121 in 2 years = 0.100000
        assert_eq!(cagr(&d("100"), &d("121"), &d("2")).unwrap().to_string_exact(), "0.100000");
        assert_eq!(cagr(&d("100"), &d("100"), &d("5")).unwrap().to_string_exact(), "0.000000");
        assert!(cagr(&d("0"), &d("100"), &d("2")).is_err());
        assert!(cagr(&d("100"), &d("-10"), &d("2")).is_err());
        assert!(cagr(&d("100"), &d("120"), &d("0")).is_err());
    }

    #[test]
    fn test_tw_amount_upper() {
        assert_eq!(tw_amount_upper(0).unwrap(), "零元整");
        assert_eq!(tw_amount_upper(10).unwrap(), "壹拾元整");
        assert_eq!(tw_amount_upper(1005).unwrap(), "壹仟零伍元整");
        assert_eq!(tw_amount_upper(10000).unwrap(), "壹萬元整");
        assert_eq!(tw_amount_upper(10005).unwrap(), "壹萬零伍元整");
        assert_eq!(tw_amount_upper(1234500).unwrap(), "壹佰貳拾參萬肆仟伍佰元整");
        assert_eq!(tw_amount_upper(100000000).unwrap(), "壹億元整");
        assert_eq!(tw_amount_upper(100000005).unwrap(), "壹億零伍元整");
        assert_eq!(tw_amount_upper(100010000).unwrap(), "壹億零壹萬元整");
        assert_eq!(tw_amount_upper(101000).unwrap(), "壹拾萬壹仟元整");
        assert_eq!(tw_amount_upper(100100).unwrap(), "壹拾萬零壹佰元整");
        assert_eq!(tw_amount_upper(-105).unwrap(), "負壹佰零伍元整");
        assert_eq!(tw_amount_upper(1_000_000_000_000).unwrap(), "壹兆元整");
        assert!(tw_amount_upper(10_000_000_000_000_000).is_err());
    }

    #[test]
    fn test_reconcile_diff_and_prorate_days() {
        let m = reconcile_diff(&d("100.00"), &d("100.01"), &d("0.01")).unwrap();
        assert_eq!(m["status"], "MATCH");
        assert_eq!(m["within_tolerance"], true);

        let o = reconcile_diff(&d("100.00"), &d("105.50"), &d("0.01")).unwrap();
        assert_eq!(o["status"], "OVER");
        assert_eq!(o["within_tolerance"], false);

        let s = reconcile_diff(&d("100.00"), &d("95.00"), &d("0")).unwrap();
        assert_eq!(s["status"], "SHORT");
        assert!(reconcile_diff(&d("100"), &d("100"), &d("-0.01")).is_err());

        // Prorate days
        assert_eq!(prorate_days(&d("30000"), 10, 30, 0).unwrap().to_string_exact(), "10000");
        assert_eq!(prorate_days(&d("1000"), 10, 30, 2).unwrap().to_string_exact(), "333.33");
        assert_eq!(prorate_days(&d("1000"), 0, 30, 0).unwrap().to_string_exact(), "0");
        assert!(prorate_days(&d("1000"), -1, 30, 0).is_err());
        assert!(prorate_days(&d("1000"), 1, 0, 0).is_err());
        assert!(prorate_days(&d("1000"), 1, 30, 7).is_err());
    }

    #[test]
    fn test_allocate_exact_sum_invariant_stress() {
        let weights = vec![d("3"), d("7"), d("11"), d("13"), d("17")];
        for total_str in ["0", "1", "99.99", "123456.78", "-98765.43", "0.01"] {
            for scale in [0, 2, 4] {
                let total = d(total_str);
                let parts = allocate_exact(&total, &weights, scale).unwrap();
                let mut sum = BigDec::zero();
                for p in &parts {
                    sum = sum.add(p);
                }
                assert_eq!(sum, total.round_half_away(scale));
            }
        }
    }

    #[test]
    fn test_amortize_schedule_full_sum_invariant() {
        let principal = d("500000");
        let rate = d("0.036");
        let periods = 24;
        let scale = 0;
        let sum = amortize_summary(&principal, &rate, periods, scale).unwrap();
        let mut p_sum = BigDec::zero();
        let mut i_sum = BigDec::zero();
        let mut pay_sum = BigDec::zero();
        for k in 1..=periods {
            let row = amortize_period(&principal, &rate, periods, k, scale).unwrap();
            p_sum = p_sum.add(&d(&row["principal"].to_string()));
            i_sum = i_sum.add(&d(&row["interest"].to_string()));
            pay_sum = pay_sum.add(&d(&row["payment"].to_string()));
            if k == periods {
                assert_eq!(row["end_balance"].to_string(), "0");
            }
        }
        assert_eq!(p_sum, principal);
        assert_eq!(i_sum, d(&sum["total_interest"].to_string()));
        assert_eq!(pay_sum, d(&sum["total_payment"].to_string()));
    }

    #[test]
    fn test_tw_amount_upper_large_and_edges() {
        assert_eq!(tw_amount_upper(1).unwrap(), "壹元整");
        assert_eq!(tw_amount_upper(11).unwrap(), "壹拾壹元整");
        assert_eq!(tw_amount_upper(101).unwrap(), "壹佰零壹元整");
        assert_eq!(tw_amount_upper(1010).unwrap(), "壹仟零壹拾元整");
        assert_eq!(tw_amount_upper(9_999_999_999_999_999).unwrap(), "玖仟玖佰玖拾玖兆玖仟玖佰玖拾玖億玖仟玖佰玖拾玖萬玖仟玖佰玖拾玖元整");
        assert_eq!(tw_amount_upper(-9_999_999_999_999_999).unwrap(), "負玖仟玖佰玖拾玖兆玖仟玖佰玖拾玖億玖仟玖佰玖拾玖萬玖仟玖佰玖拾玖元整");
        assert!(tw_amount_upper(-10_000_000_000_000_000).is_err());
    }

    #[test]
    fn test_npv_zero_rate_and_negative_rate() {
        assert_eq!(npv(&d("0"), &[d("-100"), d("60"), d("60")]).unwrap().to_string_exact(), "20.000000");
        assert_eq!(npv(&d("-0.5"), &[d("-100"), d("50")]).unwrap().to_string_exact(), "0.000000");
    }

    #[test]
    fn test_cagr_fractional_years() {
        // 100 -> 200 in 2.5 years: 2^(1/2.5) - 1 = 2^0.4 - 1 = 0.3195079... -> 0.319508
        assert_eq!(cagr(&d("100"), &d("200"), &d("2.5")).unwrap().to_string_exact(), "0.319508");
        // Negative growth: 200 -> 100 in 1 year = -0.500000
        assert_eq!(cagr(&d("200"), &d("100"), &d("1")).unwrap().to_string_exact(), "-0.500000");
    }
}
