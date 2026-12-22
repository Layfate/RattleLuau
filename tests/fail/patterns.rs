//# enum
enum E { A, B(i32), C { x: bool } }
fn f(e: E) -> i32 { match e { E::A => 1, E::C { x: true } => 2, E::B(_) => 3 } }
fn main() { f(E::A); }
//# integer
fn main() { match 5u8 { 0..=9 => {} 11.. => {} } }
//# tuple
fn main() { match (true, Some(1)) { (true, _) => {} (false, None) => {} } }
//# list
fn main() { let v = [1, 2]; match &v[..] { [] => {} [a, b, ..] => {} } }
//# let
fn main() { let Some(x) = Some(1); }
//# text
fn main() { match "a" { "a" => {} } }
//# field
struct P { a: i32, b: i32 }
fn main() { let P { a } = P { a: 1, b: 2 }; }
