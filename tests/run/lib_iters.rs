// Every iterator method.
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

struct Fib {
    a: u32,
    b: u32,
}
impl Iterator for Fib {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        let x = self.a;
        self.a = self.b;
        self.b += x;
        Some(x)
    }
}

fn evens(limit: u32) -> impl Iterator<Item = u32> {
    (0..limit).filter(|x| x % 2 == 0)
}

fn dynamic<'a>(v: &'a [i32], back: bool) -> Box<dyn Iterator<Item = &'a i32> + 'a> {
    if back { Box::new(v.iter().rev()) } else { Box::new(v.iter()) }
}

fn sum_all<I>(it: I) -> i32
where
    I: IntoIterator,
    I::Item: Into<i32>,
{
    it.into_iter().map(Into::into).sum()
}

fn main() {
    let v = [4, 8, 15, 16, 23, 42];
    println!("{:?} {:?}", v.iter().take(2).collect::<Vec<_>>(), v.iter().skip_while(|x| **x < 16).count());
    let mut log = vec![];
    let n: i32 = v.iter().inspect(|x| log.push(**x)).take_while(|x| **x < 16).sum();
    println!("{n} {log:?}");
    v.iter().for_each(|x| print!("{x},"));
    println!();
    println!("{:?}", v.iter().try_fold(0i8, |a, x| a.checked_add(*x as i8)));
    println!("{:?}", v.iter().try_fold(0i32, |a, x| a.checked_add(*x)));
    println!("{:?} {:?}", v.iter().find_map(|x| if x % 5 == 0 { Some(x * 2) } else { None }), v.iter().min());
    println!("{:?} {:?}", v.iter().min_by(|a, b| (*a % 7).cmp(&(*b % 7))), v.iter().max_by(|a, b| (*a % 7).cmp(&(*b % 7))));
    println!("{} {}", v.iter().eq([4, 8].iter()), (1..3).eq([1, 2]));
    println!("{:?} {:?}", (1..3).cmp(1..4), [1.0].iter().partial_cmp([2.0].iter()));
    println!("{} {}", v.iter().len(), v.iter().skip(4).len());
    let mut it = v.iter();
    println!("{:?} {:?}", it.by_ref().take(2).collect::<Vec<_>>(), it.next());
    println!("{:?} {:?}", it.next_back(), it.rfind(|x| **x < 20));
    println!("{:?} {:?}", v.iter().rposition(|x| *x < 20), v.iter().rev().enumerate().nth(1));
    println!("{:?}", Fib { a: 0, b: 1 }.skip(5).step_by(2).take(4).collect::<Vec<_>>());
    println!("{:?}", Fib { a: 0, b: 1 }.zip(1..).take_while(|(f, _)| *f < 9).last());
    println!("{:?} {}", evens(9).collect::<Vec<_>>(), evens(100).sum::<u32>());
    println!("{:?} {:?}", dynamic(&v, true).next(), dynamic(&v, false).map(|x| x + 1).max());
    println!("{} {}", sum_all(vec![1i8, 2]), sum_all([3u8, 4]));
    println!("{:?}", std::iter::once(1).chain(std::iter::repeat(2).take(2)).chain(std::iter::empty()).collect::<Vec<_>>());
    println!("{:?}", std::iter::successors(Some(1), |x| if *x < 50 { Some(x * 3) } else { None }).collect::<Vec<i32>>());
    let mut n = 0;
    let from = std::iter::from_fn(|| {
        n += 1;
        if n < 4 { Some(n * n) } else { None }
    });
    println!("{:?}", from.collect::<Vec<_>>());
    println!("{:?}", std::iter::repeat_with(|| 5).take(2).collect::<Vec<_>>());
    println!("{:?}", v.iter().map_while(|x| if *x < 16 { Some(x / 2) } else { None }).collect::<Vec<_>>());
    println!("{:?}", v.iter().cycle().skip(4).take(5).collect::<Vec<_>>());
    println!("{:?} {:?}", v.iter().rev().rev().next(), v.iter().fuse().last());
    println!("{:?} {:?}", (1..=4).rfold(0, |a, x| a * 10 + x), (1..=4).fold(0, |a, x| a * 10 + x));
    println!("{} {}", v.iter().is_sorted(), v.iter().rev().is_sorted());
    println!("{:?} {:?}", v.iter().ne([1].iter()), [1, 2].iter().lt([1, 3].iter()));
    let mut p = [1, 1, 2, 3, 3].iter().peekable();
    let mut runs = vec![];
    while let Some(x) = p.next() {
        let mut n = 1;
        while p.next_if(|y| *y == x).is_some() {
            n += 1;
        }
        runs.push((x, n));
    }
    println!("{runs:?} {:?}", p.next_if_eq(&&3));
    println!("{:?}", v.iter().zip(v.iter().skip(1)).map(|(a, b)| b - a).collect::<VecDeque<_>>());
    println!("{:?}", v.iter().map(|x| (x % 3, *x)).collect::<BTreeMap<_, _>>());
    let mut keys: Vec<_> = v.iter().map(|x| x % 3).collect::<HashSet<_>>().into_iter().collect();
    keys.sort();
    println!("{keys:?} {}", v.iter().map(|x| (x, ())).collect::<HashMap<_, _>>().len());
    println!("{:?}", v.iter().map(|x| x.to_string()).collect::<String>());
    println!("{:?}", v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" "));
    println!("{:?}", ["a", "b"].iter().copied().collect::<String>());
    println!("{:?}", "abc".chars().flat_map(|c| std::iter::repeat(c).take(2)).collect::<String>());
    println!("{:?}", vec![Ok(1), Err("x"), Ok(2)].into_iter().collect::<Result<Vec<i32>, _>>());
    println!("{:?}", vec![Some(1), Some(2)].into_iter().flatten().collect::<Vec<_>>());
    println!("{:?}", vec![Ok(1), Err("x")].into_iter().filter_map(Result::ok).collect::<Vec<i32>>());
    println!("{:?} {:?}", v.iter().min_by_key(|x| (*x % 4, *x % 3)), v.iter().max_by_key(|x| *x % 4));
    println!("{:?}", v.iter().sum::<i32>() as f64 / v.len() as f64);
    println!("{:?}", v.iter().partition::<Vec<i32>, _>(|x| *x % 2 == 0));
    let mut out = String::new();
    out.extend(['a', 'b']);
    out.extend(["cd", "e"]);
    out.extend(vec!["f".to_string()]);
    println!("{out}");
    let words = ["apple", "bob"];
    for (i, c) in words.iter().flat_map(|w| w.chars()).enumerate().filter(|(i, _)| i % 3 == 0) {
        print!("{i}{c} ");
    }
    println!();
    let mut total = 0;
    for (a, b) in v.iter().zip([1, 2, 3]) {
        total += a * b;
    }
    println!("{total}");
}
