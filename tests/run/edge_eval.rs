// Evaluation order, copies and places.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
struct P { x: i32, y: f64 }
#[derive(Clone, Debug, Default)]
struct Tree { v: Vec<Tree>, n: i32 }

fn tick(n: &mut i32, by: i32) -> i32 { *n += by; *n }
fn swap_in(v: &mut Vec<P>, i: usize, p: P) -> P { std::mem::replace(&mut v[i], p) }
fn pair(a: i32, b: i32, c: i32) -> i32 { a * 100 + b * 10 + c }
fn early(v: &[i32]) -> Option<i32> { let mut s = 0; for x in v { s += if *x < 0 { return None } else { *x }; } Some(s) }

fn main() {
    let mut n = 0;
    println!("{}", pair(tick(&mut n, 1), { n += 1; n }, tick(&mut n, 3)));
    let mut a = [0; 4];
    let mut i = 0;
    a[{ i += 1; i }] = { i += 1; i as i32 };
    a[i] += { i = 3; 7 };
    println!("{a:?} {i}");
    let mut ps = vec![P { x: 1, y: 0.5 }; 3];
    let mut q = ps[0];
    q.x = 9;
    ps[1] = q;
    q.y = -0.0;
    let old = swap_in(&mut ps, 1, q);
    println!("{ps:?} {old:?} {q:?} {}", ps[1] == P { x: 9, y: 0.0 });
    let mut t = Tree::default();
    t.v.push(Tree { n: 1, ..Default::default() });
    let whole = t.clone();
    t.v[0].v.push(whole);
    t.v[0].v[0].n += 5;
    t.n = t.v[0].v[0].n + t.v.iter().map(|x| x.n).sum::<i32>();
    println!("{t:?}");
    let mut grid = [[0u8; 3]; 2];
    let row = grid[0];
    grid[0][1] = 5;
    grid[1] = grid[0];
    grid[1][1] -= 1;
    println!("{grid:?} {row:?}");
    let (mut x, mut y) = (1, 2);
    (x, y) = (y, x + y);
    [x, y] = [y, x];
    println!("{x} {y}");
    println!("{:?} {:?}", early(&[1, 2]), early(&[1, -2, 3]));
    let mut fs: Vec<Box<dyn FnMut() -> i32>> = Vec::new();
    for k in 0..3 { let mut c = k; fs.push(Box::new(move || { c += k; c })); }
    for f in fs.iter_mut() { f(); }
    println!("{:?}", fs.iter_mut().map(|f| f()).collect::<Vec<_>>());
    let mut o = Some(3);
    while let Some(k) = o { o = if k > 0 { Some(k - 1) } else { None }; print!("{k} "); }
    println!();
    let s = String::from("héllo wörld");
    let up: String = s.split(' ').map(|w| { let mut c = w.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }).collect::<Vec<_>>().join(" ");
    println!("{up} {} {:?} {:?}", s.len(), s.find('w'), s.char_indices().nth(2));
    let b = false && tick(&mut n, 100) > 0 || tick(&mut n, 1) == 6;
    println!("{b} {n}");
}
