//# async
async fn f() {}
fn main() {}
//# unsafe
fn main() { unsafe { } }
//# threads
fn main() { std::thread::spawn(|| {}); }
//# i128
fn main() { let x: i128 = 1; }
//# drop
struct S;
impl Drop for S { fn drop(&mut self) {} }
fn main() {}
//# macro_rules
macro_rules! m { () => {} }
fn main() {}
//# past 2^53
fn main() { let x: u64 = 9007199254740993; }
//# i64 max
fn main() { let x = i64::MAX; }
//# weak
use std::rc::Weak;
fn main() {}
//# sub-slices to change
fn main() { let mut v = vec![1, 2, 3]; let (a, b) = v.split_at_mut(1); }
//# attribute
#[no_mangle]
fn main() {}
//# files
fn main() { let t = std::fs::read_to_string("a"); }
//# thread_local
thread_local! { static N: i32 = 5; }
fn main() {}
