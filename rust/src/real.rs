//! One set of physics code, two kinds of number: f32 (about 7 digits) and f64 (about 16).
use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

pub trait Real:
    Copy + Send + Sync + PartialOrd + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self> + Div<Output = Self>
    + Neg<Output = Self> + AddAssign + SubAssign + 'static
{
    const BITS: u32;
    fn of(x: f64) -> Self;
    fn f64(self) -> f64;
    fn sin_cos(self) -> (Self, Self);
}
macro_rules! real {
    ($t:ty, $bits:expr) => {
        impl Real for $t {
            const BITS: u32 = $bits;
            #[inline(always)]
            fn of(x: f64) -> Self { x as $t }
            #[inline(always)]
            fn f64(self) -> f64 { self as f64 }
            #[inline(always)]
            fn sin_cos(self) -> (Self, Self) { <$t>::sin_cos(self) }
        }
    };
}
real!(f32, 32);
real!(f64, 64);
