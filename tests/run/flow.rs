// Loops, labels, shadowing, blocks and constants.
const LIMIT: usize = 4;
const NAMES: [&str; 3] = ["x", "y", "z"];
const DOUBLE: i32 = LIMIT as i32 * 2;
static GREETING: &str = "hi";

mod geometry {
    pub const UNIT: f64 = 1.5;
    pub fn scale(x: f64) -> f64 {
        x * UNIT * inner::factor()
    }
    pub mod inner {
        pub fn factor() -> f64 {
            super::helper() + 1.0
        }
    }
    fn helper() -> f64 {
        1.0
    }
    #[derive(Debug)]
    pub struct Size {
        pub w: i32,
    }
    impl Size {
        pub const ZERO: Size = Size { w: 0 };
        pub fn new(w: i32) -> Self {
            Self { w }
        }
    }
}

use geometry::{Size, inner};

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}

fn is_even(n: u32) -> bool {
    n == 0 || is_odd(n - 1)
}

fn is_odd(n: u32) -> bool {
    n != 0 && is_even(n - 1)
}

fn main() {
    let found = 'outer: loop {
        let mut n = 0;
        loop {
            n += 1;
            if n == 3 {
                continue;
            }
            if n > 5 {
                break 'outer n * 2;
            }
        }
    };
    println!("{found}");
    'rows: for y in 0..4 {
        for x in 0..4 {
            if x == y {
                continue 'rows;
            }
            if y == 3 {
                break 'rows;
            }
            print!("{x}{y} ");
        }
    }
    println!();
    let x = 5;
    let x = x * 2;
    {
        let x = "inner";
        println!("{x}");
    }
    let x = format!("{x}!");
    println!("{x}");
    let kind = if x.len() > 2 { "long" } else { "short" };
    println!("{kind}");
    let size = {
        let a = 1;
        let b = 2;
        a + b
    };
    println!("{size}");
    let mut i = 10;
    while i > 0 {
        i -= 3;
        if i == 4 {
            continue;
        }
        print!("{i} ");
    }
    println!();
    for i in (0..=6).rev().step_by(2) {
        print!("{i} ");
    }
    println!();
    for (i, name) in NAMES.iter().enumerate() {
        print!("{i}{name} ");
    }
    println!("{LIMIT} {DOUBLE} {GREETING}");
    println!("{} {}", geometry::scale(2.0), inner::factor());
    println!("{:?} {:?}", Size::new(3), Size::ZERO);
    println!("{} {} {}", gcd(48, 18), is_even(10), is_odd(7));
    let value = 'block: {
        if found > 10 {
            break 'block 1;
        }
        2
    };
    println!("{value}");
    let late;
    if value == 1 {
        late = "set once";
    } else {
        late = "other";
    }
    println!("{late}");
    let (mut a, mut b) = (1, 2);
    (a, b) = (b, a + b);
    std::mem::swap(&mut a, &mut b);
    println!("{a} {b}");
    let end = 3;
    let nil = 4;
    let function = end + nil;
    println!("{function}");
    let mut steps = 0;
    let mut n = 27u64;
    while n != 1 {
        n = if n % 2 == 0 { n / 2 } else { 3 * n + 1 };
        steps += 1;
    }
    println!("{steps}");
    for _ in 0..0 {
        println!("never");
    }
    let print = 1;
    println!("{print}");
}
