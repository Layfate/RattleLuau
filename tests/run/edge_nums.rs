// Numbers at their edges.
fn main() {
    println!("{} {} {}", -7 / 2, -7 % 2, (-7i32).rem_euclid(2));
    println!("{} {} {}", -7i32 >> 1, (-7i32) as u32 >> 28, 1u32 << 31);
    println!("{:?} {:?} {:?}", i32::MIN.checked_div(-1), i32::MIN.checked_abs(), 5u8.checked_sub(6));
    println!("{} {}", i32::MIN.wrapping_abs(), 200u8.wrapping_mul(3));
    println!("{} {} {}", 65535u32.wrapping_mul(65537), 4_000_000_000u32.wrapping_mul(4_000_000_000), i32::MAX.wrapping_mul(i32::MAX));
    println!("{:?} {:?}", 200u8.overflowing_add(100), 100i8.saturating_add(100));
    println!("{} {} {}", f64::NAN as i32, 1e20 as i32, -1e15 as i64);
    println!("{} {} {} {}", 1e21, 1e-7, 0.1 + 0.2, 1.0e15);
    println!("{:?} {:?} {:?} {:?}", 1e16, 1e-5, 1.0, f64::INFINITY);
    println!("{:.0} {:.0} {:.0} {:.1} {:.2}", 0.5, 1.5, 2.5, 0.25, 1.005);
    println!("{} {} {}", (2.5f64).round(), (-2.5f64).round(), (2.5f64).round_ties_even());
    println!("{} {}", -0.0f64, 0.0 * -1.0);
    println!("{} {}", 16777217i32 as f32, 0.1f32 as f64);
    println!("{} {}", 1.0f32 / 3.0, 1.0f64 / 3.0);
    println!("{:?} {:?} {:?}", "+5".parse::<i32>(), "-0".parse::<i32>(), "5.".parse::<f64>());
    println!("{:?} {:?} {:?}", "".parse::<i32>().is_err(), "256".parse::<u8>().is_err(), "0x10".parse::<f64>().is_err());
    println!("{:?} {:?} {:?}", "inf".parse::<f64>(), " 1".parse::<f64>().is_err(), "1e3".parse::<f64>());
    println!("{} {} {}", 10u32.pow(9), 2f64.powi(-2), 2f64.powf(0.5));
    println!("{} {} {} {}", 40u32.leading_zeros(), 40u32.trailing_zeros(), 255u8.count_ones(), 1u32.rotate_right(1));
    println!("{:#b} {:o} {:X} {:#06x} {:x}", 5, 64, 255, 255, -1i32);
    println!("{:5}|{:<5}|{:^5}|{:>+5}|{:05}|{:<05}", 42, 42, 42, 42, -42, 42);
    println!("{:?} {:?}", f64::NAN.max(1.0), (1.0f64).clamp(2.0, 3.0));
    println!("{:?} {}", 1.0f64.partial_cmp(&f64::NAN), f64::NAN == f64::NAN);
    println!("{} {}", 'a' < 'B', "Zebra" < "apple");
    println!("{} {} {}", u8::MAX as i8, -1i8 as u8 as char, 3.99f32 as u8);
    println!("{} {}", 7.0f64.rem_euclid(-3.0), -7.5f64 % 2.0);
    println!("{} {}", 9.0f64.sqrt().mul_add(2.0, 1.0), 1u64 << 40);
    println!("{} {}", (1u64 << 52) + 1, 3_000_000_000i64 * 3_000_000);
    println!("{} {}", 17u32.isqrt(), 17i32.div_euclid(-4));
    println!("{} {}", i32::MAX.abs_diff(i32::MIN), 5usize.abs_diff(9));
}
