// What closures share with their function, and what they take with them.
fn make_adder(n: i32) -> impl Fn(i32) -> i32 {
    move |x| x + n
}

fn counter() -> impl FnMut() -> i32 {
    let mut n = 0;
    move || {
        n += 1;
        n
    }
}

fn boxed(kind: &str) -> Box<dyn Fn(i32) -> i32> {
    match kind {
        "double" => Box::new(|x| x * 2),
        "square" => Box::new(|x| x * x),
        _ => Box::new(|x| x),
    }
}

fn twice<F: FnMut()>(mut f: F) {
    f();
    f();
}

fn apply(f: &dyn Fn(i32) -> i32, x: i32) -> i32 {
    f(x)
}

fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C {
    move |x| g(f(x))
}

fn double(x: i32) -> i32 {
    x * 2
}

fn main() {
    let mut n = 1;
    let old = move || n * 10;
    n += 1;
    println!("{} {n}", old());
    let mut own = move || {
        n += 100;
        n
    };
    println!("{} {} {n}", own(), own());
    let mut total = 0;
    let mut add = |x: i32| total += x;
    add(1);
    add(2);
    println!("{total}");
    twice(|| total *= 3);
    println!("{total}");
    let add5 = make_adder(5);
    println!("{} {}", add5(1), make_adder(7)(1));
    let (mut a, mut b) = (counter(), counter());
    println!("{} {} {} {}", a(), a(), b(), a());
    for kind in ["double", "square", "same"] {
        print!("{} ", boxed(kind)(7));
    }
    println!();
    println!("{} {}", apply(&add5, 3), apply(&double, 4));
    println!("{}", compose(|x: i32| x + 1, |y| format!("<{y}>"))(4));
    let mut fs: Vec<Box<dyn Fn() -> usize>> = Vec::new();
    for i in 0..3 {
        fs.push(Box::new(move || i * i));
    }
    println!("{:?}", fs.iter().map(|f| f()).collect::<Vec<_>>());
    let mut log = Vec::new();
    let mut note = |s: &str| log.push(s.to_string());
    note("x");
    note("y");
    println!("{log:?}");
    let list = [3, 1, 2];
    let most = list.iter().map(|&x| double(x)).max();
    println!("{most:?} {:?}", list.iter().copied().map(double).collect::<Vec<_>>());
}
