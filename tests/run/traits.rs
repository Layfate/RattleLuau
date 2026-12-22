// Traits, trait objects, default methods, operators and associated types.
use std::fmt;
use std::ops::{Add, AddAssign, Index, IndexMut, Mul, Neg, Sub};

trait Shape {
    const SIDES: u32;
    fn area(&self) -> f64;
    fn name(&self) -> String {
        format!("shape with {} sides", Self::SIDES)
    }
}

struct Square(f64);
struct Circle {
    r: f64,
}

impl Shape for Square {
    const SIDES: u32 = 4;
    fn area(&self) -> f64 {
        self.0 * self.0
    }
}

impl Shape for Circle {
    const SIDES: u32 = 0;
    fn area(&self) -> f64 {
        std::f64::consts::PI * self.r * self.r
    }
    fn name(&self) -> String {
        "circle".to_string()
    }
}

trait Animal {
    fn speak(&self) -> String;
    fn rename(&mut self, name: &str);
    fn twice(&self) -> String {
        format!("{0} {0}", self.speak())
    }
}

#[derive(Clone)]
struct Dog {
    name: String,
}

impl Animal for Dog {
    fn speak(&self) -> String {
        format!("{}: woof", self.name)
    }
    fn rename(&mut self, name: &str) {
        self.name = name.into();
    }
}

impl Animal for i32 {
    fn speak(&self) -> String {
        format!("number {self}")
    }
    fn rename(&mut self, name: &str) {
        *self = name.len() as i32;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Default)]
struct V2 {
    x: f64,
    y: f64,
}

impl Add for V2 {
    type Output = V2;
    fn add(self, o: V2) -> V2 {
        V2 { x: self.x + o.x, y: self.y + o.y }
    }
}
impl Sub for V2 {
    type Output = V2;
    fn sub(self, o: V2) -> V2 {
        V2 { x: self.x - o.x, y: self.y - o.y }
    }
}
impl Mul<f64> for V2 {
    type Output = V2;
    fn mul(self, k: f64) -> V2 {
        V2 { x: self.x * k, y: self.y * k }
    }
}
impl Mul<V2> for f64 {
    type Output = V2;
    fn mul(self, v: V2) -> V2 {
        v * self
    }
}
impl Neg for V2 {
    type Output = V2;
    fn neg(self) -> V2 {
        V2 { x: -self.x, y: -self.y }
    }
}
impl AddAssign for V2 {
    fn add_assign(&mut self, o: V2) {
        self.x += o.x;
        self.y += o.y;
    }
}
impl fmt::Display for V2 {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "<{}, {}>", self.x, self.y)
    }
}

struct Grid {
    w: usize,
    cells: Vec<i32>,
}
impl Index<(usize, usize)> for Grid {
    type Output = i32;
    fn index(&self, (x, y): (usize, usize)) -> &i32 {
        &self.cells[y * self.w + x]
    }
}
impl IndexMut<(usize, usize)> for Grid {
    fn index_mut(&mut self, (x, y): (usize, usize)) -> &mut i32 {
        &mut self.cells[y * self.w + x]
    }
}

trait Stack {
    type Item;
    fn put(&mut self, x: Self::Item);
    fn take(&mut self) -> Option<Self::Item>;
}
struct List<T>(Vec<T>);
impl<T> Stack for List<T> {
    type Item = T;
    fn put(&mut self, x: T) {
        self.0.push(x);
    }
    fn take(&mut self) -> Option<T> {
        self.0.pop()
    }
}
fn fill<S: Stack<Item = i32>>(s: &mut S, n: i32) -> i32 {
    for i in 0..n {
        s.put(i * i);
    }
    let mut sum = 0;
    while let Some(x) = s.take() {
        sum += x;
    }
    sum
}

fn show_all(all: &[Box<dyn Animal>]) {
    for a in all {
        println!("{} / {}", a.speak(), a.twice());
    }
}

fn total<S: Shape>(shapes: &[S]) -> f64 {
    shapes.iter().map(|s| s.area()).sum()
}

struct Countdown(u32);
impl Iterator for Countdown {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        if self.0 == 0 {
            return None;
        }
        self.0 -= 1;
        Some(self.0)
    }
}

fn largest<T: PartialOrd + Copy>(all: &[T]) -> T {
    let mut best = all[0];
    for &x in all {
        if x > best {
            best = x;
        }
    }
    best
}

fn main() {
    println!("{} {}", Square(2.0).name(), Square(3.0).area());
    println!("{} {:.3} {}", Circle { r: 1.0 }.name(), Circle { r: 2.0 }.area(), Circle::SIDES);
    println!("{}", total(&[Square(1.0), Square(2.0)]));
    let mut all: Vec<Box<dyn Animal>> = vec![Box::new(Dog { name: "Rex".into() }), Box::new(5)];
    show_all(&all);
    for a in all.iter_mut() {
        a.rename("Fido");
    }
    show_all(&all);
    let mut d = Dog { name: "A".into() };
    let r: &mut dyn Animal = &mut d;
    r.rename("B");
    println!("{}", d.speak());
    let mut n = 1;
    {
        let r: &mut dyn Animal = &mut n;
        r.rename("four");
    }
    println!("{n}");
    let (a, b) = (V2 { x: 1.0, y: 2.0 }, V2 { x: 0.5, y: -1.0 });
    let mut c = a + b * 2.0 - -a;
    c += 0.5 * b;
    println!("{c} {:?} {} {}", V2::default(), a < b, a == a);
    println!("[{:>12}] [{:<12}]", format!("{a}"), a.to_string());
    let mut g = Grid { w: 3, cells: vec![0; 9] };
    g[(1, 2)] = 5;
    g[(0, 0)] += 7;
    println!("{} {} {:?}", g[(1, 2)], g[(0, 0)], g.cells);
    println!("{}", fill(&mut List(vec![]), 5));
    println!("{:?}", Countdown(5).filter(|x| x % 2 == 0).collect::<Vec<_>>());
    for x in Countdown(3) {
        print!("{x} ");
    }
    println!();
    println!("{} {} {}", largest(&[1, 5, 3]), largest(&[1.5, 0.5]), largest(&['a', 'z', 'b']));
}
