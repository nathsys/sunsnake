pub const RFP_MAX_DEPTH: i32 = 6;
pub const NULL_MIN_DEPTH: i32 = 3;
pub const LMR_MIN_DEPTH: i32 = 3;
pub const LMR_MIN_MOVE: usize = 3;

pub const fn rfp_margin(depth: i32) -> i32 {
    100 * depth
}

pub const fn null_reduction(depth: i32) -> i32 {
    2 + depth / 6
}

pub const fn lmr_reduction(depth: i32, i: usize) -> i32 {
    if i >= 6 && depth >= 6 { 2 } else { 1 }
}
