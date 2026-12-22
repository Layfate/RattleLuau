// Maps and sets. A `HashMap`'s order is no one's business, so the keys get sorted.
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Cell {
    x: i32,
    y: i32,
}

#[derive(Debug, Default)]
struct Bag {
    items: HashMap<String, u32>,
}

impl Bag {
    fn add(&mut self, name: &str, n: u32) -> u32 {
        let count = self.items.entry(name.to_string()).or_insert(0);
        *count += n;
        *count
    }
}

fn main() {
    let mut m: HashMap<String, i32> = HashMap::new();
    m.insert("a".into(), 1);
    println!("{:?} {:?}", m.insert("a".into(), 2), m.insert("b".into(), 3));
    println!("{:?} {:?} {}", m.get("a"), m.get("z"), m["b"]);
    if let Some(x) = m.get_mut("a") {
        *x += 10;
    }
    *m.entry("c".into()).or_default() += 5;
    m.entry("a".into()).and_modify(|x| *x *= 2).or_insert(0);
    let mut keys: Vec<_> = m.iter().map(|(k, v)| format!("{k}={v}")).collect();
    keys.sort();
    println!("{keys:?} {}", m.len());
    for (_, v) in m.iter_mut() {
        *v += 1;
    }
    for v in m.values_mut() {
        *v += 1;
    }
    let mut total = 0;
    for (k, v) in &m {
        total += v + k.len() as i32;
    }
    println!("{total} {}", m.values().sum::<i32>());
    println!("{:?} {:?} {}", m.remove("a"), m.remove("a"), m.contains_key("a"));
    m.retain(|_, v| *v > 5);
    println!("{m:?}");
    let mut cells: HashMap<Cell, Vec<&str>> = HashMap::new();
    cells.entry(Cell { x: 1, y: 2 }).or_default().push("p");
    cells.entry(Cell { x: 1, y: 2 }).or_default().push("q");
    cells.entry(Cell { x: 2, y: 1 }).or_insert_with(Vec::new).push("r");
    let mut all: Vec<_> = cells.into_iter().collect();
    all.sort();
    println!("{all:?}");
    let mut bag = Bag::default();
    bag.add("gem", 2);
    println!("{} {bag:?}", bag.add("gem", 3));
    let counts = "mississippi".chars().fold(BTreeMap::new(), |mut m, c| {
        *m.entry(c).or_insert(0) += 1;
        m
    });
    println!("{counts:?}");
    println!("{:?} {:?}", counts.first_key_value(), counts.keys().rev().collect::<String>());
    let mut b = BTreeMap::from([(3, "c"), (1, "a"), (2, "b")]);
    b.insert(0, "z");
    println!("{b:?} {:?} {:?}", b.remove(&2), b.get(&2));
    println!("{:?}", b.range(1..).collect::<Vec<_>>());
    let a: HashSet<i32> = [1, 2, 3].into_iter().collect();
    let c: HashSet<i32> = HashSet::from([2, 3, 4]);
    let mut both: Vec<_> = a.intersection(&c).copied().collect();
    both.sort();
    let mut either: Vec<_> = a.union(&c).collect();
    either.sort();
    println!("{both:?} {either:?} {}", a.contains(&1));
    let mut seen = HashSet::new();
    println!("{} {} {}", seen.insert((1, 'a')), seen.insert((1, 'a')), seen.len());
    let s: BTreeSet<&str> = ["b", "a", "b"].into();
    println!("{s:?} {:?}", s.iter().next());
    let mut q = VecDeque::new();
    q.push_back(1);
    q.push_back(2);
    q.push_front(0);
    println!("{q:?} {:?} {:?} {}", q.pop_front(), q.back(), q.len());
    while let Some(x) = q.pop_front() {
        if x < 4 {
            q.push_back(x * 2);
        }
        print!("{x} ");
    }
    println!();
    let mut floats: HashMap<u8, f64> = HashMap::new();
    floats.insert(1, 1.0);
    println!("{floats:?} {:?}", floats.get(&1).copied().unwrap_or(0.0));
    let grouped = [1, 2, 3, 4].iter().fold(HashMap::<bool, Vec<i32>>::new(), |mut m, x| {
        m.entry(x % 2 == 0).or_default().push(*x);
        m
    });
    println!("{:?} {:?}", grouped[&true], grouped[&false]);
}
