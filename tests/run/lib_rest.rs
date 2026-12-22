// What the other library programs leave out.
use std::cell::{Cell, RefCell};
use std::collections::*;
use std::error::Error;
use std::fmt::{self, Write as _};
use std::ops::{BitAnd, BitOr, BitXor, Deref, DerefMut, Not};
use std::rc::Rc;

fn text(x: impl AsRef<str>) -> usize {
    x.as_ref().len()
}

fn bits<T: Copy + BitAnd<Output = T> + BitOr<Output = T> + BitXor<Output = T> + Not<Output = T>>(a: T, b: T) -> [T; 4] {
    [a & b, a | b, a ^ b, !a]
}

fn all<T: Clone + PartialEq + PartialOrd + Ord + Default + fmt::Debug>(a: T, b: T) {
    let c = a.clone();
    println!("{:?} {} {} {:?} {:?} {:?}", c, a == c, a != b, a.cmp(&b), a.partial_cmp(&b), T::default());
    println!("{} {} {} {} {:?}", a < b, a <= b, a > b, a >= b, a.max(b));
}

struct Meters(Vec<f64>);
impl Deref for Meters {
    type Target = Vec<f64>;
    fn deref(&self) -> &Vec<f64> {
        &self.0
    }
}
impl DerefMut for Meters {
    fn deref_mut(&mut self) -> &mut Vec<f64> {
        &mut self.0
    }
}

struct Celsius(f64);
struct Kelvin(f64);
impl From<Celsius> for Kelvin {
    fn from(c: Celsius) -> Self {
        Kelvin(c.0 + 273.15)
    }
}
struct Even(u32);
impl TryFrom<u32> for Even {
    type Error = String;
    fn try_from(n: u32) -> Result<Self, String> {
        if n % 2 == 0 { Ok(Even(n)) } else { Err(format!("{n} is odd")) }
    }
}

fn fails(n: i32) -> Result<i32, Box<dyn Error>> {
    match n {
        0 => Err("text".into()),
        1 => Err(String::from("owned").into()),
        2 => Ok("x1".parse::<i32>()?),
        3 => Err(Box::new("1.x".parse::<f64>().unwrap_err())),
        4 => Err(fmt::Error.into()),
        _ => Ok(n),
    }
}

fn main() {
    println!("{} {} {}", text("ab"), text(String::from("abc")), text(&String::new()));
    println!("{:?} {:?}", bits(true, false), bits(12u8, 10));
    all((1,), (2,));
    all((1, 'a'), (1, 'b'));
    all((1, 'a', true), (1, 'a', false));
    all((1, 2, 3, "x".to_string()), (1, 2, 3, "y".to_string()));
    all((1, 2, 3, 4, None), (1, 2, 3, 4, Some(5)));
    all((1, 2, 3, 4, 5, ()), (1, 2, 3, 4, 5, ()));
    all((1, 2, 3, 4, 5, 6, [1, 2]), (1, 2, 3, 4, 5, 6, [1, 3]));
    all((1, 2, 3, 4, 5, 6, 7, vec![1]), (1, 2, 3, 4, 5, 6, 7, vec![]));
    all(vec![Some(1), None], vec![Some(1), Some(0)]);
    all(Box::new(4), Box::new(3));
    all('x', 'y');
    all("abc", "abd");
    all(String::from("b"), String::from("a"));
    all(true, false);
    all(BTreeSet::from([1, 2]), BTreeSet::from([1, 3]));
    all(Rc::new(1), Rc::new(2));
    all(Some(Some(1)), Some(None));
    all(Ok::<i32, String>(1).ok(), None);
    println!("{:?}", HashSet::from([(1, 2, 3), (1, 2, 4), (1, 2, 3)]).len());
    println!("{:?}", HashSet::from([(1, 2, 3, 'a'), (1, 2, 3, 'b')]).contains(&(1, 2, 3, 'b')));

    let mut m = Meters(vec![1.0]);
    m.push(2.5);
    m[0] = 4.0;
    println!("{} {:?} {}", m.len(), m.iter().sum::<f64>(), m.contains(&2.5));
    let k: Kelvin = Celsius(1.0).into();
    println!("{:.2}", k.0);
    let e: Result<Even, _> = 3u32.try_into();
    println!("{:?} {}", e.map(|e| e.0), Even::try_from(4).unwrap().0);
    for i in 0..6 {
        match fails(i) {
            Ok(n) => println!("ok {n}"),
            Err(e) => println!("{e} / {}", e.to_string().len()),
        }
    }
    println!("{:?}", u8::try_from('é').map_err(|e| e.to_string()));
    println!("{:?} {:?}", u8::try_from('中').map_err(|e| e.to_string()), char::try_from(65u32));
    println!("{:?}", "".parse::<i32>().map_err(|e| e.kind().clone()));

    let mut out = String::new();
    out.write_char('a').unwrap();
    write!(out, "{}-{:>3}", 1, 2).unwrap();
    writeln!(out).unwrap();
    println!("{out:?}");
    out.make_ascii_lowercase();
    println!("{} {:?}", out.trim_end(), "xay".trim_matches(&['x', 'y']));
    println!("{:?}", "a-b_c".split(&['-', '_'][..]).collect::<Vec<_>>());
    println!("{:?} {}", "a b".replace(&String::from(" "), "_"), "Q".chars().all(|c| c.is_ascii_alphanumeric()));
    println!("{} {:?}", 'Q'.to_ascii_lowercase(), String::from_utf8_lossy(&[104, 105]));
    println!("{:?} {:?}", true.then(|| 1), false.then_some(1));
    let b: Box<str> = String::from("box").into_boxed_str();
    println!("{b} {:?}", b.len());
    println!("{:?}", b.into_string());
    println!("{:?} {:?}", Rc::from(vec![1, 2]) as Rc<[i32]>, Some(5).map(Cell::from));
    println!("{:?} {:?}", RefCell::new(5), Rc::new(RefCell::new("x")));
    let (mut a, mut b) = (5, "s");
    println!("{:?} {:?}", &mut a, &mut b);

    let v = [1, 2, 3, 4];
    println!("{:?}", v.iter().try_for_each(|x| if *x < 3 { Ok(()) } else { Err(*x) }));
    println!("{} {} {}", v.iter().le(&[2]), v.iter().gt(&[1, 2]), v.iter().ge(&[1, 2, 3, 4]));
    println!("{:?} {:?}", v.iter().nth_back(1), std::iter::zip(v, "ab".chars()).collect::<Vec<_>>());
    println!("{:?}", std::iter::repeat_n("z", 3).collect::<String>());
    println!("{:?}", ["1", "2"].iter().map(|s| s.parse::<i32>()).product::<Result<i32, _>>());
    println!("{:?}", [Some(2), None].into_iter().product::<Option<i32>>());
    println!("{:?}", [Ok(()), Err("no")].into_iter().collect::<Result<(), &str>>());
    let (mut x, mut y) = (vec![1, 2], [3, 4]);
    for i in &mut x {
        *i += 1;
    }
    for i in &mut y {
        *i *= 2;
    }
    for i in x.iter_mut().chain(y.iter_mut()) {
        *i -= 1;
    }
    for i in x.as_slice() {
        print!("{i} ");
    }
    println!("{x:?} {y:?} {}", y.as_slice().len());
    y.clone_from_slice(&x);
    println!("{y:?} {:?}", v[1..].to_owned());
    println!("{:?}", Err::<i32, _>("bad").inspect_err(|e| println!("saw {e}")).or(Ok::<_, ()>(1)));
    println!("{:?} {:?}", Ok::<&i32, ()>(&1).copied(), Ok::<_, ()>(3).inspect(|x| println!("saw {x}")));
    println!("{:?} {:?}", ('a'..='e').rev().collect::<String>(), ('a'..'e').step_by(2).collect::<Vec<_>>());
    let mut r = 'a'..'d';
    println!("{:?} {:?} {:?} {:?}", r.next(), r.next_back(), r, ('x'..='z').clone().next_back());

    let mut m: BTreeMap<i32, &str> = (1..=5).zip(["a", "b", "c", "d", "e"]).collect();
    println!("{:?} {:?}", m.range(2..4).collect::<Vec<_>>(), m.range(..2).count());
    println!("{:?} {}", m.range(..=2).last(), m.range(..).count());
    for x in m.values_mut() {
        *x = &x[..0];
    }
    for (k, v) in &m {
        print!("{k}{v} ");
    }
    println!("{} {:?}", m.len(), m.into_iter().map(|(k, _)| k).sum::<i32>());
    let (a, b) = (BTreeSet::from([1, 2, 3]), BTreeSet::from([2, 3, 4]));
    println!("{:?} {:?} {:?} {:?}", &a | &b, &a & &b, &a - &b, &a ^ &b);
    println!("{} {} {:?}", a.is_superset(&b), a.is_disjoint(&b), a.get(&2));
    let mut c = a.clone();
    c.extend(b);
    c.retain(|x| x % 2 == 0);
    println!("{c:?} {:?} {:?} {}", c.take(&2), c.pop_last(), c.len());
    for x in &a {
        print!("{x} ");
    }
    println!("{}", a.into_iter().map(|x| x * 2).sum::<i32>());

    let (a, b) = (HashSet::from([1, 2, 3]), HashSet::from([2, 3, 4]));
    let sorted = |s: HashSet<i32>| s.into_iter().collect::<BTreeSet<_>>();
    println!("{:?} {:?}", sorted(&a | &b), sorted(&a & &b));
    println!("{:?} {:?} {}", sorted(&a - &b), sorted(&a ^ &b), a == HashSet::from([3, 2, 1]));
    println!("{:?} {} {:?}", a.get(&1), a.is_superset(&HashSet::from([1])), HashSet::from(['q']));
    let mut c = a.clone();
    c.extend([9]);
    println!("{} {} {}", c.iter().sum::<i32>(), (&c).into_iter().count(), c.drain().max().unwrap());
    println!("{} {}", c.is_empty(), HashSet::<i32>::default().len());
    let mut m: HashMap<&str, Vec<i32>> = HashMap::with_capacity(4);
    m.entry("a").or_default().push(1);
    println!("{:?}", m.entry("b").key());
    println!("{:?}", m.clone());
    for (_, v) in &mut m {
        v.push(2);
    }
    for (k, v) in &m {
        println!("{k} {v:?}");
    }

    let mut h: BinaryHeap<(u32, char)> = BinaryHeap::new();
    for (i, c) in "the quick brown fox jumps".chars().enumerate() {
        h.push((i as u32 * 7 % 5, c));
    }
    println!("{h:?}");
    println!("{:?} {:?} {h:?}", h.pop(), h.pop());
    h.extend([(3, 'z'), (0, 'y'), (9, 'x')]);
    println!("{h:?}");
    h.retain(|(n, _)| n % 2 == 1);
    println!("{h:?} {}", h.iter().count());
    let mut g: BinaryHeap<(u32, char)> = (0..9u32).map(|i| (i * i % 7, 'k')).collect();
    println!("{g:?}");
    g.append(&mut h);
    println!("{g:?} {} {:?}", h.is_empty(), g.clone().into_sorted_vec());
    println!("{:?} {:?}", g.clone().into_vec().len(), g.into_iter().map(|x| x.0).collect::<Vec<_>>());

    let mut q: VecDeque<i32> = (1..=6).collect();
    q.rotate_right(2);
    q.swap(0, 1);
    q.iter_mut().for_each(|x| *x *= 10);
    if let Some(x) = q.front_mut() {
        *x += 1;
    }
    println!("{q:?} {:?} {:?}", q.drain(1..3).collect::<Vec<_>>(), q.clone() == q);
    let mut p = VecDeque::from([7]);
    p.append(&mut q);
    p.make_contiguous().sort();
    for x in &p {
        print!("{x} ");
    }
    println!("{:?} {}", Vec::from(p), q.len());
}
