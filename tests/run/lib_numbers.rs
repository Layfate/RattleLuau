// Every number type, through the same generic code.
use std::fmt::{Debug, Display};
use std::ops::*;

trait Num:
    Copy
    + Debug
    + Display
    + Default
    + PartialOrd
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Div<Output = Self>
    + Rem<Output = Self>
    + AddAssign
    + SubAssign
    + MulAssign
    + DivAssign
    + RemAssign
{
}
impl Num for i8 {}
impl Num for i16 {}
impl Num for i32 {}
impl Num for i64 {}
impl Num for isize {}
impl Num for u8 {}
impl Num for u16 {}
impl Num for u32 {}
impl Num for u64 {}
impl Num for usize {}
impl Num for f32 {}
impl Num for f64 {}

fn arith<T: Num>(a: T, b: T) {
    println!("{} {} {} {} {}", a + b, a - b, a * b, a / b, a % b);
    let mut x = a;
    x += b;
    x *= b;
    x -= a;
    x /= b;
    x %= b;
    println!("{x} {:?} {}", T::default(), x.clone());
    println!("{} {} {} {} {} {}", a < b, a <= b, a > b, a >= b, a == b, a != b);
    println!("{:?} {:>8} {:<8}|", a.partial_cmp(&b), a, b);
}

trait Bits:
    Copy
    + Display
    + Ord
    + std::hash::Hash
    + Not<Output = Self>
    + BitAnd<Output = Self>
    + BitOr<Output = Self>
    + BitXor<Output = Self>
    + Shl<u32, Output = Self>
    + Shr<u32, Output = Self>
    + BitAndAssign
    + BitOrAssign
    + BitXorAssign
    + ShlAssign<u32>
    + ShrAssign<u32>
{
}
impl Bits for i8 {}
impl Bits for i16 {}
impl Bits for i32 {}
impl Bits for u8 {}
impl Bits for u16 {}
impl Bits for u32 {}

fn bits<T: Bits>(a: T, b: T) {
    println!("{} {} {} {} {} {}", !a, a & b, a | b, a ^ b, a << 2, a >> 1);
    let mut x = a;
    x &= b;
    x |= a;
    x ^= b;
    x <<= 1;
    x >>= 2;
    println!("{x} {:?} {} {} {}", a.cmp(&b), a.max(b), a.min(b), a.clamp(b, b));
}

fn negate<T: Neg<Output = T> + Display>(x: T) -> T {
    -x
}

fn total<T: std::iter::Sum<T> + std::iter::Product<T> + Copy>(v: &[T]) -> (T, T) {
    (v.iter().copied().sum(), v.iter().copied().product())
}

fn main() {
    arith(7i8, 3);
    arith(-7i16, 3);
    arith(-7i32, -3);
    arith(700000i64, -300);
    arith(-9isize, 2);
    arith(7u8, 3);
    arith(700u16, 30);
    arith(70000u32, 300);
    arith(7000000u64, 300);
    arith(70usize, 7);
    arith(7.5f32, 0.3);
    arith(-7.5f64, 0.3);
    bits(0b1100i8, -3);
    bits(-1000i16, 77);
    bits(-100000i32, 12345);
    bits(200u8, 15);
    bits(40000u16, 255);
    bits(4000000000u32, 0xffff);
    println!("{} {} {}", negate(5i8), negate(-5i16), negate(5i32));
    println!("{} {} {} {}", negate(5i64), negate(5isize), negate(1.5f32), negate(0.0f64));
    println!("{:?} {:?} {:?}", total(&[1i8, 2, 3]), total(&[1i16, 2]), total(&[4i64, 5]));
    println!("{:?} {:?} {:?} {:?}", total(&[1u8, 2]), total(&[3u16, 4]), total(&[5u32]), total::<usize>(&[]));
    println!("{:?} {:?} {:?}", total(&[1u64, 2]), total(&[1isize, 2]), total(&[1.5f32, 2.0]));
    println!("{:?} {:?}", total(&[0.1f64, 0.2, 0.3]), [1.5f64, 2.0].iter().product::<f64>());
    println!("{} {}", [1.5f32].iter().sum::<f32>(), [2u8, 3].iter().product::<u8>());
    println!("{:?} {:?} {:?}", i8::MIN, i16::MAX, u16::MAX);
    println!("{:?} {:?}", (1i8..4).collect::<Vec<_>>(), (1i16..=3).rev().collect::<Vec<_>>());
    println!("{:?} {:?}", (1i64..4).sum::<i64>(), (1isize..=3).len_or(0));
    println!("{:?} {:?} {:?}", (1u8..3).max(), (1u16..=3).min(), (1u32..=0).next());
    println!("{:?} {:?}", (1u64..=3).nth(2), (0usize..9).step_by(4).collect::<Vec<_>>());
    let mut r = 0u8..3;
    println!("{:?} {:?} {:?} {}", r.next(), r.next_back(), r, r.len());
    let mut r = 1i32..=2;
    println!("{:?} {:?} {:?}", r.next(), r.next(), r.next());
    let mut r = 5u32..;
    println!("{:?} {:?} {:?}", r.next(), r.next(), (7i64..).take(2).collect::<Vec<_>>());
    println!("{} {} {}", (1..5).contains(&4), (1..=5).contains(&5), (1..5).contains(&5));
    println!("{} {} {:?} {:?}", (3..3).is_empty(), (3..=3).is_empty(), 1..4, 1..=4);
    println!("{} {} {}", *(2..=9).start(), *(2..=9).end(), (1..4).clone() == (1..4));
    println!("{:?} {:?} {:?}", 100i8.checked_add(100), 100i8.checked_mul(1), (-128i8).checked_neg());
    println!("{:?} {:?} {:?}", (-128i8).checked_abs(), (-128i8).wrapping_neg(), (-128i8).wrapping_abs());
    println!("{:?} {:?} {:?}", 5i16.checked_sub(6), 5u16.checked_sub(6), i32::MIN.checked_div(-1));
    println!("{:?} {:?} {:?}", 100i8.saturating_add(100), (-100i8).saturating_sub(100), 100i8.saturating_mul(-2));
    println!("{:?} {:?}", 100i8.overflowing_mul(2), 5u8.overflowing_sub(6));
    println!("{:?} {:?}", 5u64.checked_sub(6), 5usize.saturating_sub(6));
    println!("{:?} {:?} {:?}", 5u64.checked_add(6), 5u64.checked_mul(6), 5usize.saturating_mul(6));
    println!("{:?} {:?} {:?}", 5i64.checked_add(6), 5i64.checked_sub(6), 5i64.checked_mul(-6));
    println!("{} {} {}", 5i64.saturating_add(1), 5i64.wrapping_sub(9), 5u64.wrapping_add(9));
    println!("{} {} {}", (-9i64).rem_euclid(4), (-9i64).div_euclid(4), 9u32.div_euclid(4));
    println!("{} {} {}", 9u32.rem_euclid(4), 9u32.div_ceil(4), 9u32.next_multiple_of(4));
    println!("{} {} {}", (-5i8).unsigned_abs(), 5u8.abs_diff(9), (-5i64).abs_diff(9));
    println!("{} {} {}", 5i32.is_positive(), 5i32.is_negative(), (-128i8).leading_zeros());
    println!("{} {} {}", (-1i16).count_ones(), 0u8.trailing_zeros(), 40i16.trailing_zeros());
    println!("{} {}", 0x81u8.rotate_right(1), (-2i32).rotate_left(4));
    println!("{} {} {}", 2i8.pow(6), 10u64.pow(12), (-3i64).pow(3));
    println!("{:?} {:?} {:?}", 2i32.checked_pow(31), 2u32.checked_pow(31), 200u8.isqrt());
    println!("{:?} {:?}", i32::from_str_radix("-ff", 16), u8::from_str_radix("101", 2));
    println!("{:?} {:?} {:?}", "+5".parse::<i8>(), "-5".parse::<u8>(), "-129".parse::<i8>());
    println!("{:?} {:?}", "1_000".parse::<i32>(), " 1".parse::<i32>());
    println!("{} {}", i64::try_from(5u64).unwrap(), u32::try_from(-5i64).is_err());
    println!("{:?} {:?}", i8::try_from(200u32).map_err(|e| e.to_string()), usize::try_from(3i32));
    let n: i64 = 5i32.into();
    let m: f64 = 5i32.into();
    let c: char = 65u8.into();
    println!("{n} {m} {c} {} {}", u32::from('a'), f64::from(1.5f32));
    floats();
}

trait LenOr {
    fn len_or(self, n: usize) -> usize;
}
impl LenOr for RangeInclusive<isize> {
    fn len_or(self, n: usize) -> usize {
        self.count() + n
    }
}

fn floats() {
    let x = 2.7f64;
    println!("{} {} {} {}", x.floor(), x.ceil(), x.round(), x.trunc());
    println!("{:.6} {:.6} {:.6}", x.sin(), x.cos(), x.tan());
    println!("{:.6} {:.6} {:.6}", 0.5f64.asin(), 0.5f64.acos(), 0.5f64.atan());
    println!("{:.6} {:.6} {:.6}", x.exp(), x.ln(), x.log10());
    println!("{:.6} {:.6} {:.6}", x.powf(1.5), x.log(3.0), 8f64.log2());
    println!("{:.6} {:.6} {:.6}", 1f64.atan2(2.0), 3f64.hypot(4.0), 27f64.cbrt());
    println!("{:.6} {} {}", x.fract(), (-x).abs(), (-x).signum());
    println!("{} {} {}", x.min(1.0), x.max(f64::NAN), f64::NAN.min(x));
    println!("{} {} {}", x.clamp(0.0, 1.0), 180f64.to_radians(), std::f64::consts::PI.to_degrees());
    println!("{} {} {}", f64::NAN.is_nan(), f64::INFINITY.is_infinite(), x.is_finite());
    println!("{} {} {}", (-0.0f64).is_sign_negative(), 0.0f64.is_sign_positive(), x.mul_add(2.0, 1.0));
    println!("{} {} {}", f64::EPSILON, f64::MAX > 1e308, f64::MIN_POSITIVE);
    println!("{:?} {:?}", 1.0f64.total_cmp(&2.0), f64::NAN.partial_cmp(&1.0));
    println!("{} {} {}", (-7.5f64).rem_euclid(2.0), (-7.5f64).div_euclid(2.0), x.recip());
    println!("{} {} {}", 1.0f64.copysign(-2.0), 2.5f64.round_ties_even(), 1f64.sinh() > 1.0);
    // The last digit of an inexact `powi` depends on the platform, in Rust too.
    println!("{} {} {}", 2.7f32.sqrt(), 2.5f32.powi(3), 1.1f32 * 1.1);
    println!("{} {:?} {:.3}", f32::MAX, f32::EPSILON, 2.5f32.sin());
    println!("{:?} {:?} {:?}", "1e3".parse::<f64>(), "abc".parse::<f64>(), "".parse::<f64>());
    println!("{:?} {:?} {:?}", "inf".parse::<f64>(), "-.5".parse::<f32>(), "0x10".parse::<f64>().is_err());
    println!("{:?} {:?} {:?}", "nan".parse::<f64>(), "1.".parse::<f64>(), "1 ".parse::<f64>().is_err());
    println!("{:8.2}|{:<8.2}|{:+.1}|{:08.2}|{:?}", x, x, x, -x, 1e100);
    println!("{} {} {}", 123456789.125f64, 1e15, 1.0e-5);
    println!("{:?} {:?} {:?} {:?}", 1e15, 1e16, 1.0e-4, 1.0e-5);
    println!("{:?} {} {:?}", 0.1f32 + 0.2f32, 1e10f32, 1e17f32);
}
