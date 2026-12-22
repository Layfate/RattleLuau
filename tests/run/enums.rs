// Enums and every kind of pattern.
#[derive(Debug, Clone, PartialEq)]
enum Shape {
    Dot,
    Circle(f64),
    Rect { w: f64, h: f64 },
    Many(Vec<Shape>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
enum Level {
    #[default]
    Low = 1,
    Mid = 5,
    High,
}

enum Expr {
    Num(i64),
    Add(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
    Neg(Box<Expr>),
}

fn eval(e: &Expr) -> i64 {
    match e {
        Expr::Num(n) => *n,
        Expr::Add(a, b) => eval(a) + eval(b),
        Expr::Mul(a, b) => eval(a) * eval(b),
        Expr::Neg(a) => -eval(a),
    }
}

fn area(s: &Shape) -> f64 {
    match s {
        Shape::Dot => 0.0,
        Shape::Circle(r) => r * r * 3.0,
        Shape::Rect { w, h } => w * h,
        Shape::Many(all) => all.iter().map(area).sum(),
    }
}

fn describe(n: i32) -> &'static str {
    match n {
        i32::MIN..=-1 => "negative",
        0 => "zero",
        1 | 2 | 3 => "few",
        x if x % 2 == 0 => "even",
        4..=100 => "odd",
        _ => "big odd",
    }
}

fn list(v: &[i32]) -> String {
    match v {
        [] => "empty".into(),
        [x] => format!("one {x}"),
        [a, .., z] if a == z => format!("same ends {a}"),
        [a, b] => format!("two {a} {b}"),
        [first, rest @ ..] => format!("{first} then {}", rest.len()),
    }
}

fn pair(a: Option<i32>, b: Result<i32, String>) -> i32 {
    match (a, b) {
        (Some(x), Ok(y)) => x + y,
        (Some(x), Err(e)) if e.len() > 3 => x * 1000,
        (Some(x), _) => x,
        (None, Ok(y @ 1..=9)) => -y,
        (None, Ok(_)) => -100,
        (None, Err(e)) => e.len() as i32,
    }
}

fn grow(s: &mut Shape) {
    match s {
        Shape::Circle(r) => *r += 1.0,
        Shape::Rect { w, h: height } => {
            *w *= 2.0;
            *height = *w + 1.0;
        }
        Shape::Many(all) => {
            for s in all.iter_mut() {
                grow(s);
            }
            all.push(Shape::Dot);
        }
        Shape::Dot => *s = Shape::Circle(0.5),
    }
}

fn main() {
    let shapes = vec![Shape::Dot, Shape::Circle(1.0), Shape::Rect { w: 2.0, h: 3.0 }];
    for s in &shapes {
        println!("{s:?} {}", area(s));
    }
    let mut many = Shape::Many(shapes.clone());
    grow(&mut many);
    println!("{many:?} {}", area(&many));
    grow(&mut many);
    println!("{many:?} {}", many == Shape::Many(shapes));
    println!("{many:#?}");
    for n in [-5, 0, 2, 8, 9, 101] {
        print!("{} ", describe(n));
    }
    println!();
    for v in [&[][..], &[1], &[1, 2], &[1, 2, 1], &[1, 2, 3]] {
        println!("{}", list(v));
    }
    println!("{} {} {}", pair(Some(1), Ok(2)), pair(Some(1), Err("long".into())), pair(Some(1), Err("x".into())));
    println!("{} {} {}", pair(None, Ok(5)), pair(None, Ok(50)), pair(None, Err("abc".into())));
    println!("{:?} {} {}", Level::default(), Level::High as i32, Level::Low < Level::Mid);
    println!("{:?}", Level::High.cmp(&Level::Mid));
    let e = Expr::Add(
        Box::new(Expr::Num(2)),
        Box::new(Expr::Mul(Box::new(Expr::Num(3)), Box::new(Expr::Neg(Box::new(Expr::Num(4)))))),
    );
    println!("{}", eval(&e));
    let Shape::Rect { w, .. } = (Shape::Rect { w: 9.0, h: 1.0 }) else { panic!("no") };
    println!("{w}");
    let t = ((1, 2), [3, 4], "x");
    let ((a, _), [b, c], d) = t;
    println!("{a} {b} {c} {d}");
    if let Shape::Many(all) = &many
        && let Some(first) = all.first()
        && area(first) > 0.0
    {
        println!("first {first:?}");
    } else {
        println!("none");
    }
    let mut opt = Some(3);
    while let Some(n) = opt {
        print!("{n} ");
        opt = if n > 0 { Some(n - 1) } else { None };
    }
    println!();
    println!("{}", matches!(many, Shape::Many(ref v) if v.len() > 3));
    let c = 'k';
    println!("{}", match c {
        'a'..='j' => 1,
        'k'..='t' => 2,
        _ => 3,
    });
    let word = String::from("two");
    println!("{}", match word.as_str() {
        "one" => 1,
        "two" => 2,
        _ => 0,
    });
}
