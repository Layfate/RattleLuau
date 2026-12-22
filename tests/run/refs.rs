// References to fields, list items and plain variables, and shared state.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Debug, Clone, Default)]
struct Player {
    name: String,
    hp: i32,
    pos: (i32, i32),
    pet: Option<Box<Player>>,
}

fn heal(hp: &mut i32, by: i32) -> i32 {
    *hp += by;
    *hp
}

fn rename(name: &mut String) {
    name.push('!');
    *name = name.to_uppercase();
}

fn longest<'a>(a: &'a str, b: &'a str) -> &'a str {
    if a.len() >= b.len() { a } else { b }
}

fn pick<'a>(p: &'a mut Player, first: bool) -> &'a mut i32 {
    if first { &mut p.pos.0 } else { &mut p.hp }
}

fn strongest(all: &mut Vec<Player>) -> Option<&mut Player> {
    all.iter_mut().max_by_key(|p| p.hp)
}

fn replace(p: &mut Player) {
    *p = Player { name: "new".into(), hp: 1, ..Default::default() };
}

struct Node {
    value: i32,
    children: RefCell<Vec<Rc<Node>>>,
    parent: RefCell<Option<Rc<Node>>>,
}

struct Counter {
    hits: Cell<u32>,
    log: Rc<RefCell<Vec<String>>>,
}

impl Counter {
    fn hit(&self, by: &str) {
        self.hits.set(self.hits.get() + 1);
        self.log.borrow_mut().push(by.to_string());
    }
}

fn main() {
    let mut p = Player { name: "ann".into(), hp: 10, ..Default::default() };
    println!("{} {}", heal(&mut p.hp, 5), heal(&mut p.pos.1, 2));
    rename(&mut p.name);
    println!("{p:?}");
    let mut n = 1;
    heal(&mut n, 1);
    let r = &mut n;
    *r *= 10;
    heal(r, 1);
    println!("{n}");
    let mut v = vec![1, 2, 3];
    heal(&mut v[1], 40);
    let last = v.last_mut().unwrap();
    *last = 7;
    println!("{v:?}");
    *pick(&mut p, true) += 3;
    *pick(&mut p, false) = 0;
    println!("{p:?}");
    let mut all = vec![p.clone(), Player { hp: 50, ..p.clone() }];
    if let Some(best) = strongest(&mut all) {
        best.name = "best".into();
        best.pet = Some(Box::new(Player::default()));
    }
    if let Some(pet) = &mut all[1].pet {
        pet.hp = 3;
    }
    all[1].pet.as_mut().unwrap().name.push_str("cat");
    println!("{all:?}");
    replace(&mut all[0]);
    println!("{:?}", all[0]);
    let q = &all[0];
    println!("{} {}", q.name, longest(&q.name, "abcd"));
    let (a, b) = all.split_at(1);
    println!("{} {}", a[0].hp, b[0].hp);
    let taken = std::mem::take(&mut all[1].name);
    let old = std::mem::replace(&mut all[1].hp, 8);
    println!("{taken} {old} {:?} {}", all[1].name, all[1].hp);
    let shared = Rc::new(RefCell::new(vec![1]));
    let other = Rc::clone(&shared);
    other.borrow_mut().push(2);
    println!("{:?} {}", shared.borrow(), Rc::ptr_eq(&shared, &other));
    let c = Counter { hits: Cell::new(0), log: Rc::default() };
    let log = c.log.clone();
    c.hit("a");
    c.hit("b");
    println!("{} {:?}", c.hits.get(), log.borrow());
    let leaf = Rc::new(Node { value: 3, children: RefCell::new(vec![]), parent: RefCell::new(None) });
    println!("{:?}", leaf.parent.borrow().as_ref().map(|p| p.value));
    let branch = Rc::new(Node {
        value: 5,
        children: RefCell::new(vec![Rc::clone(&leaf)]),
        parent: RefCell::new(None),
    });
    *leaf.parent.borrow_mut() = Some(Rc::clone(&branch));
    println!("{:?}", leaf.parent.borrow().as_ref().map(|p| p.value));
    println!("{}", branch.children.borrow().iter().map(|c| c.value).sum::<i32>());
    let num = Rc::new(RefCell::new(5));
    *num.borrow_mut() += 1;
    let copy = *num.borrow();
    println!("{copy} {}", num.replace(9));
    let mut m: HashMap<&str, i32> = HashMap::new();
    heal(m.entry("k").or_insert(1), 4);
    println!("{m:?}");
    let mut arr = [[1, 2], [3, 4]];
    for row in arr.iter_mut() {
        for x in row.iter_mut() {
            heal(x, 1);
        }
    }
    let [first, _] = &mut arr;
    first[0] = 0;
    println!("{arr:?}");
    let mut pair = (1, String::from("s"));
    let (x, s) = &mut pair;
    *x += 1;
    s.push('t');
    println!("{pair:?}");
    let mut o = Some(1);
    if let Some(x) = o.as_mut() {
        heal(x, 5);
    }
    if let Some(ref mut x) = o {
        *x += 1;
    }
    println!("{o:?}");
}
