#[derive(Debug)] enum E { A, B(i32), C{x:i32} } #[derive(Debug)] struct U;
fn main(){ println!("{:>8?}|{:>8?}|{:>8?}|{:>8?}|{:>8?}|{:>8?}|{:>8?}|{:>8?}", E::A, U, E::B(1), E::C{x:2}, 'a', "s", true, ());
 println!("{:>8?}|{:>8?}|{:>8?}", None::<i32>, std::cmp::Ordering::Less, Some("a")); 
 println!("{:>8?}|{:>8?}|{:>12?}", std::fmt::Error, "x".parse::<bool>(), "300".parse::<u8>()); 
 println!("{:?} {:?} {:?}", i8::try_from(-200i32).map_err(|e|e.to_string()), u8::try_from(-1i32), char::try_from(0xD800u32).map_err(|e|e.to_string())); }
