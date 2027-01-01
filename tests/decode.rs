//! Decode, packing, and format-specific units.

use dyadic_exact::Dyadic;
use mx_block_exact::bound::bound_output;
use mx_block_exact::cert::{certify_output, Class};
use mx_block_exact::fixture::filled_block;
use mx_block_exact::mx::{
    decode_block, decode_element, pack_fp4, pack_fp6, ue8m0_scale, unpack_fp4, unpack_fp6,
    DecodeError, ElemFormat, MX_BLOCK, NVFP4_BLOCK,
};

#[test]
fn ue8m0_scale_is_a_power_of_two() {
    assert_eq!(ue8m0_scale(127).unwrap(), Dyadic::ONE);
    assert_eq!(ue8m0_scale(128).unwrap(), Dyadic::pow2(1));
    assert_eq!(ue8m0_scale(0).unwrap(), Dyadic::pow2(-127));
    assert_eq!(ue8m0_scale(0xff), Err(DecodeError::NanScale));
}

#[test]
fn mxfp4_codes_decode_through_dyadic_exact() {
    assert_eq!(decode_element(ElemFormat::MxFp4, 2).unwrap(), Dyadic::ONE);
    assert_eq!(
        decode_element(ElemFormat::MxFp4, 7).unwrap(),
        Dyadic::new(6, 0).unwrap()
    );
    let block = filled_block(127, 2, MX_BLOCK);
    let decoded = decode_block(ElemFormat::MxFp4, &block).unwrap();
    assert_eq!(decoded.len(), 32);
    assert!(decoded.iter().all(|v| *v == Dyadic::ONE));
}

#[test]
fn nan_scale_refuses_the_block() {
    let block = filled_block(0xff, 2, MX_BLOCK);
    assert_eq!(
        decode_block(ElemFormat::MxFp4, &block),
        Err(DecodeError::NanScale)
    );
}

#[test]
fn packing_round_trips() {
    let fp4: Vec<u8> = (0..32).map(|i| (i % 16) as u8).collect();
    assert_eq!(unpack_fp4(&pack_fp4(&fp4), 32), fp4);
    let fp6: Vec<u8> = (0..32).map(|i| (i % 64) as u8).collect();
    assert_eq!(unpack_fp6(&pack_fp6(&fp6), 32), fp6);
}

#[test]
fn format_specific_rows_decode_and_bound() {
    let cases = [
        (ElemFormat::MxFp6E2m3, 0x08, MX_BLOCK),
        (ElemFormat::MxFp6E3m2, 0x0c, MX_BLOCK),
        (ElemFormat::MxFp8E4m3, 0x38, MX_BLOCK),
        (ElemFormat::MxFp8E5m2, 0x3c, MX_BLOCK),
        (ElemFormat::MxInt8, 64, MX_BLOCK),
        (ElemFormat::NvFp4, 2, NVFP4_BLOCK),
    ];
    for (fmt, code, n) in cases {
        let scale = if fmt == ElemFormat::NvFp4 { 0x38 } else { 127 };
        let block = filled_block(scale, code, n);
        let decoded = decode_block(fmt, &block).unwrap_or_else(|_| panic!("{}", fmt.name()));
        assert!(
            decoded.iter().all(|v| *v == Dyadic::ONE),
            "{} did not decode to 1",
            fmt.name()
        );
        let receipt = certify_output(
            fmt,
            std::slice::from_ref(&block),
            std::slice::from_ref(&block),
            None,
            None,
            None,
        )
        .unwrap_or_else(|_| panic!("{}", fmt.name()));
        assert_eq!(receipt.scale_type, fmt.scale_type());
        assert_eq!(receipt.block_size, fmt.block_size());
        let bound = bound_output(
            fmt,
            std::slice::from_ref(&block),
            std::slice::from_ref(&block),
            None,
            None,
        )
        .unwrap_or_else(|_| panic!("{}", fmt.name()));
        assert!(bound.t_bar >= bound.exact_t);
        // E5M2's grid is 2^-16, so a row of thirty-two ones already has
        // T = 32 * 65536^2, which is at least 2^24. The other rows stay below.
        if fmt == ElemFormat::MxFp8E5m2 {
            assert!(bound.exact_t >= mx_block_exact::bound::T_LIMIT);
            assert!(!bound.sufficient);
            assert_eq!(receipt.class, Class::RecomputeRequired);
            assert!(!receipt.wrong_result);
        } else {
            assert!(bound.exact_t < mx_block_exact::bound::T_LIMIT);
            assert!(bound.sufficient);
            assert_eq!(receipt.class, Class::NativeExactSufficient);
        }
    }
}

#[test]
fn mxint8_minus_128_is_nonzero_for_the_scale_choice() {
    let mut codes = vec![0u8; MX_BLOCK];
    codes[0] = 0x80;
    let block = mx_block_exact::Block { scale: 127, codes };
    let decoded = decode_block(ElemFormat::MxInt8, &block).unwrap();
    assert_eq!(decoded[0], Dyadic::new(-2, 0).unwrap());
    let bound = bound_output(
        ElemFormat::MxInt8,
        std::slice::from_ref(&block),
        std::slice::from_ref(&block),
        None,
        None,
    )
    .unwrap();
    assert!(bound.exact_t > 0);
}
