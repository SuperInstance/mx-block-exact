//! CertiSum-style exactness bound, re-derived from arXiv:2611.21584.
//!
//! For a nonzero row the paper sets `lambda_x` to half the smallest MX scale
//! among blocks that contain a nonzero value, writes `x_k = lambda_x * a_k`
//! with `a_k` an integer, and bounds `T = sum |a_k b_k|` by the row
//! statistics `L`, `M`, and `Q`. The sufficient condition is
//! `T <= T-bar < 2^24` together with the exponent guards
//! `2^-126 <= lambda <= 2^103`.
//!
//! This crate evaluates those statistics in integers. The Cauchy-Schwarz
//! term uses an integer ceiling square root, so the stored `T-bar` is an
//! upper bound. Other formats use their own element grid; the paper states
//! that MXFP6, NVFP4, and MXFP8 need format-specific bounds.
//!
//! Format-specific units used here:
//! - MXFP4: `lambda_x` is half the smallest nonzero-block UE8M0 scale, the
//!   paper's MXFP4 unit. E2M1 magnitudes are multiples of `1/2`.
//! - MXFP6, MXFP8, MXINT8: `lambda_x` is the element grid times that same
//!   smallest scale. The row formula is unchanged; the integer range is not.
//! - NVFP4: an E4M3 scale is a small integer times a power of two, so the
//!   MX half-scale unit does not apply. `lambda_x` is `2` raised to the
//!   smallest decoded exponent of a nonzero value, after the optional FP32
//!   tensor scale.

use crate::mx::{dyadic_over_pow2, element_integer, Block, DecodeError, ElemFormat};
use dyadic_exact::Dyadic;

/// `2^24`. The native-exactness threshold in CertiSum Equation (1).
pub const T_LIMIT: u128 = 1 << 24;

/// Row statistics of one integer row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stats {
    /// `sum |v_k|`.
    pub l: u128,
    /// `max |v_k|`.
    pub m: u128,
    /// `sum v_k^2`.
    pub q: u128,
}

/// The bound and the exact quantities a certificate records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bound {
    /// Format-specific unit exponent of the left row: `lambda_x = 2^exp`.
    pub lambda_x_exp: i32,
    /// Format-specific unit exponent of the right row.
    pub lambda_y_exp: i32,
    /// `lambda = lambda_x * lambda_y`, as an exponent of two when both units are powers of two.
    pub lambda_exp: i32,
    /// Exact `T = sum |a_k b_k|` in the named unit.
    pub exact_t: u128,
    /// Row bound `B_row`, a conservative `T-bar`.
    pub t_bar: u128,
    /// Left-row statistics.
    pub left: Stats,
    /// Right-row statistics.
    pub right: Stats,
    /// True when `2^-126 <= lambda <= 2^103`.
    pub guards_hold: bool,
    /// True when `T-bar < 2^24` and the guards hold.
    pub sufficient: bool,
}

/// Why a bound could not be formed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundError {
    /// Decode failed.
    Decode(DecodeError),
    /// Row lengths differ, or a length is not a whole number of blocks.
    BadLength,
    /// An integer product or sum overflowed.
    Overflow,
    /// NVFP4 tensor scale was not finite.
    NonFinite,
    /// Exact `T` exceeded the stored `T-bar`. The bound is not sound.
    Unsound,
}

impl From<DecodeError> for BoundError {
    fn from(e: DecodeError) -> Self {
        Self::Decode(e)
    }
}

/// Smallest integer `s` with `s*s >= n`.
pub fn ceil_sqrt(n: u128) -> u128 {
    if n <= 1 {
        return n;
    }
    let mut lo = 1u128;
    let mut hi = 1u128 << 64;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if mid > u128::MAX / mid || mid * mid >= n {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    lo
}

/// Statistics of one integer row.
pub fn stats(row: &[i128]) -> Result<Stats, BoundError> {
    let mut l = 0u128;
    let mut m = 0u128;
    let mut q = 0u128;
    for &v in row {
        let a = v.unsigned_abs();
        l = l.checked_add(a).ok_or(BoundError::Overflow)?;
        if a > m {
            m = a;
        }
        let sq = a.checked_mul(a).ok_or(BoundError::Overflow)?;
        q = q.checked_add(sq).ok_or(BoundError::Overflow)?;
    }
    Ok(Stats { l, m, q })
}

/// CertiSum row bound, Equation (2), evaluated upward.
pub fn row_bound(a: &Stats, b: &Stats) -> Result<u128, BoundError> {
    let c1 = a.l.checked_mul(b.m).ok_or(BoundError::Overflow)?;
    let c2 = a.m.checked_mul(b.l).ok_or(BoundError::Overflow)?;
    let prod = a.q.checked_mul(b.q).ok_or(BoundError::Overflow)?;
    let c3 = ceil_sqrt(prod);
    Ok(c1.min(c2).min(c3))
}

/// Exact `T = sum |a_k b_k|`.
pub fn exact_t(a: &[i128], b: &[i128]) -> Result<u128, BoundError> {
    if a.len() != b.len() {
        return Err(BoundError::BadLength);
    }
    let mut t = 0u128;
    for (&x, &y) in a.iter().zip(b) {
        let p = x
            .unsigned_abs()
            .checked_mul(y.unsigned_abs())
            .ok_or(BoundError::Overflow)?;
        t = t.checked_add(p).ok_or(BoundError::Overflow)?;
    }
    Ok(t)
}

fn block_nonzero(fmt: ElemFormat, block: &Block) -> Result<bool, BoundError> {
    for &code in &block.codes {
        if !crate::mx::decode_element(fmt, code)?.is_zero() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Paper unit for an MX row: grid times the smallest scale of a nonzero block.
/// Returns the unit exponent and the integer row.
pub fn mx_integers(fmt: ElemFormat, blocks: &[Block]) -> Result<(i32, Vec<i128>), BoundError> {
    if !fmt.is_mx() || blocks.is_empty() {
        return Err(BoundError::BadLength);
    }
    let mut min_code: Option<u8> = None;
    for block in blocks {
        if block.codes.len() != fmt.block_size() {
            return Err(BoundError::Decode(DecodeError::BadBlock));
        }
        if block.scale == crate::mx::UE8M0_NAN {
            return Err(BoundError::Decode(DecodeError::NanScale));
        }
        if block_nonzero(fmt, block)? {
            min_code = Some(match min_code {
                Some(m) if m <= block.scale => m,
                _ => block.scale,
            });
        }
    }
    let min_code = min_code.unwrap_or(127);
    let lambda_exp = fmt.grid_exp() + (min_code as i32 - 127);
    let mut ints = Vec::with_capacity(blocks.len() * fmt.block_size());
    for block in blocks {
        let shift = block.scale as i32 - min_code as i32;
        for &code in &block.codes {
            let base = element_integer(fmt, code)?;
            if base == 0 {
                ints.push(0);
                continue;
            }
            if shift < 0 {
                return Err(BoundError::Decode(DecodeError::NotOnUnit));
            }
            let factor = 1i128
                .checked_shl(shift as u32)
                .ok_or(BoundError::Overflow)?;
            let scaled = base.checked_mul(factor).ok_or(BoundError::Overflow)?;
            ints.push(scaled);
        }
    }
    Ok((lambda_exp, ints))
}

/// NVFP4 unit: the smallest power of two that divides every decoded value.
/// E4M3 scales are not pure powers of two, so the MX half-scale unit does
/// not apply. The paper says NVFP4 needs a format-specific bound.
pub fn nvfp4_integers(
    blocks: &[Block],
    tensor_scale_bits: Option<u32>,
) -> Result<(i32, Vec<i128>), BoundError> {
    let decoded = crate::mx::decode_row(ElemFormat::NvFp4, blocks, tensor_scale_bits)?;
    let mut min_exp: Option<i32> = None;
    for v in &decoded {
        if !v.is_zero() {
            min_exp = Some(match min_exp {
                Some(e) if e <= v.exponent() => e,
                _ => v.exponent(),
            });
        }
    }
    let lambda_exp = min_exp.unwrap_or(0);
    let mut ints = Vec::with_capacity(decoded.len());
    for v in decoded {
        ints.push(dyadic_over_pow2(v, lambda_exp)?);
    }
    Ok((lambda_exp, ints))
}

/// Integer rows and units for either family.
pub fn integer_row(
    fmt: ElemFormat,
    blocks: &[Block],
    tensor_scale_bits: Option<u32>,
) -> Result<(i32, Vec<i128>), BoundError> {
    if fmt == ElemFormat::NvFp4 {
        nvfp4_integers(blocks, tensor_scale_bits)
    } else {
        if tensor_scale_bits.is_some() {
            return Err(BoundError::BadLength);
        }
        mx_integers(fmt, blocks)
    }
}

fn guards(lambda_exp: i32) -> bool {
    let lambda = Dyadic::pow2(lambda_exp);
    let lo = Dyadic::pow2(-126);
    let hi = Dyadic::pow2(103);
    lambda >= lo && lambda <= hi
}

/// Compute the named bound for one GEMM output.
pub fn bound_output(
    fmt: ElemFormat,
    left: &[Block],
    right: &[Block],
    left_tensor: Option<u32>,
    right_tensor: Option<u32>,
) -> Result<Bound, BoundError> {
    let (lx, a) = integer_row(fmt, left, left_tensor)?;
    let (ly, b) = integer_row(fmt, right, right_tensor)?;
    if a.len() != b.len() || a.is_empty() {
        return Err(BoundError::BadLength);
    }
    let left_stats = stats(&a)?;
    let right_stats = stats(&b)?;
    let t_bar = row_bound(&left_stats, &right_stats)?;
    let exact = exact_t(&a, &b)?;
    if exact > t_bar {
        return Err(BoundError::Unsound);
    }
    let lambda_exp = lx.checked_add(ly).ok_or(BoundError::Overflow)?;
    let guards_hold = guards(lambda_exp);
    let sufficient = t_bar < T_LIMIT && guards_hold;
    Ok(Bound {
        lambda_x_exp: lx,
        lambda_y_exp: ly,
        lambda_exp,
        exact_t: exact,
        t_bar,
        left: left_stats,
        right: right_stats,
        guards_hold,
        sufficient,
    })
}
