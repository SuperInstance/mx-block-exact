//! Decode of OCP MX v1.1 blocks, and of NVFP4 blocks, into `dyadic-exact` values.
//!
//! OCP MX v1.1 does not prescribe the physical layout of a block. This crate
//! names its own packing: FP8 and INT8 are one byte per element; FP4 stores
//! element `2i` in the low nibble and element `2i+1` in the high nibble; FP6
//! is a little-endian bitstream with element 0 in bits 0..5 of byte 0.
//! A certificate that does not name this packing is not this crate's receipt.

use dyadic_exact::{format, Dyadic};

/// Scaling block size of every concrete OCP MX format in v1.1 Table 1.
pub const MX_BLOCK: usize = 32;
/// NVFP4 block size used by this crate's format-specific arm.
pub const NVFP4_BLOCK: usize = 16;
/// UE8M0 NaN encoding. A NaN scale makes every value in the block a NaN.
pub const UE8M0_NAN: u8 = 0xff;

/// Element formats this certificate can decode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElemFormat {
    /// MXFP4, element E2M1, block 32, scale UE8M0.
    MxFp4,
    /// MXFP6, element E2M3, block 32, scale UE8M0.
    MxFp6E2m3,
    /// MXFP6, element E3M2, block 32, scale UE8M0.
    MxFp6E3m2,
    /// MXFP8, element E4M3, block 32, scale UE8M0.
    MxFp8E4m3,
    /// MXFP8, element E5M2, block 32, scale UE8M0.
    MxFp8E5m2,
    /// MXINT8, element INT8 with implicit scale 2^-6, block 32, scale UE8M0.
    MxInt8,
    /// NVFP4, element E2M1, block 16, scale E4M3. Not an OCP MX format.
    NvFp4,
}

impl ElemFormat {
    /// Wire name written on every receipt.
    pub const fn name(self) -> &'static str {
        match self {
            Self::MxFp4 => "MXFP4-E2M1",
            Self::MxFp6E2m3 => "MXFP6-E2M3",
            Self::MxFp6E3m2 => "MXFP6-E3M2",
            Self::MxFp8E4m3 => "MXFP8-E4M3",
            Self::MxFp8E5m2 => "MXFP8-E5M2",
            Self::MxInt8 => "MXINT8",
            Self::NvFp4 => "NVFP4-E2M1",
        }
    }

    /// Scale type named on every receipt.
    pub const fn scale_type(self) -> &'static str {
        match self {
            Self::NvFp4 => "E4M3",
            _ => "UE8M0",
        }
    }

    /// Block size named on every receipt.
    pub const fn block_size(self) -> usize {
        match self {
            Self::NvFp4 => NVFP4_BLOCK,
            _ => MX_BLOCK,
        }
    }

    /// Power-of-two grid of one unscaled element, as an exponent of two.
    /// MXFP4 uses 2^-1, matching the CertiSum half-unit for E2M1.
    pub const fn grid_exp(self) -> i32 {
        match self {
            Self::MxFp4 | Self::NvFp4 => -1,
            Self::MxFp6E2m3 => -3,
            Self::MxFp6E3m2 => -4,
            Self::MxFp8E4m3 => -9,
            Self::MxFp8E5m2 => -16,
            Self::MxInt8 => -6,
        }
    }

    /// True for the six OCP MX formats.
    pub const fn is_mx(self) -> bool {
        !matches!(self, Self::NvFp4)
    }
}

/// Why a block was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// Element count is not the named block size.
    BadBlock,
    /// Scale is the UE8M0 NaN encoding, or an E4M3 NaN.
    NanScale,
    /// An element code is NaN or infinity.
    NonFiniteElement,
    /// Exact arithmetic overflowed.
    Overflow,
    /// A decoded value was not an integer multiple of the named unit.
    NotOnUnit,
}

/// One scaling block: a scale byte and one logical code per element.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    /// UE8M0 byte for MX formats, E4M3 byte for NVFP4.
    pub scale: u8,
    /// Logical element codes, length equal to the format block size.
    pub codes: Vec<u8>,
}

/// Decode a UE8M0 scale to `2^(code-127)`. Code 0 is `2^-127`. `0xff` is NaN.
pub fn ue8m0_scale(code: u8) -> Result<Dyadic, DecodeError> {
    if code == UE8M0_NAN {
        return Err(DecodeError::NanScale);
    }
    Ok(Dyadic::pow2(code as i32 - 127))
}

/// Decode one element code to an unscaled dyadic, using `dyadic-exact`.
pub fn decode_element(fmt: ElemFormat, code: u8) -> Result<Dyadic, DecodeError> {
    match fmt {
        ElemFormat::MxFp4 | ElemFormat::NvFp4 => Ok(format::from_e2m1(code)),
        ElemFormat::MxFp6E2m3 => Ok(format::from_e2m3(code)),
        ElemFormat::MxFp6E3m2 => Ok(format::from_e3m2(code)),
        ElemFormat::MxFp8E4m3 => format::from_e4m3(code).map_err(|_| DecodeError::NonFiniteElement),
        ElemFormat::MxFp8E5m2 => format::from_e5m2(code).map_err(|_| DecodeError::NonFiniteElement),
        ElemFormat::MxInt8 => {
            let v = code as i8 as i128;
            Dyadic::new(v, -6).map_err(|_| DecodeError::Overflow)
        }
    }
}

/// Decode one block to scaled dyadics.
pub fn decode_block(fmt: ElemFormat, block: &Block) -> Result<Vec<Dyadic>, DecodeError> {
    if block.codes.len() != fmt.block_size() {
        return Err(DecodeError::BadBlock);
    }
    let scale = if fmt.is_mx() {
        ue8m0_scale(block.scale)?
    } else {
        format::from_e4m3(block.scale).map_err(|_| DecodeError::NanScale)?
    };
    let mut out = Vec::with_capacity(block.codes.len());
    for &code in &block.codes {
        let elem = decode_element(fmt, code)?;
        let scaled = elem.mul(&scale).map_err(|_| DecodeError::Overflow)?;
        out.push(scaled);
    }
    Ok(out)
}

/// Decode a row of blocks and, for NVFP4, apply the FP32 tensor scale once.
pub fn decode_row(
    fmt: ElemFormat,
    blocks: &[Block],
    tensor_scale_bits: Option<u32>,
) -> Result<Vec<Dyadic>, DecodeError> {
    if blocks.is_empty() {
        return Err(DecodeError::BadBlock);
    }
    let mut out = Vec::with_capacity(blocks.len() * fmt.block_size());
    for block in blocks {
        out.extend(decode_block(fmt, block)?);
    }
    if let Some(bits) = tensor_scale_bits {
        if fmt != ElemFormat::NvFp4 {
            return Err(DecodeError::BadBlock);
        }
        let alpha = format::from_f32_bits(bits).map_err(|_| DecodeError::NonFiniteElement)?;
        for v in &mut out {
            *v = v.mul(&alpha).map_err(|_| DecodeError::Overflow)?;
        }
    }
    Ok(out)
}

/// Signed integer of one unscaled element on the format grid.
pub fn element_integer(fmt: ElemFormat, code: u8) -> Result<i128, DecodeError> {
    let d = decode_element(fmt, code)?;
    dyadic_over_pow2(d, fmt.grid_exp())
}

/// `value / 2^exp`, required to be an integer.
pub fn dyadic_over_pow2(value: Dyadic, exp: i32) -> Result<i128, DecodeError> {
    if value.is_zero() {
        return Ok(0);
    }
    let shifted = value.mul_pow2(-exp).map_err(|_| DecodeError::Overflow)?;
    if shifted.exponent() < 0 {
        return Err(DecodeError::NotOnUnit);
    }
    let sh = shifted.exponent() as u32;
    if sh >= 127 {
        return Err(DecodeError::Overflow);
    }
    shifted
        .mantissa()
        .checked_shl(sh)
        .ok_or(DecodeError::Overflow)
}

/// Pack logical MXFP4 codes, low nibble first.
pub fn pack_fp4(codes: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; codes.len().div_ceil(2)];
    for (i, &c) in codes.iter().enumerate() {
        if i % 2 == 0 {
            out[i / 2] |= c & 0x0f;
        } else {
            out[i / 2] |= (c & 0x0f) << 4;
        }
    }
    out
}

/// Unpack the named MXFP4 packing.
pub fn unpack_fp4(bytes: &[u8], n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let b = bytes[i / 2];
        out.push(if i % 2 == 0 { b & 0x0f } else { b >> 4 });
    }
    out
}

/// Pack logical FP6 codes as a little-endian bitstream.
pub fn pack_fp6(codes: &[u8]) -> Vec<u8> {
    let bits = codes.len() * 6;
    let mut out = vec![0u8; bits.div_ceil(8)];
    for (i, &c) in codes.iter().enumerate() {
        let v = (c & 0x3f) as u32;
        let bit = i * 6;
        let byte = bit / 8;
        let off = bit % 8;
        let placed = v << off;
        out[byte] |= (placed & 0xff) as u8;
        if off > 2 {
            out[byte + 1] |= (placed >> 8) as u8;
        }
    }
    out
}

/// Unpack the named FP6 packing.
pub fn unpack_fp6(bytes: &[u8], n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let bit = i * 6;
        let byte = bit / 8;
        let off = bit % 8;
        let mut v = (bytes[byte] as u32) >> off;
        if off > 2 {
            v |= (bytes[byte + 1] as u32) << (8 - off);
        }
        out.push((v & 0x3f) as u8);
    }
    out
}
