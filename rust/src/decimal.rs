//! Exact arbitrary-precision decimal arithmetic (base 2^32 BigUint + BigDec)
//! Zero external dependencies, zero f64 drift for financial calculations.

use std::cmp::Ordering;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamError(pub String);

impl fmt::Display for ParamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Arbitrary-precision unsigned integer stored in little-endian base 2^32 limbs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BigUint {
    limbs: Vec<u32>,
}

impl BigUint {
    pub fn zero() -> Self {
        Self { limbs: Vec::new() }
    }

    pub fn one() -> Self {
        Self { limbs: vec![1] }
    }

    pub fn from_u64(mut v: u64) -> Self {
        let mut limbs = Vec::new();
        while v > 0 {
            limbs.push((v & 0xFFFF_FFFF) as u32);
            v >>= 32;
        }
        Self { limbs }
    }

    fn trim(&mut self) {
        while matches!(self.limbs.last(), Some(&0)) {
            self.limbs.pop();
        }
    }

    pub fn is_zero(&self) -> bool {
        self.limbs.is_empty()
    }

    pub fn is_odd(&self) -> bool {
        self.limbs.first().map_or(false, |&x| (x & 1) == 1)
    }

    pub fn bit_len(&self) -> usize {
        match self.limbs.last() {
            None => 0,
            Some(&top) => (self.limbs.len() - 1) * 32 + (32 - top.leading_zeros() as usize),
        }
    }

    fn get_bit(&self, idx: usize) -> bool {
        let limb = idx / 32;
        let bit = idx % 32;
        if limb >= self.limbs.len() {
            false
        } else {
            ((self.limbs[limb] >> bit) & 1) == 1
        }
    }

    fn set_bit(&mut self, idx: usize) {
        let limb = idx / 32;
        let bit = idx % 32;
        if limb >= self.limbs.len() {
            self.limbs.resize(limb + 1, 0);
        }
        self.limbs[limb] |= 1u32 << bit;
    }

    fn shl1_in_place(&mut self) {
        let mut carry = 0u32;
        for x in &mut self.limbs {
            let next = *x >> 31;
            *x = (*x << 1) | carry;
            carry = next;
        }
        if carry != 0 {
            self.limbs.push(carry);
        }
    }

    pub fn add(&self, other: &Self) -> Self {
        let n = self.limbs.len().max(other.limbs.len());
        let mut out = Vec::with_capacity(n + 1);
        let mut carry: u64 = 0;
        for i in 0..n {
            let a = *self.limbs.get(i).unwrap_or(&0) as u64;
            let b = *other.limbs.get(i).unwrap_or(&0) as u64;
            let sum = a + b + carry;
            out.push((sum & 0xFFFF_FFFF) as u32);
            carry = sum >> 32;
        }
        if carry != 0 {
            out.push(carry as u32);
        }
        let mut r = Self { limbs: out };
        r.trim();
        r
    }

    pub fn add_u32(&self, v: u32) -> Self {
        if v == 0 {
            return self.clone();
        }
        let mut out = self.limbs.clone();
        let mut carry = v as u64;
        for x in &mut out {
            let sum = (*x as u64) + carry;
            *x = (sum & 0xFFFF_FFFF) as u32;
            carry = sum >> 32;
            if carry == 0 {
                break;
            }
        }
        if carry != 0 {
            out.push(carry as u32);
        }
        Self { limbs: out }
    }

    /// Assumes self >= other.
    pub fn sub(&self, other: &Self) -> Self {
        debug_assert!(self >= other);
        let mut out = Vec::with_capacity(self.limbs.len());
        let mut borrow: i64 = 0;
        for i in 0..self.limbs.len() {
            let a = self.limbs[i] as i64;
            let b = *other.limbs.get(i).unwrap_or(&0) as i64;
            let mut diff = a - b - borrow;
            if diff < 0 {
                diff += 1i64 << 32;
                borrow = 1;
            } else {
                borrow = 0;
            }
            out.push(diff as u32);
        }
        let mut r = Self { limbs: out };
        r.trim();
        r
    }

    pub fn mul_u32(&self, m: u32) -> Self {
        if m == 0 || self.is_zero() {
            return Self::zero();
        }
        if m == 1 {
            return self.clone();
        }
        let mut out = Vec::with_capacity(self.limbs.len() + 1);
        let mut carry: u64 = 0;
        for &x in &self.limbs {
            let prod = (x as u64) * (m as u64) + carry;
            out.push((prod & 0xFFFF_FFFF) as u32);
            carry = prod >> 32;
        }
        if carry != 0 {
            out.push(carry as u32);
        }
        Self { limbs: out }
    }

    pub fn mul(&self, other: &Self) -> Self {
        if self.is_zero() || other.is_zero() {
            return Self::zero();
        }
        let mut out = vec![0u32; self.limbs.len() + other.limbs.len()];
        for (i, &a) in self.limbs.iter().enumerate() {
            let mut carry: u64 = 0;
            for (j, &b) in other.limbs.iter().enumerate() {
                let prod = (a as u64) * (b as u64) + (out[i + j] as u64) + carry;
                out[i + j] = (prod & 0xFFFF_FFFF) as u32;
                carry = prod >> 32;
            }
            out[i + other.limbs.len()] = carry as u32;
        }
        let mut r = Self { limbs: out };
        r.trim();
        r
    }

    pub fn div_rem_u32(&self, d: u32) -> (Self, u32) {
        assert!(d != 0, "division by zero");
        if self.is_zero() {
            return (Self::zero(), 0);
        }
        let mut q = vec![0u32; self.limbs.len()];
        let mut rem: u64 = 0;
        for i in (0..self.limbs.len()).rev() {
            let cur = (rem << 32) | (self.limbs[i] as u64);
            q[i] = (cur / (d as u64)) as u32;
            rem = cur % (d as u64);
        }
        let mut qr = Self { limbs: q };
        qr.trim();
        (qr, rem as u32)
    }

    pub fn div_rem(&self, d: &Self) -> (Self, Self) {
        assert!(!d.is_zero(), "division by zero");
        match self.cmp(d) {
            Ordering::Less => return (Self::zero(), self.clone()),
            Ordering::Equal => return (Self::one(), Self::zero()),
            Ordering::Greater => {}
        }
        if d.limbs.len() == 1 {
            let (q, r) = self.div_rem_u32(d.limbs[0]);
            return (q, Self::from_u64(r as u64));
        }
        let mut q = Self::zero();
        let mut r = Self::zero();
        let bits = self.bit_len();
        for i in (0..bits).rev() {
            r.shl1_in_place();
            if self.get_bit(i) {
                if r.limbs.is_empty() {
                    r.limbs.push(1);
                } else {
                    r.limbs[0] |= 1;
                }
            }
            if r >= *d {
                r = r.sub(d);
                q.set_bit(i);
            }
        }
        q.trim();
        r.trim();
        (q, r)
    }

    pub fn pow10(mut n: usize) -> Self {
        let mut res = Self::one();
        let mut base = Self::from_u64(10);
        while n > 0 {
            if n & 1 == 1 {
                res = res.mul(&base);
            }
            n >>= 1;
            if n > 0 {
                base = base.mul(&base);
            }
        }
        res
    }

    pub fn from_dec_digits(s: &str) -> Result<Self, ParamError> {
        let bytes = s.as_bytes();
        let mut acc = Self::zero();
        let mut i = 0;
        while i < bytes.len() {
            let end = (i + 9).min(bytes.len());
            let chunk_len = end - i;
            let mut val: u32 = 0;
            for &b in &bytes[i..end] {
                if !b.is_ascii_digit() {
                    return Err(ParamError(format!("invalid numeric digit in '{s}'")));
                }
                val = val * 10 + (b - b'0') as u32;
            }
            let mult: u32 = 10u32.pow(chunk_len as u32);
            acc = acc.mul_u32(mult).add_u32(val);
            i = end;
        }
        Ok(acc)
    }

    pub fn to_dec_string(&self) -> String {
        if self.is_zero() {
            return "0".to_string();
        }
        let mut cur = self.clone();
        let mut chunks = Vec::new();
        while !cur.is_zero() {
            let (q, r) = cur.div_rem_u32(1_000_000_000);
            chunks.push(r);
            cur = q;
        }
        let mut out = String::with_capacity(chunks.len() * 9);
        if let Some(&top) = chunks.last() {
            out.push_str(&top.to_string());
        }
        for &c in chunks[..chunks.len() - 1].iter().rev() {
            out.push_str(&format!("{c:09}"));
        }
        out
    }

    pub fn to_u64(&self) -> Option<u64> {
        match self.limbs.len() {
            0 => Some(0),
            1 => Some(self.limbs[0] as u64),
            2 => Some((self.limbs[0] as u64) | ((self.limbs[1] as u64) << 32)),
            _ => None,
        }
    }
}

impl Ord for BigUint {
    fn cmp(&self, other: &Self) -> Ordering {
        match self.limbs.len().cmp(&other.limbs.len()) {
            Ordering::Equal => {
                for i in (0..self.limbs.len()).rev() {
                    let c = self.limbs[i].cmp(&other.limbs[i]);
                    if c != Ordering::Equal {
                        return c;
                    }
                }
                Ordering::Equal
            }
            ord => ord,
        }
    }
}

impl PartialOrd for BigUint {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Exact signed decimal number: (-1)^neg * mag * 10^(-scale).
#[derive(Debug, Clone)]
pub struct BigDec {
    pub neg: bool,
    pub mag: BigUint,
    pub scale: usize,
}

impl BigDec {
    pub fn zero() -> Self {
        Self {
            neg: false,
            mag: BigUint::zero(),
            scale: 0,
        }
    }

    pub fn one() -> Self {
        Self {
            neg: false,
            mag: BigUint::one(),
            scale: 0,
        }
    }

    pub fn from_i64(v: i64) -> Self {
        Self {
            neg: v < 0,
            mag: BigUint::from_u64(v.unsigned_abs()),
            scale: 0,
        }
    }

    pub fn from_parts(neg: bool, mag: BigUint, scale: usize) -> Self {
        if mag.is_zero() {
            Self {
                neg: false,
                mag,
                scale,
            }
        } else {
            Self { neg, mag, scale }
        }
    }

    pub fn is_zero(&self) -> bool {
        self.mag.is_zero()
    }

    pub fn is_neg(&self) -> bool {
        self.neg && !self.mag.is_zero()
    }

    pub fn is_pos(&self) -> bool {
        !self.neg && !self.mag.is_zero()
    }

    pub fn negate(&self) -> Self {
        if self.is_zero() {
            Self::from_parts(false, BigUint::zero(), self.scale)
        } else {
            Self::from_parts(!self.neg, self.mag.clone(), self.scale)
        }
    }

    pub fn abs(&self) -> Self {
        Self::from_parts(false, self.mag.clone(), self.scale)
    }

    pub fn parse(raw: &str) -> Result<Self, ParamError> {
        let s = raw.trim();
        if s.is_empty() {
            return Err(ParamError("empty numeric value".to_string()));
        }
        let lower = s.to_ascii_lowercase();
        if lower == "nan" || lower == "infinity" || lower == "-infinity" || lower == "+infinity" || lower == "inf" || lower == "-inf" {
            return Err(ParamError(format!("non-finite numeric value '{s}' is not allowed")));
        }

        let (neg, rest) = if let Some(r) = s.strip_prefix('-') {
            (true, r)
        } else if let Some(r) = s.strip_prefix('+') {
            (false, r)
        } else {
            (false, s)
        };

        // Handle optional scientific notation e/E
        let (mant_str, exp_val): (&str, i32) = match rest.find(|c| c == 'e' || c == 'E') {
            Some(pos) => {
                let e: i32 = rest[pos + 1..]
                    .parse()
                    .map_err(|_| ParamError(format!("invalid exponent in '{s}'")))?;
                if e.abs() > 10000 {
                    return Err(ParamError(format!("numeric exponent out of range in '{s}'")));
                }
                (&rest[..pos], e)
            }
            None => (rest, 0),
        };

        let (int_part, frac_part) = match mant_str.split_once('.') {
            Some((a, b)) => (a, b),
            None => (mant_str, ""),
        };

        if int_part.is_empty() && frac_part.is_empty() {
            return Err(ParamError(format!("invalid numeric '{s}'")));
        }

        let mut digits = String::with_capacity(int_part.len() + frac_part.len());
        digits.push_str(int_part);
        digits.push_str(frac_part);

        let mut mag = BigUint::from_dec_digits(&digits)?;
        let net_scale = (frac_part.len() as i32) - exp_val;
        let scale = if net_scale >= 0 {
            net_scale as usize
        } else {
            mag = mag.mul(&BigUint::pow10((-net_scale) as usize));
            0
        };

        Ok(Self::from_parts(neg, mag, scale))
    }

    fn align(a: &Self, b: &Self) -> (BigUint, BigUint, usize) {
        if a.scale == b.scale {
            (a.mag.clone(), b.mag.clone(), a.scale)
        } else if a.scale < b.scale {
            (a.mag.mul(&BigUint::pow10(b.scale - a.scale)), b.mag.clone(), b.scale)
        } else {
            (a.mag.clone(), b.mag.mul(&BigUint::pow10(a.scale - b.scale)), a.scale)
        }
    }

    pub fn add(&self, other: &Self) -> Self {
        let (ma, mb, sc) = Self::align(self, other);
        if self.neg == other.neg {
            Self::from_parts(self.neg, ma.add(&mb), sc)
        } else {
            match ma.cmp(&mb) {
                Ordering::Greater => Self::from_parts(self.neg, ma.sub(&mb), sc),
                Ordering::Less => Self::from_parts(other.neg, mb.sub(&ma), sc),
                Ordering::Equal => Self::from_parts(false, BigUint::zero(), sc),
            }
        }
    }

    pub fn sub(&self, other: &Self) -> Self {
        self.add(&other.negate())
    }

    pub fn mul(&self, other: &Self) -> Self {
        let mag = self.mag.mul(&other.mag);
        let neg = self.neg ^ other.neg;
        Self::from_parts(neg, mag, self.scale + other.scale)
    }

    /// Round exact rational (neg, num / den) to target_scale using half-away-from-zero or half-even.
    pub fn div_round(
        neg: bool,
        num: &BigUint,
        den: &BigUint,
        target_scale: i32,
        half_even: bool,
    ) -> Self {
        assert!(!den.is_zero(), "division by zero");
        if num.is_zero() {
            return Self::from_parts(false, BigUint::zero(), target_scale.max(0) as usize);
        }

        let (scaled_num, scaled_den) = if target_scale >= 0 {
            (num.mul(&BigUint::pow10(target_scale as usize)), den.clone())
        } else {
            (num.clone(), den.mul(&BigUint::pow10((-target_scale) as usize)))
        };

        let (mut q, r) = scaled_num.div_rem(&scaled_den);
        let twice_r = r.mul_u32(2);
        let round_up = match twice_r.cmp(&scaled_den) {
            Ordering::Greater => true,
            Ordering::Less => false,
            Ordering::Equal => {
                if half_even {
                    q.is_odd()
                } else {
                    true
                }
            }
        };
        if round_up {
            q = q.add_u32(1);
        }

        if target_scale >= 0 {
            Self::from_parts(neg, q, target_scale as usize)
        } else {
            let expanded = q.mul(&BigUint::pow10((-target_scale) as usize));
            Self::from_parts(neg, expanded, 0)
        }
    }

    pub fn round_half_away(&self, target_scale: i32) -> Self {
        let den = BigUint::pow10(self.scale);
        Self::div_round(self.neg, &self.mag, &den, target_scale, false)
    }

    pub fn round_half_even(&self, target_scale: i32) -> Self {
        let den = BigUint::pow10(self.scale);
        Self::div_round(self.neg, &self.mag, &den, target_scale, true)
    }

    /// Exact division of two BigDec values rounded half-away-from-zero to target_scale.
    pub fn div_round_half_away(&self, other: &Self, target_scale: i32) -> Result<Self, ParamError> {
        if other.is_zero() {
            return Err(ParamError("division by zero".to_string()));
        }
        let neg = self.neg ^ other.neg;
        // (self.mag / 10^self.scale) / (other.mag / 10^other.scale)
        // = (self.mag * 10^other.scale) / (other.mag * 10^self.scale)
        let (num, den) = if other.scale >= self.scale {
            (
                self.mag.mul(&BigUint::pow10(other.scale - self.scale)),
                other.mag.clone(),
            )
        } else {
            (
                self.mag.clone(),
                other.mag.mul(&BigUint::pow10(self.scale - other.scale)),
            )
        };
        Ok(Self::div_round(neg, &num, &den, target_scale, false))
    }

    /// Binary exponentiation for non-negative integer exponent, keeping `prec` fractional digits.
    pub fn pow_u32_prec(&self, mut exp: u32, prec: usize) -> Self {
        let mut res = Self::one();
        let mut base = self.round_half_away(prec as i32);
        while exp > 0 {
            if exp & 1 == 1 {
                res = res.mul(&base).round_half_away(prec as i32);
            }
            exp >>= 1;
            if exp > 0 {
                base = base.mul(&base).round_half_away(prec as i32);
            }
        }
        res
    }

    /// Format with exact `self.scale` fractional digits.
    pub fn to_string_exact(&self) -> String {
        let mut digits = self.mag.to_dec_string();
        let sign = if self.is_neg() { "-" } else { "" };
        if self.scale == 0 {
            return format!("{sign}{digits}");
        }
        if digits.len() <= self.scale {
            let zeros = "0".repeat(self.scale - digits.len() + 1);
            digits = format!("{zeros}{digits}");
        }
        let split = digits.len() - self.scale;
        format!("{sign}{}.{}", &digits[..split], &digits[split..])
    }

    /// Format trimming trailing fractional zeros (e.g. 0.0500 -> 0.05, 5.00 -> 5).
    pub fn to_string_trimmed(&self) -> String {
        let s = self.to_string_exact();
        if let Some(dot) = s.find('.') {
            let trimmed = s.trim_end_matches('0');
            if trimmed.len() == dot + 1 {
                trimmed[..dot].to_string()
            } else {
                trimmed.to_string()
            }
        } else {
            s
        }
    }

    pub fn to_i64_exact(&self) -> Result<i64, ParamError> {
        let rounded = self.round_half_away(0);
        let u = rounded
            .mag
            .to_u64()
            .ok_or_else(|| ParamError("integer overflow (exceeds bigint range)".to_string()))?;
        if rounded.is_neg() {
            if u == (i64::MAX as u64) + 1 {
                Ok(i64::MIN)
            } else if u <= i64::MAX as u64 {
                Ok(-(u as i64))
            } else {
                Err(ParamError("integer overflow (exceeds bigint range)".to_string()))
            }
        } else if u <= i64::MAX as u64 {
            Ok(u as i64)
        } else {
            Err(ParamError("integer overflow (exceeds bigint range)".to_string()))
        }
    }

    pub fn to_f64(&self) -> Result<f64, ParamError> {
        let s = self.to_string_exact();
        let v: f64 = s
            .parse()
            .map_err(|_| ParamError(format!("cannot convert '{s}' to f64")))?;
        if !v.is_finite() {
            return Err(ParamError("numeric value overflows floating point".to_string()));
        }
        Ok(v)
    }
}

impl PartialEq for BigDec {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for BigDec {}

impl Ord for BigDec {
    fn cmp(&self, other: &Self) -> Ordering {
        if self.is_zero() && other.is_zero() {
            return Ordering::Equal;
        }
        match (self.is_neg(), other.is_neg()) {
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            (false, false) => {
                let (ma, mb, _) = Self::align(self, other);
                ma.cmp(&mb)
            }
            (true, true) => {
                let (ma, mb, _) = Self::align(self, other);
                mb.cmp(&ma)
            }
        }
    }
}

impl PartialOrd for BigDec {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
