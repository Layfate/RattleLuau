// The rest of what `Option`, `Result`, `Box`, `Cell` and `mem` can do.
use std::cell::{Cell, RefCell};
use std::cmp::{Ordering, Reverse};
use std::rc::Rc;

fn half(n: i32) -> Option<i32> {
    if n % 2 == 0 { Some(n / 2) } else { None }
}

fn odd(n: i32) -> Result<i32, String> {
    if n % 2 == 1 { Ok(n) } else { Err(format!("{n} is even")) }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Pair(i32, Option<String>);

fn main() {
    let (some, none) = (Some(4), None::<i32>);
    println!("{} {}", some.is_none_or(|x| x > 5), none.is_none_or(|x| x > 5));
    println!("{} {}", none.unwrap_or_else(|| 9), some.map_or_else(|| 0, |x| x * 2));
    println!("{:?} {:?} {:?}", some.and(Some('a')), none.or_else(|| Some(1)), some.or_else(|| Some(1)));
    let mut seen = 0;
    let same = some.inspect(|x| seen = *x);
    println!("{seen} {same:?}");
    let mut o = none;
    println!("{}", o.insert(3));
    println!("{o:?}");
    let mut o: Option<Vec<i32>> = None;
    o.get_or_insert_with(Vec::new).push(1);
    println!("{o:?} {}", o.iter().count());
    println!("{:?} {:?}", some.iter().next(), Some(String::from("x")).as_deref());
    println!("{:?} {:?}", Some(&5).cloned(), Some(&mut 5).copied());
    println!("{:?} {:?}", Some("1").map(|s| s.parse::<i32>()).transpose(), None::<Result<i32, String>>.transpose());
    println!("{:?}", Some(Ok::<i32, String>(3)).transpose());
    println!("{:?} {:?}", Ok::<Option<i32>, String>(None).transpose(), half(5).ok_or(()));
    let mut m = Some(1);
    for x in &mut m {
        *x += 1;
    }
    for x in &m {
        println!("{x}");
    }
    println!("{:?} {:?}", m.take_if(|x| *x > 5), m.take_if(|x| *x == 2));
    println!("{m:?} {:?}", some.into_iter().chain(none).chain(Some(5)).collect::<Vec<_>>());
    println!("{:?} {:?} {:?}", some < Some(5), none < some, some.cmp(&none));
    println!("{:?}", Some(Some(1)).flatten());
    println!("{:?} {:?}", Some((1, 'a')).unzip(), Some(3).expect("three"));
    let (ok, err) = (odd(3), odd(4));
    println!("{} {} {}", ok.is_ok(), ok.as_ref().is_ok_and(|x| *x > 5), err.as_ref().is_err_and(|e| e.len() > 3));
    println!("{} {}", ok.clone().map_or(0, |x| x + 1), err.clone().unwrap_or_default());
    println!("{:?} {:?}", err.clone().or_else(|e| if e.is_empty() { Err(0) } else { Ok(7) }), err.clone().unwrap_err());
    println!("{:?} {:?}", ok.iter().next(), ok.clone().into_iter().collect::<Vec<_>>());
    println!("{:?} {:?}", ok == odd(3), ok.clone().and(err.clone()));
    println!("{:?} {:?}", ok.clone().or(err.clone()), err.clone().map_or_else(|e| e.len(), |x| x as usize));
    let sum: Result<i32, String> = [1, 3, 5].into_iter().map(odd).sum();
    let bad: Option<i32> = [2, 3].into_iter().map(half).sum();
    println!("{sum:?} {bad:?}");

    let c = Cell::new(5);
    println!("{} {} {}", c.replace(6), c.get(), c.take());
    c.set(8);
    println!("{:?} {}", c.clone(), c.into_inner());
    let r = RefCell::new(vec![1, 2]);
    println!("{:?} {}", r.take(), r.borrow().len());
    *r.borrow_mut() = vec![3];
    r.borrow_mut().push(4);
    println!("{:?} {:?}", r.clone().into_inner(), r.borrow().iter().max());
    println!("{}", r == RefCell::new(vec![3, 4]));

    let b = Box::new(Pair(1, None));
    let copy = b.clone();
    println!("{b:?} {} {:?}", b == copy, b.partial_cmp(&copy));
    let Pair(n, _) = *b;
    println!("{n}");
    let text: Box<str> = "boxed".into();
    println!("{text} {}", text.len());
    let rc: Rc<str> = Rc::from("shared");
    println!("{rc} {}", rc == "shared".into());

    let mut a = vec![1];
    let mut z = vec![2, 3];
    std::mem::swap(&mut a, &mut z);
    println!("{a:?} {z:?} {:?} {a:?}", std::mem::take(&mut a).len());
    let (mut x, mut y) = (Pair(1, None), Pair(2, Some("s".into())));
    std::mem::swap(&mut x, &mut y);
    println!("{x:?} {y:?} {:?}", std::mem::replace(&mut x, Pair::default()));
    drop(y);

    println!("{:?} {:?}", Ordering::Less.reverse(), Ordering::Equal.then(Ordering::Greater));
    println!("{:?} {}", Ordering::Less.then_with(|| Ordering::Equal), Ordering::Less.is_lt());
    println!("{} {} {}", Ordering::Less.is_ge(), Ordering::Equal.is_eq(), Ordering::Equal.is_ne());
    println!("{} {}", Ordering::Greater.is_gt(), Ordering::Greater.is_le());
    let mut v = vec![3, 1, 2];
    v.sort_by_key(|x| Reverse(*x));
    println!("{v:?} {:?} {}", Reverse(1).cmp(&Reverse(2)), Reverse(3).0);
    println!("{} {} {:?}", std::cmp::max(1, 2), std::cmp::min("a", "b"), 2.max(3));
    println!("{:?} {:?}", (1, "b", 2.5).partial_cmp(&(1, "b", 2.0)), (1, 2) < (1, 3));
    println!("{:?} {:?}", [1, 2, 3].cmp(&[1, 3, 0]), vec![1, 2].partial_cmp(&vec![1]));
    println!("{:?} {:?}", Pair(1, None).cmp(&Pair(1, Some("a".into()))), Pair(3, None) > Pair(1, None));
    println!("{:?} {:?} {:?}", true.cmp(&false), 'a'.cmp(&'b'), ().cmp(&()));
    println!("{:?}", <(i32, String, Option<u8>, bool, char)>::default());
    println!("{:?} {:?}", <[i32; 3]>::default(), Box::<i32>::default());
}
