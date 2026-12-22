//# variable
fn main() { let count = 1; println!("{}", cuont); }
//# function
fn main() { helo(); }
//# type
fn main() { let x: Strin = 1; }
//# variant
enum Color { Red, Green }
fn main() { let c = Color::Gren; }
//# module
use foo::Bar;
fn main() {}
//# module file
mod missing_file;
fn main() {}
//# twice
fn a() {}
fn a() {}
fn main() {}
//# trait item missing
trait T { fn f(&self); fn g(&self); }
struct S;
impl T for S { fn f(&self) {} }
fn main() {}
//# macro
fn main() { prinln!("a"); }
//# trait function with another type
trait T { fn f(&self, x: i32) -> bool; }
struct S;
impl T for S { fn f(&self, x: String) -> bool { true } }
fn main() {}
//# trait function with another result
trait T<A> { fn f(&self) -> Option<A>; }
struct S;
impl T<i32> for S { fn f(&self) -> Option<u32> { None } }
fn main() {}
//# trait function without self
trait T { fn f(&self); }
struct S;
impl T for S { fn f() {} }
fn main() {}
//# trait function with fewer parameters
trait T { fn f(&self, a: i32, b: i32); }
struct S;
impl T for S { fn f(&self, a: i32) {} }
fn main() {}
//# trait function with a new bound
trait T { fn f<A>(&self, a: A); }
struct S;
impl T for S { fn f<A: Copy>(&self, a: A) {} }
fn main() {}
//# trait function that changes itself
trait T { fn f(&self); }
struct S;
impl T for S { fn f(&mut self) {} }
fn main() {}
//# supertrait
use std::cmp::Ordering;
#[derive(PartialEq, Eq)]
struct S;
impl Ord for S { fn cmp(&self, o: &S) -> Ordering { Ordering::Equal } }
fn main() {}
//# associated type's bound
trait T { type A: Copy; }
struct S;
impl T for S { type A = String; }
fn main() {}
//# trait constant
trait T { const N: i32; }
struct S;
impl T for S {}
fn main() {}
