use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt::Debug;
use std::rc::Rc;

trait Component: Debug { fn update(&mut self, dt: f64) -> bool; fn name(&self) -> &str { "component" } fn boxed(self) -> Box<dyn Component> where Self: Sized + 'static { Box::new(self) } }
#[derive(Debug)] struct Timer { left: f64, label: String }
#[derive(Debug)] struct Spin { angle: f64, speed: f64, turns: u32 }
impl Component for Timer { fn update(&mut self, dt: f64) -> bool { self.left -= dt; self.left > 0.0 } fn name(&self) -> &str { &self.label } }
impl Component for Spin { fn update(&mut self, dt: f64) -> bool { self.angle += self.speed * dt; while self.angle >= 360.0 { self.angle -= 360.0; self.turns += 1; } true } }

#[derive(Default)]
struct World { next: u32, parts: HashMap<u32, Vec<Box<dyn Component>>>, dead: Vec<(u32, String)> }
impl World {
    fn spawn<I>(&mut self, parts: I) -> u32 where I: IntoIterator<Item = Box<dyn Component>> { let id = self.next; self.next += 1; self.parts.entry(id).or_default().extend(parts); id }
    fn tick(&mut self, dt: f64) {
        let dead = &mut self.dead;
        for (id, parts) in self.parts.iter_mut() { parts.retain_mut(|p| { let live = p.update(dt); if !live { dead.push((*id, p.name().to_string())); } live }); }
        self.parts.retain(|_, p| !p.is_empty());
    }
}
struct Signal<T> { next: Cell<usize>, handlers: RefCell<Vec<(usize, Rc<dyn Fn(&T)>)>> }
impl<T> Signal<T> {
    fn new() -> Rc<Self> { Rc::new(Signal { next: Cell::new(0), handlers: RefCell::default() }) }
    fn connect(self: &Rc<Self>, f: impl Fn(&T) + 'static) -> impl FnOnce() where T: 'static {
        let id = self.next.replace(self.next.get() + 1);
        self.handlers.borrow_mut().push((id, Rc::new(f)));
        let me = Rc::clone(self);
        move || me.handlers.borrow_mut().retain(|(i, _)| *i != id)
    }
    fn fire(&self, v: T) { let all: Vec<_> = self.handlers.borrow().iter().map(|(_, h)| h.clone()).collect(); for h in all { h(&v) } }
}
#[derive(Debug)]
struct Node { value: i32, children: Vec<Rc<RefCell<Node>>> }
impl Node { fn new(value: i32) -> Rc<RefCell<Node>> { Rc::new(RefCell::new(Node { value, children: vec![] })) } fn sum(&self) -> i32 { self.value + self.children.iter().map(|c| c.borrow().sum()).sum::<i32>() } }
#[derive(Debug)]
enum List<T> { Nil, Cons(T, Box<List<T>>) }
use List::{Cons, Nil};
impl<T: Copy + PartialOrd> List<T> {
    fn push(self, v: T) -> Self { Cons(v, Box::new(self)) }
    fn insert_sorted(&mut self, v: T) { match self { Cons(x, rest) if *x < v => rest.insert_sorted(v), _ => { let old = std::mem::replace(self, Nil); *self = Cons(v, Box::new(old)); } } }
    fn len(&self) -> usize { let mut n = 0; let mut at = self; while let Cons(_, next) = at { n += 1; at = next; } n }
    fn double(&mut self) where T: std::ops::Add<Output = T> { let mut at = self; while let Cons(v, next) = at { *v = *v + *v; at = next; } }
}
#[derive(Debug, Default)]
struct Tree { root: Option<Box<Leaf>>, size: usize }
#[derive(Debug)]
struct Leaf { key: i32, left: Option<Box<Leaf>>, right: Option<Box<Leaf>> }
impl Tree {
    fn insert(&mut self, key: i32) -> bool {
        let mut at = &mut self.root;
        while let Some(leaf) = at { match key.cmp(&leaf.key) { std::cmp::Ordering::Less => at = &mut leaf.left, std::cmp::Ordering::Greater => at = &mut leaf.right, _ => return false } }
        *at = Some(Box::new(Leaf { key, left: None, right: None })); self.size += 1; true
    }
    fn walk(&self) -> Vec<i32> { fn go(l: &Option<Box<Leaf>>, out: &mut Vec<i32>) { if let Some(l) = l { go(&l.left, out); out.push(l.key); go(&l.right, out); } } let mut out = Vec::with_capacity(self.size); go(&self.root, &mut out); out }
    fn depth(l: Option<&Leaf>) -> usize { l.map_or(0, |l| 1 + Self::depth(l.left.as_deref()).max(Self::depth(l.right.as_deref()))) }
}
fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C { move |x| g(f(x)) }
fn counter() -> impl FnMut() -> u32 { let mut n = 0; move || { n += 1; n } }
fn apply_n(f: &mut dyn FnMut() -> u32, n: usize) -> Vec<u32> { (0..n).map(|_| f()).collect() }
fn main() {
    let mut w = World::default();
    let a = w.spawn([Timer { left: 1.0, label: "fuse".into() }.boxed(), Spin { angle: 0.0, speed: 500.0, turns: 0 }.boxed()]);
    let b = w.spawn(vec![Timer { left: 0.5, label: "blink".into() }.boxed()]);
    for _ in 0..4 { w.tick(0.3); }
    println!("{a} {b} {:?} {:?}", w.dead, w.parts);
    let log = Rc::new(RefCell::new(String::new()));
    let sig = Signal::new();
    let l = log.clone();
    let off = sig.connect(move |x: &i32| l.borrow_mut().push_str(&format!("a{x} ")));
    let (l, s) = (Rc::clone(&log), sig.clone());
    let _keep = sig.connect(move |x| { l.borrow_mut().push_str(&x.to_string()); if *x > 1 { s.fire(x - 2); } });
    sig.fire(3); off(); sig.fire(1);
    println!("{}", log.borrow());
    let root = Node::new(1); let kid = Node::new(2);
    root.borrow_mut().children.push(kid.clone()); kid.borrow_mut().children.push(Node::new(3)); kid.borrow_mut().value *= 10;
    println!("{} {:?}", root.borrow().sum(), root);
    let mut list = Nil.push(5).push(3).push(1); list.insert_sorted(4); list.insert_sorted(9); list.double();
    println!("{} {list:?}", list.len());
    let mut t = Tree::default();
    println!("{:?}", [5, 2, 8, 2, 1, 9, 3].map(|k| t.insert(k)));
    println!("{:?} {} {}", t.walk(), t.size, Tree::depth(t.root.as_deref()));
    let f = compose(|x: i32| x + 1, |y| format!("<{y}>"));
    let mut c = counter();
    println!("{} {:?} {}", f(4), apply_n(&mut c, 3), c());
    let fns: [(&str, fn(f64) -> f64); 3] = [("sin", f64::sin), ("sq", |x| x * x), ("abs", f64::abs)];
    for (n, f) in fns { print!("{n}={:.3} ", f(-2.0)); }
    println!();
}
