// Options in options, shadowed traits, generic dispatch and maps in order.
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fmt::{self, Debug, Display};

trait Shape { fn area(&self) -> f64; fn name(&self) -> String { format!("shape of {:.1}", self.area()) } }
#[derive(Debug, Clone, PartialEq)] struct Sq(f64);
#[derive(Debug, Clone, PartialEq)] struct Ci { r: f64 }
impl Shape for Sq { fn area(&self) -> f64 { self.0 * self.0 } }
impl Shape for Ci { fn area(&self) -> f64 { 3.0 * self.r * self.r } fn name(&self) -> String { "round".into() } }
impl<T: Shape + ?Sized> Shape for Box<T> { fn area(&self) -> f64 { (**self).area() * 2.0 } }

struct Matrix<const R: usize, const C: usize>([[i32; C]; R]);
impl<const R: usize, const C: usize> Matrix<R, C> {
    fn flip(&self) -> Matrix<C, R> { let mut m = Matrix([[0; R]; C]); for r in 0..R { for c in 0..C { m.0[c][r] = self.0[r][c]; } } m }
}
impl<const R: usize, const C: usize> Display for Matrix<R, C> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (i, r) in self.0.iter().enumerate() { if i > 0 { write!(f, "/")?; } write!(f, "{}", r.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(","))?; }
        Ok(())
    }
}
fn largest<T: PartialOrd + Copy, I: IntoIterator<Item = T>>(it: I) -> Option<T> { let mut it = it.into_iter(); let first = it.next()?; Some(it.fold(first, |a, b| if b > a { b } else { a })) }
fn both<A: Debug, B: Debug>(a: A, b: B) -> String { format!("{a:?}&{b:?}") }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)] enum Rank { Low = 3, High = 1 }
#[derive(Debug)] enum Expr { Num(f64), Neg(Box<Expr>), Bin { op: char, l: Box<Expr>, r: Box<Expr> } }
fn eval(e: &Expr) -> Result<f64, String> {
    Ok(match e {
        Expr::Num(x) => *x,
        Expr::Neg(e) => -eval(e)?,
        Expr::Bin { op: '+', l, r } => eval(l)? + eval(r)?,
        Expr::Bin { op: '/', r, .. } if eval(r)? == 0.0 => return Err("by zero".into()),
        Expr::Bin { op: '/', l, r } => eval(l)? / eval(r)?,
        Expr::Bin { op, .. } => Err(format!("what is {op}?"))?,
    })
}

fn main() {
    let deep: Vec<Option<Option<i32>>> = vec![None, Some(None), Some(Some(0))];
    println!("{deep:?} {:?}", deep.iter().map(|x| x.is_some()).collect::<Vec<_>>());
    println!("{:?} {:?}", deep.last().copied().flatten(), deep.get(9));
    let mut m: HashMap<Option<i32>, ()> = HashMap::new();
    println!("{:?} {:?} {}", m.insert(None, ()), m.insert(None, ()), m.len());
    let shapes: Vec<Box<dyn Shape>> = vec![Box::new(Sq(2.0)), Box::new(Ci { r: 1.0 })];
    for s in &shapes { println!("{} {} {}", s.name(), s.area(), (**s).area()); }
    println!("{} | {}", Matrix([[1, 2, 3], [4, 5, 6]]), Matrix([[1, 2, 3], [4, 5, 6]]).flip());
    println!("{:?} {:?} {:?}", largest([1.5, 2.5]), largest(Vec::<i32>::new()), largest("hey".chars()));
    println!("{}", both("a\"b", ('\n', Some("x"))));
    println!("{} {:?} {}", Rank::Low < Rank::High, [Rank::High, Rank::Low].iter().max(), Rank::Low as i32);
    let e = Expr::Bin { op: '+', l: Box::new(Expr::Num(1.0)), r: Box::new(Expr::Neg(Box::new(Expr::Num(3.0)))) };
    println!("{:?} {e:?}", eval(&e));
    let z = Expr::Bin { op: '/', l: Box::new(e), r: Box::new(Expr::Num(0.0)) };
    println!("{:?} {:?}", eval(&z), eval(&Expr::Bin { op: '^', l: Box::new(z), r: Box::new(Expr::Num(1.0)) }));
    let mut b: BTreeMap<(i32, &str), Vec<i32>> = BTreeMap::new();
    for (i, w) in ["b", "a", "b"].iter().enumerate() { b.entry((w.len() as i32, *w)).or_default().push(i as i32); }
    println!("{b:?} {:?} {:?}", b.first_key_value(), b.range((1, "b")..).count());
    let (x, y): (BTreeSet<_>, BTreeSet<_>) = (1..8).partition(|n| n % 3 == 0);
    println!("{x:?} {y:?} {:?}", x.union(&y).skip(5).collect::<Vec<_>>());
    let words: HashSet<&str> = "a b a c".split_whitespace().collect();
    let mut words: Vec<_> = words.into_iter().collect();
    words.sort_by(|a, b| b.cmp(a));
    println!("{words:?}");
    let mut d: VecDeque<i32> = (0..5).collect();
    d.rotate_left(2);
    d.push_front(9);
    println!("{d:?} {:?} {:?} {}", d.iter().rev().position(|x| *x == 9), d.pop_back(), d[1]);
    println!("{:#?}", (Sq(1.0), Ci { r: 2.0 }, [Some("x"), None], ()));
    let r: Result<Vec<i32>, _> = "1,2,x".split(',').map(str::parse::<i32>).collect();
    println!("{r:?} {:?}", "1,2".split(',').map(|s| s.parse::<i32>().ok()).collect::<Option<Vec<_>>>());
    let mut v = vec![5, 3, 8, 1];
    v.sort_by_key(|x| std::cmp::Reverse(*x));
    println!("{v:?} {:?} {:?}", v.binary_search_by(|p| 3.cmp(p)), v.iter().skip_while(|x| **x > 4).min_by_key(|x| **x % 3));
    v.splice(1..3, [7, 7, 7]);
    v.insert(2, 0); v.truncate(5); v.extend_from_slice(&[4]); v.swap_remove(0);
    println!("{v:?} {:?} {:?}", v.chunks(2).map(|c| c.to_vec()).collect::<Vec<_>>(), v.iter().rposition(|x| *x == 7));
}
