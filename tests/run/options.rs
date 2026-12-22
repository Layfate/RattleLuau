// `None` inside of lists, maps and other options.
use std::collections::HashMap;

fn find(v: &[Option<i32>], at: usize) -> Option<Option<i32>> {
    v.get(at).copied()
}

fn deep(n: i32) -> Option<Option<Option<i32>>> {
    match n {
        0 => None,
        1 => Some(None),
        2 => Some(Some(None)),
        n => Some(Some(Some(n))),
    }
}

fn main() {
    let mut v: Vec<Option<i32>> = vec![Some(1), None, Some(3), None];
    println!("{} {v:?}", v.len());
    v.push(None);
    v.insert(1, None);
    println!("{} {v:?}", v.len());
    println!("{:?} {:?} {:?}", find(&v, 0), find(&v, 1), find(&v, 50));
    println!("{:?} {:?}", v.pop(), v.pop());
    let mut some = 0;
    for x in &v {
        match x {
            Some(n) => some += n,
            None => some += 100,
        }
    }
    println!("{some}");
    for x in v.iter_mut() {
        if x.is_none() {
            *x = Some(7);
        } else {
            *x = None;
        }
    }
    println!("{v:?}");
    let flat: Vec<i32> = v.iter().flatten().copied().collect();
    println!("{flat:?} {}", v.iter().filter(|x| x.is_none()).count());
    for n in 0..4 {
        let d = deep(n);
        println!("{d:?} {} {:?}", d.is_some(), d.flatten());
        match d {
            None => println!("nothing"),
            Some(None) => println!("one"),
            Some(Some(None)) => println!("two"),
            Some(Some(Some(n))) => println!("three {n}"),
        }
    }
    let mut m: HashMap<i32, Option<i32>> = HashMap::new();
    m.insert(1, None);
    m.insert(2, Some(5));
    println!("{:?} {:?} {:?} {}", m.get(&1), m.get(&2), m.get(&3), m.len());
    println!("{} {}", m.contains_key(&1), m.contains_key(&3));
    println!("{:?} {:?}", m.insert(1, Some(3)), m.remove(&1));
    let units: Vec<()> = vec![(), (), ()];
    println!("{} {units:?}", units.len());
    let mut slot = Some(3);
    let taken = slot.take();
    let old = slot.replace(9);
    println!("{slot:?} {taken:?} {old:?}");
    *slot.get_or_insert(1) += 1;
    println!("{slot:?}");
    let all: Option<Vec<i32>> = vec![Some(1), Some(2)].into_iter().collect();
    let none: Option<Vec<i32>> = vec![Some(1), None].into_iter().collect();
    println!("{all:?} {none:?}");
    let mut opt: Option<Option<i32>> = Some(None);
    if let Some(inner) = &mut opt {
        *inner = Some(4);
    }
    println!("{opt:?}");
    if let Some(Some(n)) = opt.as_mut() {
        *n += 1;
    }
    println!("{opt:?} {:?}", opt.unwrap());
}
