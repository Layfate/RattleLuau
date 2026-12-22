#[derive(Debug, Clone, PartialEq)]
enum Shape { Dot, Line(Option<i32>), Poly { sides: Vec<u8>, name: Option<String> }, Pair(Box<Shape>, Option<Box<Shape>>) }
use Shape::*;
#[derive(Debug, Default)]
struct S { a: Option<Option<i32>>, list: Vec<Option<i32>>, pair: (Option<i32>, bool), nested: Option<Box<S>> }
fn bump(s: &mut Shape) -> &'static str {
    match s {
        Line(Some(n @ 1..=9)) => { *n += 1; "small" }
        Line(Some(n)) if *n < 0 => { *n = 0; "negative" }
        Line(slot @ None) => { *slot = Some(5); "filled" }
        Line(Some(n)) => { *n /= 2; "big" }
        Poly { sides, name: Some(name) } if sides.len() > 2 => { sides.pop(); name.push('!'); "poly" }
        Poly { sides, name } => { sides.push(9); *name = name.take().map(|n| n + "?").or(Some("new".into())); "other" }
        Pair(a, Some(b)) => { let r = bump(a); bump(b); r }
        Pair(a, b @ None) => { *b = Some(a.clone()); **a = Dot; "pair" }
        Dot => { *s = Line(None); "dot" }
    }
}
fn slices(v: &mut [Option<i32>]) -> i32 {
    match v {
        [Some(a), .., Some(b)] => { std::mem::swap(a, b); *a - *b }
        [first @ None, ..] => { *first = Some(1); -1 }
        [Some(x), ..] => { *x *= 2; *x }
        [] => 0,
    }
}
fn deep(s: &mut S) -> String {
    let mut out = String::new();
    if let S { a: Some(Some(x)), pair: (Some(y), true), .. } = s { *x += *y; *y = 0; out += &format!("both {x} {y};"); }
    if let S { a: Some(a @ None), .. } = s { *a = Some(1); out += "inner;"; }
    if let Some(Some(x)) = s.list.get_mut(1) { *x += 100; out += &format!("list {x};"); }
    if let [.., Some(x)] = s.list.as_mut_slice() { *x += 1; out += "or;"; }
    if let Some(S { nested: Some(inner), pair: (p, _), .. }) = s.nested.as_deref_mut() { *p = Some(7); inner.pair.1 = true; out += "nested;"; }
    while let Some(Some(n)) = s.list.last_mut() && *n > 0 { *n -= 60; out.push('.'); }
    out
}
fn first_word(t: (Option<&str>, Result<u8, String>)) -> String {
    match t { (Some(w @ ("a" | "b")), Ok(1 | 2)) => format!("{w}12"), (Some(w), Ok(_)) | (Some(w), Err(_)) if w.len() > 3 && { n_ok(w) } => w.to_uppercase(), (None, Err(e)) => e, (w, r) => format!("{w:?} {r:?}") }
}
fn n_ok(w: &str) -> bool { w != "nope" }
fn main() {
    let mut all = vec![Dot, Line(Some(3)), Line(Some(-3)), Line(None), Line(Some(50)), Poly { sides: vec![1, 2, 3], name: Some("tri".into()) }, Poly { sides: vec![1], name: None }, Poly { sides: vec![], name: Some("x".into()) }, Pair(Box::new(Line(Some(1))), Some(Box::new(Dot))), Pair(Box::new(Line(None)), None)];
    for _ in 0..2 { for s in all.iter_mut() { print!("{} ", bump(s)); } println!(); }
    println!("{all:?}");
    for mut v in [vec![Some(1), None, Some(9)], vec![None, Some(2)], vec![Some(4), None], vec![], vec![Some(3)]] { println!("{} {v:?}", slices(&mut v)); }
    let mut s = S { a: Some(Some(1)), list: vec![None, Some(20), Some(3)], pair: (Some(5), true), nested: Some(Box::new(S { nested: Some(Box::default()), ..S::default() })) };
    println!("{}", deep(&mut s)); println!("{s:?}");
    s.a = Some(None); s.list = vec![Some(1), None]; println!("{}", deep(&mut s)); println!("{s:?}");
    println!("{}", deep(&mut S::default()));
    for t in [(Some("a"), Ok(2)), (Some("b"), Ok(3)), (None, Err("bad".to_string())), (None, Ok(1))] { println!("{}", first_word(t)); }
}
