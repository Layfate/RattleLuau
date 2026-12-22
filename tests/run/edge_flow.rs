// Control flow, shadowing and state that closures share.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Debug, Clone, Default, PartialEq)]
struct Stats { hp: i32, tags: Vec<String>, pos: (f64, f64), inner: Option<Box<Stats>> }
#[derive(Debug, Clone, PartialEq)]
enum State { Idle, Run { speed: i32, path: Vec<i32> }, Done(Result<i32, String>) }

impl State {
    fn step(self) -> State {
        match self {
            State::Idle => State::Run { speed: 1, path: vec![1, 2] },
            State::Run { path, .. } if path.is_empty() => State::Done(Err("no path".into())),
            State::Run { speed, mut path } => { let p = path.pop().unwrap(); if p == 1 { State::Done(Ok(speed)) } else { State::Run { speed: speed * 2, path } } }
            done @ State::Done(_) => done,
        }
    }
}
fn bump(s: &mut Stats) -> &mut i32 { s.hp += 1; &mut s.hp }
fn longest<'a>(a: &'a str, b: &'a str) -> &'a str { if a.len() >= b.len() { a } else { b } }
fn apply<F>(n: i32, f: F) -> i32 where F: Fn(i32) -> i32 { f(f(n)) }
fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C { move |x| g(f(x)) }
fn gcd(a: u64, b: u64) -> u64 { if b == 0 { a } else { gcd(b, a % b) } }

fn main() {
    let mut s = Stats { hp: 1, tags: vec!["a".into()], ..Default::default() };
    let before = s.clone();
    *bump(&mut s) *= 10;
    s.inner = Some(Box::new(before.clone()));
    if let Some(i) = &mut s.inner { i.tags.push("in".into()); i.pos.1 = 2.5; }
    if let Some(i) = s.inner.as_mut() { i.hp -= 5; }
    println!("{s:?}\n{before:?}");
    let Stats { hp, ref mut tags, .. } = s;
    tags.clear();
    println!("{hp} {}", s.tags.len());
    let mut st = State::Idle;
    for i in 0.. { let next = st.clone().step(); println!("{i} {next:?}"); if next == st { break; } st = next; }
    let x = 5; let x = { let x = x * 2; x + 1 }; { let x = "in"; print!("{x} "); } println!("{x}");
    let found = 'o: { for a in 1..10 { for b in a..10 { if a * a + b * b == 25 { break 'o Some((a, b)); } } } None };
    println!("{found:?}");
    let mut out = vec![];
    'a: for i in 0..4 { for j in 0..4 { if j == 2 { continue 'a; } if i == 3 { break 'a; } out.push(i * 10 + j); } }
    println!("{out:?}");
    let shared = Rc::new(RefCell::new(vec![1])); let count = Rc::new(Cell::new(0));
    let add = { let (s, c) = (shared.clone(), Rc::clone(&count)); move |x| { s.borrow_mut().push(x); c.set(c.get() + 1); } };
    add(2); add(3);
    println!("{:?} {} {}", shared, count.get(), Rc::ptr_eq(&shared, &shared.clone()));
    println!("{} {}", apply(3, |x| x * x), compose(|x: i32| x + 1, |y| format!("<{y}>"))(4));
    println!("{} {}", longest("ab", "abc"), gcd(48, 18));
    let mut memo: HashMap<u64, u64> = HashMap::new();
    fn fib(n: u64, memo: &mut HashMap<u64, u64>) -> u64 { if n < 2 { return n; } if let Some(v) = memo.get(&n) { return *v; } let v = fib(n - 1, memo) + fib(n - 2, memo); memo.insert(n, v); v }
    println!("{} {}", fib(70, &mut memo), memo.len());
    let mut v = vec![1, 2, 3, 4, 5, 6];
    let odd: Vec<i32> = v.iter().copied().filter(|x| *x % 2 == 1).collect(); v.retain(|x| *x % 2 == 0);
    println!("{odd:?} {v:?}");
    let mut arr = [[1, 2], [3, 4]];
    for row in &mut arr { for x in row.iter_mut() { *x *= 2; } row.reverse(); }
    let [[a, _], [.., d]] = arr;
    println!("{arr:?} {a} {d}");
    let t = (1, (2.5, "x")); let (n, (f, _)) = t; println!("{} {}", n as f64 + f, (t.1).1);
    let mut opt = Some(1); if let Some(ref mut n) = opt { *n += 1; } let took = opt.take(); println!("{opt:?} {took:?}"); println!("{:?}", opt.get_or_insert(7));
    let mut cur = Some(Box::new(Stats { hp: 1, inner: Some(Box::new(Stats { hp: 2, ..Default::default() })), ..Default::default() }));
    let mut sum = 0; while let Some(node) = cur { sum += node.hp; cur = node.inner; } println!("{sum}");
    let r: Result<i32, String> = (|| { let a: i32 = "4".parse().map_err(|_| "bad")?; if a > 3 { Err("big")?; } Ok(a) })(); println!("{r:?}");
    let b: Box<dyn Fn() -> i32> = (|n| Box::new(move || n))(4); println!("{}", b());
    let o: Option<usize> = (|| { let i = "a.b".find('.')?; Some(i + 1) })(); println!("{o:?} {}", (|a: i32, b: i32| a + b)(1, 2));
}
