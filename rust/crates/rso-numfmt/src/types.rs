//! Format type bits, as `NUMBERFORMAT_*` in `svl/zforlist.hxx`, and the condition operators of
//! `SvNumberformatLimitOps`.

pub const NUMBERFORMAT_DEFINED: i16 = 1;
pub const NUMBERFORMAT_DATE: i16 = 2;
pub const NUMBERFORMAT_TIME: i16 = 4;
pub const NUMBERFORMAT_CURRENCY: i16 = 8;
pub const NUMBERFORMAT_NUMBER: i16 = 16;
pub const NUMBERFORMAT_SCIENTIFIC: i16 = 32;
pub const NUMBERFORMAT_FRACTION: i16 = 64;
pub const NUMBERFORMAT_PERCENT: i16 = 128;
pub const NUMBERFORMAT_TEXT: i16 = 256;
pub const NUMBERFORMAT_DATETIME: i16 = NUMBERFORMAT_DATE | NUMBERFORMAT_TIME;
pub const NUMBERFORMAT_LOGICAL: i16 = 1024;
pub const NUMBERFORMAT_UNDEFINED: i16 = 2048;

/// Condition operators of a bracketed `[<0]` prefix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LimitOp {
    No = 0,
    Eq = 1,
    Ne = 2,
    Lt = 3,
    Le = 4,
    Gt = 5,
    Ge = 6,
}
