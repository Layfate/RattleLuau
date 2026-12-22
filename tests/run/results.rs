// Errors that travel, and the methods of `Option` and `Result`.
use std::fmt;

#[derive(Debug, PartialEq)]
enum AppError {
    Parse(std::num::ParseIntError),
    Negative(i64),
    Empty,
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::Parse(e) => write!(f, "can't parse: {e}"),
            AppError::Negative(n) => write!(f, "{n} is negative"),
            AppError::Empty => f.write_str("empty"),
        }
    }
}

impl std::error::Error for AppError {}

impl From<std::num::ParseIntError> for AppError {
    fn from(e: std::num::ParseIntError) -> Self {
        AppError::Parse(e)
    }
}

fn parse(s: &str) -> Result<i64, AppError> {
    if s.is_empty() {
        return Err(AppError::Empty);
    }
    let n: i64 = s.trim().parse()?;
    if n < 0 { Err(AppError::Negative(n)) } else { Ok(n) }
}

fn sum(all: &[&str]) -> Result<i64, AppError> {
    let mut total = 0;
    for s in all {
        total += parse(s)?;
    }
    Ok(total)
}

fn boxed(s: &str) -> Result<i64, Box<dyn std::error::Error>> {
    let n = parse(s)?;
    if n > 100 {
        return Err("too big".into());
    }
    Ok(n)
}

fn first_even(v: &[i32]) -> Option<i32> {
    let first = v.iter().find(|x| *x % 2 == 0)?;
    Some(first * 10)
}

fn check(ok: bool) -> Result<(), String> {
    if !ok {
        return Err(format!("not {ok}"));
    }
    Ok(())
}

fn run() -> Result<(), String> {
    check(true)?;
    println!("one passed");
    check(false)?;
    println!("never");
    Ok(())
}

fn main() {
    println!("{:?} {:?}", parse("12"), parse(""));
    println!("{:?} {:?}", parse("-4"), parse("x1"));
    println!("{:?}", sum(&["1", " 2 ", "3"]));
    match sum(&["1", "b"]) {
        Ok(n) => println!("{n}"),
        Err(e) => println!("error: {e}"),
    }
    for s in ["7", "700", "-1"] {
        match boxed(s) {
            Ok(n) => println!("ok {n}"),
            Err(e) => println!("err {e}"),
        }
    }
    println!("{:?} {:?}", first_even(&[1, 4]), first_even(&[1]));
    println!("{:?}", run());
    let some = Some(3);
    let none: Option<i32> = None;
    println!("{} {} {}", some.unwrap_or(0), none.unwrap_or(7), none.unwrap_or_default());
    println!("{:?} {:?}", some.map(|x| x + 1), none.map(|x| x + 1));
    println!("{:?} {:?}", some.and_then(|x| if x > 5 { Some(x) } else { None }), some.filter(|x| *x == 3));
    println!("{:?} {:?} {:?}", some.or(Some(1)), none.or(Some(1)), none.xor(some));
    println!("{:?} {:?}", some.ok_or("no"), none.ok_or_else(|| "none".to_string()));
    println!("{} {}", some.is_some_and(|x| x > 2), none.map_or(5, |x| x * 2));
    println!("{:?} {:?}", some.zip(Some('a')), some.as_ref().map(|x| *x));
    let ok: Result<i32, String> = Ok(2);
    let err: Result<i32, String> = Err("bad".into());
    println!("{:?} {:?}", ok.as_ref().map(|x| x * 2), err.as_ref().map(|x| x * 2));
    println!("{} {}", ok.clone().unwrap_or(0), err.clone().unwrap_or_else(|e| e.len() as i32));
    println!("{:?} {:?}", ok.clone().ok(), err.clone().err());
    println!("{:?}", err.clone().map_err(|e| e + "!"));
    println!("{:?} {}", ok.clone().and_then(|x| if x > 5 { Ok(x) } else { Err("small".to_string()) }), err.is_err());
    if let Err(e) = &err {
        println!("{e}");
    }
    println!("{:?}", "5".parse::<u8>().ok().and_then(|x| x.checked_sub(6)));
    println!("{:?}", Some("x").map(str::len));
    let r: Result<i32, AppError> = "9".parse::<i32>().map_err(AppError::from);
    println!("{r:?}");
}
