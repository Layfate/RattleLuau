//# empty
fn helper() {}
//# generic
pub fn first<T: Clone>(all: &[T]) -> T { all[0].clone() }
//# changes its argument
pub struct S { n: i32 }
pub fn grow(s: &mut S) { s.n += 1; }
//# gives a function
pub fn adder(n: i32) -> Box<dyn Fn(i32) -> i32> { Box::new(move |x| x + n) }
