//! Pre-registered MXFP4 fixtures. The codes and scales are frozen in
//! `PRE-REGISTRATION.md`. Changing them after the first test is a re-tune.

use crate::mx::{Block, ElemFormat, MX_BLOCK};

/// One scaling block filled with a single logical code.
pub fn filled_block(scale: u8, code: u8, n: usize) -> Block {
    Block {
        scale,
        codes: vec![code; n],
    }
}

/// Fixture A: one MXFP4 block, scale `2^0`, every element `+1`.
/// Exact `T = 128`, which is below `2^24`.
pub fn fixture_a() -> (ElemFormat, Vec<Block>, Vec<Block>) {
    let block = filled_block(127, 2, MX_BLOCK);
    (ElemFormat::MxFp4, vec![block.clone()], vec![block])
}

/// Fixture B: two MXFP4 blocks. The second scale is `2^12`, every element
/// `+6`. Exact `T = 77309415936`, which is at least `2^24`.
pub fn fixture_b() -> (ElemFormat, Vec<Block>, Vec<Block>) {
    let left = vec![
        filled_block(127, 7, MX_BLOCK),
        filled_block(139, 7, MX_BLOCK),
    ];
    (ElemFormat::MxFp4, left.clone(), left)
}
