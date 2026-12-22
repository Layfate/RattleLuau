//# mismatch
fn main() { let x: i32 = "a"; }
//# wrong argument
fn f(x: &str) {}
fn main() { f(5); }
//# missing return
fn f() -> i32 { 5; }
fn main() { f(); }
//# argument count
fn f(x: i32) {}
fn main() { f(1, 2); }
//# mixed numbers
fn main() { let a: i32 = 1; let b: f64 = 2.0; println!("{}", a + b); }
//# no method
fn main() { let v = vec![1]; v.pussh(2); }
//# no field
struct P { health: i32 }
fn main() { let p = P { health: 1 }; println!("{}", p.helth); }
//# field missing
struct P { a: i32, b: i32 }
fn main() { let p = P { a: 1 }; }
//# trait missing
struct P;
fn show<T: std::fmt::Display>(x: T) {}
fn main() { show(P); }
//# debug missing
struct P;
fn main() { println!("{:?}", P); }
//# not mut
fn main() { let x = 1; x += 1; }
//# not mut list
fn main() { let v = Vec::new(); v.push(1); }
//# unknown type
fn main() { let v = Vec::new(); }
//# if without else
fn main() { let x = if true { 1 }; }
//# question mark
fn f() -> i32 { let x: Option<i32> = None; x? }
fn main() { f(); }
//# big literal
fn main() { let x: u8 = 300; }
//# not a function
fn main() { let x = 5; x(); }
//# compare
fn main() { let a = 5; if a == "5" {} }
//# two errors at once
fn a() { let x: i32 = true; }
fn b() { let y: bool = 1; }
fn main() {}
//# order of numbered variants with fields
#[repr(u8)]
#[derive(PartialEq, PartialOrd)]
enum E { A(i32) = 2, B = 1 }
fn main() {}
