use std::collections::*;
use std::cell::{Cell, RefCell};
fn main() {
    let mut v = vec![1, 1, 2, 3, 5, 5, 4]; v.dedup_by(|a, b| *a - *b == 1 || a == b); println!("{v:?} {:?} {:?}", v.pop_if(|x| *x > 3), v.pop_if(|x| *x > 100));
    let mut w = vec!["ccc", "a", "bb", "d"]; w.sort_by_cached_key(|x| x.len()); println!("{w:?} {}", w.is_sorted_by_key(|x| x.len()));
    println!("{:?} {:?}", [1, 2, 4, 5, 9].chunk_by(|a, b| a + 1 == *b).collect::<Vec<_>>(), [1, 2].split_at_checked(3));
    let mut n = 0; let mut f = [0; 4]; f.fill_with(|| { n += 2; n }); println!("{f:?} {:?}", "héy".split_at_checked(2));
    println!("{} {} {} {}", 12u8.count_zeros(), 0xF0u8.leading_ones(), 7i32.trailing_ones(), (-1i16).leading_ones());
    println!("{} {} {:?} {:?}", 1u8.wrapping_shl(9), (-16i32).wrapping_shr(33), 1u32.checked_shl(32), 1i8.checked_shr(3));
    println!("{} {} {:?} {:?}", 6u8.reverse_bits(), 0x1234u16.swap_bytes(), 305419896u32.to_be_bytes(), (-2i32).to_le_bytes());
    println!("{} {} {}", i32::from_le_bytes([254, 255, 255, 255]), u16::from_be_bytes([1, 2]), 7u8.wrapping_pow(5));
    println!("{:?} {:?} {:?} {:?}", 5i32.checked_rem_euclid(0), (-5i32).checked_div_euclid(2), 0u32.checked_ilog2(), 99u32.checked_ilog10());
    println!("{} {} {} {}", 6u32.is_multiple_of(3), 5u8.midpoint(8), i8::MIN.saturating_neg(), i8::MIN.wrapping_div(-1));
    println!("{:?} {:?} {}", 250u8.checked_next_multiple_of(100), 7u32.checked_next_multiple_of(5), i32::MIN.saturating_abs());
    println!("{:.9} {:.9} {:.9} {:.9} {:.9} {:.9}", 1.5f64.exp2(), 1e-10f64.exp_m1() * 1e10, 1e-10f64.ln_1p() * 1e10, (-2.0f64).asinh(), 2.0f64.acosh(), 0.5f64.atanh());
    println!("{} {} {}", 0.0f64.is_normal(), 'a'.is_ascii_graphic(), 'Q'.eq_ignore_ascii_case(&'q'));
    let mut m: BTreeMap<i32, String> = (1..6).map(|i| (i, i.to_string())).collect();
    for (_, s) in m.range_mut(2..4) { s.push('!'); } let mut hi = m.split_off(&4); println!("{m:?} {hi:?} {:?} {:?}", hi.remove_entry(&4), hi.get_key_value(&5)); m.append(&mut hi); println!("{m:?} {hi:?}");
    let mut s = BTreeSet::from([1, 5, 9]); let mut t = s.split_off(&5); t.append(&mut BTreeSet::from([2])); println!("{s:?} {t:?}");
    let mut d: VecDeque<i32> = (0..6).collect(); println!("{:?} {:?} {:?} {:?}", d.swap_remove_back(1), d.swap_remove_front(2), d.range(1..3).collect::<Vec<_>>(), d); d.resize(6, 7); println!("{:?} {d:?}", d.split_off(2));
    let (a, b) = (Cell::new(1), Cell::new(2)); a.swap(&b); a.update(|x| x * 10); println!("{} {}", a.get(), b.get());
    let r = RefCell::new(vec![1]); println!("{:?} {r:?}", r.replace_with(|v| { v.push(2); vec![v.len()] }));
    let mut o = Some(3); for x in o.iter_mut() { *x += 1; } let mut e: Result<i32, String> = Ok(1); if let Ok(x) = e.as_mut() { *x = 8; } println!("{o:?} {e:?} {:?}", Err::<i32, _>("x").expect_err("no"));
}
