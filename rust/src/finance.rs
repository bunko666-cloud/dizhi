//! Pure financial & Taiwan accounting functions for dizhi (帝雉) 0.1.0.

use crate::decimal::{BigDec, BigUint, ParamError};
use serde_json::{json, Value};

const MAX_PERIODS: i32 = 12_000;
const MAX_TW_AMOUNT: i64 = 9_999_999_999_999_999;

fn dec_to_json(d: &BigDec) -> Value {
    let s = d.to_string_exact();
    serde_json::from_str::<Value>(&s).unwrap_or(Value::String(s))
}

fn dec_trimmed_to_json(d: &BigDec) -> Value {
    let s = d.to_string_trimmed();
    serde_json::from_str::<Value>(&s).unwrap_or(Value::String(s))
}

// =========================================================================
// Group A: Exact Commercial Allocation & Rounding (4)
// =========================================================================

pub fn allocate_exact(total: &BigDec, weights: &[BigDec], scale: i32) -> Result<Vec<BigDec>, ParamError> {
    if !(0..=6).contains(&scale) {
        return Err(ParamError(format!("scale must be between 0 and 6, got {scale}")));
    }
    if weights.is_empty() {
        return Err(ParamError("weights array must not be empty".to_string()));
    }
    let mut max_w_scale: usize = 0;
    for w in weights {
        if w.is_neg() {
            return Err(ParamError("weights must not contain negative values".to_string()));
        }
        if w.scale > max_w_scale {
            max_w_scale = w.scale;
        }
    }

    let scaled_weights: Vec<BigUint> = weights
        .iter()
        .map(|w| {
            if w.scale == max_w_scale {
                w.mag.clone()
            } else {
                w.mag.mul(&BigUint::pow10(max_w_scale - w.scale))
            }
        })
        .collect();

    let mut total_w = BigUint::zero();
    for sw in &scaled_weights {
        total_w = total_w.add(sw);
    }
    if total_w.is_zero() {
        return Err(ParamError("sum of weights must be greater than zero".to_string()));
    }

    let rounded_total = total.round_half_away(scale);
    let sign = rounded_total.is_neg();
    let total_units = rounded_total.mag;

    let n = weights.len();
    let mut quotes: Vec<BigUint> = Vec::with_capacity(n);
    let mut rems: Vec<(usize, BigUint)> = Vec::with_capacity(n);
    let mut sum_q = BigUint::zero();

    for (i, sw) in scaled_weights.iter().enumerate() {
        let num = total_units.mul(sw);
        let (q, r) = num.div_rem(&total_w);
        sum_q = sum_q.add(&q);
        quotes.push(q);
        rems.push((i, r));
    }

    let leftover_u64 = total_units.sub(&sum_q).to_u64().unwrap_or(0) as usize;
    rems.sort_by(|(i1, r1), (i2, r2)| r2.cmp(r1).then_with(|| i1.cmp(i2)));

    for &(idx, _) in rems.iter().take(leftover_u64) {
        quotes[idx] = quotes[idx].add_u32(1);
    }

    let sc = scale as usize;
    Ok(quotes
        .into_iter()
        .map(|q| BigDec::from_parts(sign, q, sc))
        .collect())
}

pub fn allocate_equal(total: &BigDec, parts: i32, scale: i32) -> Result<Vec<BigDec>, ParamError> {
    if parts < 1 {
        return Err(ParamError(format!("parts must be >= 1, got {parts}")));
    }
    if !(0..=6).contains(&scale) {
        return Err(ParamError(format!("scale must be between 0 and 6, got {scale}")));
    }
    let rounded_total = total.round_half_away(scale);
    let sign = rounded_total.is_neg();
    let total_units = rounded_total.mag;
    let p = parts as u32;
    let (base, rem) = total_units.div_rem_u32(p);
    let base_plus_one = base.add_u32(1);
    let sc = scale as usize;

    let mut out = Vec::with_capacity(parts as usize);
    for i in 0..p {
        let mag = if i < rem {
            base_plus_one.clone()
        } else {
            base.clone()
        };
        out.push(BigDec::from_parts(sign, mag, sc));
    }
    Ok(out)
}

pub fn round_half_even(val: &BigDec, scale: i32) -> Result<BigDec, ParamError> {
    if !(-6..=12).contains(&scale) {
        return Err(ParamError(format!("scale must be between -6 and 12, got {scale}")));
    }
    Ok(val.round_half_even(scale))
}

pub fn round_tw_tax(val: &BigDec) -> Result<i64, ParamError> {
    val.to_i64_exact()
}

// =========================================================================
// Group B: Taiwan VAT & Tiered Progressive Fees (4)
// =========================================================================

pub fn tw_vat_split(gross_amount: &BigDec, tax_rate: &BigDec) -> Result<Value, ParamError> {
    if tax_rate.is_neg() {
        return Err(ParamError("tax_rate must be >= 0".to_string()));
    }
    let gross = gross_amount.to_i64_exact()?;
    let denom = BigDec::one().add(tax_rate);
    let net_dec = BigDec::from_i64(gross).div_round_half_away(&denom, 0)?;
    let net = net_dec.to_i64_exact()?;
    let tax = gross
        .checked_sub(net)
        .ok_or_else(|| ParamError("integer overflow computing tax".to_string()))?;

    Ok(json!({
        "gross": gross,
        "net": net,
        "tax": tax,
        "rate": dec_trimmed_to_json(tax_rate),
    }))
}

pub fn tw_vat_add(net_amount: &BigDec, tax_rate: &BigDec) -> Result<Value, ParamError> {
    if tax_rate.is_neg() {
        return Err(ParamError("tax_rate must be >= 0".to_string()));
    }
    let net = net_amount.to_i64_exact()?;
    let tax = BigDec::from_i64(net).mul(tax_rate).to_i64_exact()?;
    let gross = net
        .checked_add(tax)
        .ok_or_else(|| ParamError("integer overflow computing gross".to_string()))?;

    Ok(json!({
        "gross": gross,
        "net": net,
        "tax": tax,
        "rate": dec_trimmed_to_json(tax_rate),
    }))
}

fn tiered_fee_exact(amount: &BigDec, brackets: &[BigDec], rates: &[BigDec]) -> Result<BigDec, ParamError> {
    if amount.is_neg() {
        return Err(ParamError("amount must be >= 0".to_string()));
    }
    if brackets.is_empty() {
        return Err(ParamError("brackets array must not be empty".to_string()));
    }
    if rates.len() != brackets.len() && rates.len() != brackets.len() + 1 {
        return Err(ParamError(format!(
            "rates length ({}) must equal brackets length ({}) or brackets length + 1",
            rates.len(),
            brackets.len()
        )));
    }
    for (i, b) in brackets.iter().enumerate() {
        if !b.is_pos() {
            return Err(ParamError("brackets must all be > 0".to_string()));
        }
        if i > 0 && *b <= brackets[i - 1] {
            return Err(ParamError("brackets must be strictly ascending".to_string()));
        }
    }
    for r in rates {
        if r.is_neg() {
            return Err(ParamError("rates must not contain negative values".to_string()));
        }
    }

    let mut fee = BigDec::zero();
    let mut prev = BigDec::zero();

    for (i, b) in brackets.iter().enumerate() {
        if *amount <= prev {
            break;
        }
        let upper = if amount < b { amount } else { b };
        let slice = upper.sub(&prev);
        fee = fee.add(&slice.mul(&rates[i]));
        prev = b.clone();
    }

    if rates.len() == brackets.len() + 1 && *amount > prev {
        let overflow_slice = amount.sub(&prev);
        fee = fee.add(&overflow_slice.mul(&rates[brackets.len()]));
    }

    Ok(fee)
}

pub fn tiered_fee(amount: &BigDec, brackets: &[BigDec], rates: &[BigDec]) -> Result<BigDec, ParamError> {
    let fee = tiered_fee_exact(amount, brackets, rates)?;
    Ok(fee.round_half_away(6))
}

pub fn effective_rate(amount: &BigDec, brackets: &[BigDec], rates: &[BigDec]) -> Result<BigDec, ParamError> {
    let fee = tiered_fee_exact(amount, brackets, rates)?;
    if amount.is_zero() {
        return Ok(BigDec::zero().round_half_away(6));
    }
    fee.div_round_half_away(amount, 6)
}

// =========================================================================
// Group C: Installment Amortization, NPV & CAGR (5)
// =========================================================================

fn validate_loan(principal: &BigDec, annual_rate: &BigDec, periods: i32, scale: i32) -> Result<(), ParamError> {
    if principal.is_neg() {
        return Err(ParamError("principal must be >= 0".to_string()));
    }
    if annual_rate.is_neg() {
        return Err(ParamError("annual_rate must be >= 0".to_string()));
    }
    if periods < 1 || periods > MAX_PERIODS {
        return Err(ParamError(format!(
            "periods must be between 1 and {MAX_PERIODS}, got {periods}"
        )));
    }
    if !(0..=6).contains(&scale) {
        return Err(ParamError(format!("scale must be between 0 and 6, got {scale}")));
    }
    Ok(())
}

pub fn pmt(principal: &BigDec, annual_rate: &BigDec, periods: i32, scale: i32) -> Result<BigDec, ParamError> {
    validate_loan(principal, annual_rate, periods, scale)?;
    if principal.is_zero() {
        return Ok(BigDec::zero().round_half_away(scale));
    }
    if annual_rate.is_zero() {
        return principal.div_round_half_away(&BigDec::from_i64(periods as i64), scale);
    }

    let twelve = BigDec::from_i64(12);
    let r = annual_rate.div_round_half_away(&twelve, 36)?;
    let one_plus_r = BigDec::one().add(&r);
    let factor = one_plus_r.pow_u32_prec(periods as u32, 36);
    let num = principal.mul(&r).mul(&factor);
    let den = factor.sub(&BigDec::one());
    num.div_round_half_away(&den, scale)
}

struct PeriodRow {
    period: i32,
    begin_balance: BigDec,
    payment: BigDec,
    principal: BigDec,
    interest: BigDec,
    end_balance: BigDec,
}

fn run_schedule(
    principal: &BigDec,
    annual_rate: &BigDec,
    periods: i32,
    scale: i32,
    stop_at: Option<i32>,
) -> Result<(BigDec, BigDec, BigDec, BigDec, Option<PeriodRow>), ParamError> {
    validate_loan(principal, annual_rate, periods, scale)?;
    let mut bal = principal.round_half_away(scale);
    let base_pmt = pmt(&bal, annual_rate, periods, scale)?;
    let twelve = BigDec::from_i64(12);

    let mut total_payment = BigDec::zero().round_half_away(scale);
    let mut total_interest = BigDec::zero().round_half_away(scale);
    let mut last_payment = BigDec::zero().round_half_away(scale);
    let mut target_row = None;

    for k in 1..=periods {
        let begin_bal = bal.clone();
        let interest = if annual_rate.is_zero() || bal.is_zero() {
            BigDec::zero().round_half_away(scale)
        } else {
            bal.mul(annual_rate).div_round_half_away(&twelve, scale)?
        };

        let (prin, payment) = if k < periods {
            let mut p = base_pmt.sub(&interest);
            if p.is_neg() {
                p = BigDec::zero().round_half_away(scale);
            }
            if p > bal {
                p = bal.clone();
            }
            let pay = p.add(&interest).round_half_away(scale);
            (p.round_half_away(scale), pay)
        } else {
            let p = bal.clone();
            let pay = p.add(&interest).round_half_away(scale);
            (p, pay)
        };

        bal = bal.sub(&prin).round_half_away(scale);
        total_payment = total_payment.add(&payment).round_half_away(scale);
        total_interest = total_interest.add(&interest).round_half_away(scale);
        last_payment = payment.clone();

        if stop_at == Some(k) {
            target_row = Some(PeriodRow {
                period: k,
                begin_balance: begin_bal,
                payment,
                principal: prin,
                interest,
                end_balance: bal.clone(),
            });
            break;
        }
    }

    Ok((base_pmt, total_payment, total_interest, last_payment, target_row))
}

pub fn amortize_summary(
    principal: &BigDec,
    annual_rate: &BigDec,
    periods: i32,
    scale: i32,
) -> Result<Value, ParamError> {
    let (base_pmt, total_payment, total_interest, last_payment, _) =
        run_schedule(principal, annual_rate, periods, scale, None)?;

    Ok(json!({
        "pmt": dec_to_json(&base_pmt),
        "total_payment": dec_to_json(&total_payment),
        "total_interest": dec_to_json(&total_interest),
        "last_payment": dec_to_json(&last_payment),
        "periods": periods,
    }))
}

pub fn amortize_period(
    principal: &BigDec,
    annual_rate: &BigDec,
    periods: i32,
    target_period: i32,
    scale: i32,
) -> Result<Value, ParamError> {
    validate_loan(principal, annual_rate, periods, scale)?;
    if target_period < 1 || target_period > periods {
        return Err(ParamError(format!(
            "target_period must be between 1 and {periods}, got {target_period}"
        )));
    }
    let (_, _, _, _, row_opt) = run_schedule(principal, annual_rate, periods, scale, Some(target_period))?;
    let row = row_opt.expect("target_period is within 1..=periods");

    Ok(json!({
        "period": row.period,
        "begin_balance": dec_to_json(&row.begin_balance),
        "payment": dec_to_json(&row.payment),
        "principal": dec_to_json(&row.principal),
        "interest": dec_to_json(&row.interest),
        "end_balance": dec_to_json(&row.end_balance),
    }))
}

pub fn npv(rate: &BigDec, cashflows: &[BigDec]) -> Result<BigDec, ParamError> {
    let neg_one = BigDec::from_i64(-1);
    if *rate <= neg_one {
        return Err(ParamError("rate must be > -1".to_string()));
    }
    if cashflows.is_empty() {
        return Err(ParamError("cashflows array must not be empty".to_string()));
    }

    let one_plus_r = BigDec::one().add(rate);
    let mut sum = BigDec::zero();
    let mut denom = BigDec::one();

    for (t, cf) in cashflows.iter().enumerate() {
        if t == 0 {
            sum = sum.add(cf);
        } else {
            denom = denom.mul(&one_plus_r).round_half_away(36);
            let pv = cf.div_round_half_away(&denom, 36)?;
            sum = sum.add(&pv);
        }
    }

    Ok(sum.round_half_away(6))
}

pub fn cagr(begin_val: &BigDec, end_val: &BigDec, years: &BigDec) -> Result<BigDec, ParamError> {
    if !begin_val.is_pos() {
        return Err(ParamError("begin_val must be > 0".to_string()));
    }
    if !end_val.is_pos() {
        return Err(ParamError("end_val must be > 0".to_string()));
    }
    if !years.is_pos() {
        return Err(ParamError("years must be > 0".to_string()));
    }
    if begin_val == end_val {
        return Ok(BigDec::zero().round_half_away(6));
    }

    let ratio = end_val.div_round_half_away(begin_val, 18)?.to_f64()?;
    let y = years.to_f64()?;
    let val = ratio.powf(1.0 / y) - 1.0;
    if !val.is_finite() {
        return Err(ParamError("cagr result is not finite".to_string()));
    }
    let formatted = format!("{val:.15}");
    let dec = BigDec::parse(&formatted)?;
    Ok(dec.round_half_away(6))
}

// =========================================================================
// Group D: Taiwan Uppercase Currency, Reconciliation & Day Proration (3)
// =========================================================================

pub fn tw_amount_upper(amount: i64) -> Result<String, ParamError> {
    if !(-MAX_TW_AMOUNT..=MAX_TW_AMOUNT).contains(&amount) {
        return Err(ParamError(format!(
            "amount must be between -{MAX_TW_AMOUNT} and {MAX_TW_AMOUNT}, got {amount}"
        )));
    }
    if amount == 0 {
        return Ok("零元整".to_string());
    }

    const DIGITS: [char; 10] = ['零', '壹', '貳', '參', '肆', '伍', '陸', '柒', '捌', '玖'];
    const SMALL_UNITS: [&str; 4] = ["仟", "佰", "拾", ""];
    const BIG_UNITS: [&str; 4] = ["", "萬", "億", "兆"];

    let mut out = String::new();
    if amount < 0 {
        out.push('負');
    }

    let mut n = amount.unsigned_abs();
    let mut sections = [0u16; 4];
    for s in &mut sections {
        *s = (n % 10_000) as u16;
        n /= 10_000;
    }

    let mut emitted_any = false;
    let mut prev_section_zero = false;

    for idx in (0..4).rev() {
        let sec = sections[idx];
        if sec == 0 {
            if emitted_any {
                prev_section_zero = true;
            }
            continue;
        }

        if emitted_any && (prev_section_zero || sec < 1000) {
            out.push('零');
        }

        let d = [
            (sec / 1000) as usize,
            ((sec / 100) % 10) as usize,
            ((sec / 10) % 10) as usize,
            (sec % 10) as usize,
        ];

        let mut sec_started = false;
        let mut internal_zero = false;
        for pos in 0..4 {
            let dig = d[pos];
            if dig == 0 {
                if sec_started {
                    internal_zero = true;
                }
            } else {
                if internal_zero {
                    out.push('零');
                    internal_zero = false;
                }
                out.push(DIGITS[dig]);
                out.push_str(SMALL_UNITS[pos]);
                sec_started = true;
            }
        }

        out.push_str(BIG_UNITS[idx]);
        emitted_any = true;
        prev_section_zero = false;
    }

    out.push_str("元整");
    Ok(out)
}

pub fn reconcile_diff(expected: &BigDec, actual: &BigDec, tolerance: &BigDec) -> Result<Value, ParamError> {
    if tolerance.is_neg() {
        return Err(ParamError("tolerance must be >= 0".to_string()));
    }
    let diff = actual.sub(expected);
    let abs_diff = diff.abs();
    let within_tolerance = abs_diff <= *tolerance;
    let status = if within_tolerance {
        "MATCH"
    } else if diff.is_pos() {
        "OVER"
    } else {
        "SHORT"
    };

    Ok(json!({
        "expected": dec_to_json(expected),
        "actual": dec_to_json(actual),
        "diff": dec_to_json(&diff),
        "abs_diff": dec_to_json(&abs_diff),
        "within_tolerance": within_tolerance,
        "status": status,
    }))
}

pub fn prorate_days(amount: &BigDec, used_days: i32, total_days: i32, scale: i32) -> Result<BigDec, ParamError> {
    if used_days < 0 {
        return Err(ParamError(format!("used_days must be >= 0, got {used_days}")));
    }
    if total_days < 1 {
        return Err(ParamError(format!("total_days must be >= 1, got {total_days}")));
    }
    if !(0..=6).contains(&scale) {
        return Err(ParamError(format!("scale must be between 0 and 6, got {scale}")));
    }
    let num = amount.mul(&BigDec::from_i64(used_days as i64));
    num.div_round_half_away(&BigDec::from_i64(total_days as i64), scale)
}

// =========================================================================
// Group E (0.2.0): IRR, XIRR, MIRR
// =========================================================================

const RATE_SCALE: i32 = 8;
const MAX_CASHFLOWS: usize = 10_000;

fn cf_to_f64(cashflows: &[BigDec], name: &str) -> Result<Vec<f64>, ParamError> {
    if cashflows.len() < 2 {
        return Err(ParamError(format!("{name} must contain at least 2 cash flows")));
    }
    if cashflows.len() > MAX_CASHFLOWS {
        return Err(ParamError(format!(
            "{name} must contain at most {MAX_CASHFLOWS} cash flows"
        )));
    }
    let mut out = Vec::with_capacity(cashflows.len());
    let mut pos = false;
    let mut neg = false;
    for cf in cashflows {
        let v = cf.to_f64()?;
        if !v.is_finite() {
            return Err(ParamError(format!("{name} must contain only finite values")));
        }
        if v > 0.0 {
            pos = true;
        }
        if v < 0.0 {
            neg = true;
        }
        out.push(v);
    }
    if !pos || !neg {
        return Err(ParamError(format!(
            "{name} must contain at least one positive and one negative cash flow"
        )));
    }
    Ok(out)
}

fn rate_from_f64(v: f64) -> Result<BigDec, ParamError> {
    if !v.is_finite() {
        return Err(ParamError("rate result is not finite".to_string()));
    }
    let formatted = format!("{v:.15}");
    let dec = BigDec::parse(&formatted)?;
    Ok(dec.round_half_away(RATE_SCALE))
}

fn xnpv(rate: f64, cfs: &[f64], years: &[f64]) -> f64 {
    let mut s = 0.0;
    for (cf, t) in cfs.iter().zip(years.iter()) {
        s += cf / (1.0 + rate).powf(*t);
    }
    s
}

fn dxnpv(rate: f64, cfs: &[f64], years: &[f64]) -> f64 {
    let mut s = 0.0;
    for (cf, t) in cfs.iter().zip(years.iter()) {
        if *t != 0.0 {
            s += -t * cf / (1.0 + rate).powf(*t + 1.0);
        }
    }
    s
}

/// Solve sum cf_i / (1+r)^t_i = 0 for r > -1.
fn solve_rate(cfs: &[f64], years: &[f64], guess: f64, label: &str) -> Result<f64, ParamError> {
    if guess <= -1.0 || !guess.is_finite() {
        return Err(ParamError("guess must be a finite rate > -1".to_string()));
    }
    let mut r = guess;
    for _ in 0..100 {
        let f = xnpv(r, cfs, years);
        let d = dxnpv(r, cfs, years);
        if !f.is_finite() || !d.is_finite() || d == 0.0 {
            break;
        }
        let next = r - f / d;
        if !next.is_finite() || next <= -1.0 {
            break;
        }
        if (next - r).abs() <= 1e-12 * (1.0 + next.abs()) {
            return Ok(next);
        }
        r = next;
    }

    // Bisection fallback: scan for a sign change on (-1, hi].
    let mut brackets: Vec<(f64, f64)> = Vec::new();
    let mut prev_r = -0.999999;
    let mut prev_f = xnpv(prev_r, cfs, years);
    let mut step = 0.01;
    let mut cur = prev_r;
    while cur < 1.0e6 {
        cur += step;
        if cur > 10.0 {
            step = (step * 1.5).min(1000.0);
        }
        let f = xnpv(cur, cfs, years);
        if prev_f.is_finite() && f.is_finite() && prev_f == 0.0 {
            return Ok(prev_r);
        }
        if prev_f.is_finite() && f.is_finite() && prev_f.signum() != f.signum() {
            brackets.push((prev_r, cur));
        }
        prev_r = cur;
        prev_f = f;
    }
    if brackets.is_empty() {
        return Err(ParamError(format!("{label} did not converge to a rate > -1")));
    }
    // Prefer the bracket closest to the guess.
    brackets.sort_by(|a, b| {
        let da = ((a.0 + a.1) / 2.0 - guess).abs();
        let db = ((b.0 + b.1) / 2.0 - guess).abs();
        da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
    });
    let (mut lo, mut hi) = brackets[0];
    let mut flo = xnpv(lo, cfs, years);
    for _ in 0..200 {
        let mid = (lo + hi) / 2.0;
        let fm = xnpv(mid, cfs, years);
        if fm == 0.0 || (hi - lo).abs() <= 1e-14 * (1.0 + mid.abs()) {
            return Ok(mid);
        }
        if flo.signum() == fm.signum() {
            lo = mid;
            flo = fm;
        } else {
            hi = mid;
        }
    }
    Ok((lo + hi) / 2.0)
}

/// Periodic internal rate of return. cashflows[0] is period 0.
pub fn irr(cashflows: &[BigDec], guess: &BigDec) -> Result<BigDec, ParamError> {
    let cfs = cf_to_f64(cashflows, "cashflows")?;
    let years: Vec<f64> = (0..cfs.len()).map(|t| t as f64).collect();
    let g = guess.to_f64()?;
    let r = solve_rate(&cfs, &years, g, "irr")?;
    rate_from_f64(r)
}

/// Irregular-date internal rate of return, actual/365 day count from the earliest date.
/// dates need not be sorted; the earliest date is the valuation date.
pub fn xirr(cashflows: &[BigDec], day_offsets: &[i32], guess: &BigDec) -> Result<BigDec, ParamError> {
    if cashflows.len() != day_offsets.len() {
        return Err(ParamError(format!(
            "cashflows and dates must have the same length, got {} and {}",
            cashflows.len(),
            day_offsets.len()
        )));
    }
    let cfs = cf_to_f64(cashflows, "cashflows")?;
    let min_day = *day_offsets.iter().min().unwrap();
    let years: Vec<f64> = day_offsets
        .iter()
        .map(|d| (*d - min_day) as f64 / 365.0)
        .collect();
    let g = guess.to_f64()?;
    let r = solve_rate(&cfs, &years, g, "xirr")?;
    rate_from_f64(r)
}

/// Modified internal rate of return.
/// Negative flows are discounted to period 0 at finance_rate;
/// positive flows are compounded to the final period at reinvest_rate.
pub fn mirr(
    cashflows: &[BigDec],
    finance_rate: &BigDec,
    reinvest_rate: &BigDec,
) -> Result<BigDec, ParamError> {
    let cfs = cf_to_f64(cashflows, "cashflows")?;
    let fr = finance_rate.to_f64()?;
    let rr = reinvest_rate.to_f64()?;
    if !fr.is_finite() || fr <= -1.0 {
        return Err(ParamError("finance_rate must be a finite rate > -1".to_string()));
    }
    if !rr.is_finite() || rr <= -1.0 {
        return Err(ParamError("reinvest_rate must be a finite rate > -1".to_string()));
    }
    let n = cfs.len();
    let last = (n - 1) as f64;
    let mut pv_neg = 0.0;
    let mut fv_pos = 0.0;
    for (t, cf) in cfs.iter().enumerate() {
        if *cf < 0.0 {
            pv_neg += cf / (1.0 + fr).powi(t as i32);
        } else if *cf > 0.0 {
            fv_pos += cf * (1.0 + rr).powf(last - t as f64);
        }
    }
    if pv_neg == 0.0 || fv_pos == 0.0 {
        return Err(ParamError(
            "mirr requires both negative and positive cash flows".to_string(),
        ));
    }
    let ratio = fv_pos / -pv_neg;
    if ratio <= 0.0 || !ratio.is_finite() {
        return Err(ParamError("mirr result is not finite".to_string()));
    }
    let val = ratio.powf(1.0 / last) - 1.0;
    rate_from_f64(val)
}
