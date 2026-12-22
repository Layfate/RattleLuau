// Everything runs in the order it is written, even when a later part needs statements.
fn say(name: &str, n: i32) -> i32 {
    println!("{name}");
    n
}

fn three(a: i32, b: i32, c: i32) -> i32 {
    a * 100 + b * 10 + c
}

struct Point {
    x: i32,
    y: i32,
}

fn pick(flag: bool) -> Option<i32> {
    let a = say("before", 1)
        + if flag {
            say("in", 1);
            2
        } else {
            return None;
        };
    Some(a)
}

fn main() {
    let r = three(
        say("a", 1),
        {
            let t = say("b", 2);
            println!("block");
            t
        },
        say("c", 3),
    );
    println!("{r}");
    let mut n = 1;
    let r = three(
        n,
        {
            n += 1;
            n
        },
        {
            n *= 4;
            n
        },
    );
    println!("{r} {n}");
    let p = Point { y: say("y", 2), x: say("x", 1) };
    println!("{} {}", p.x, p.y);
    println!("{:?} {:?}", pick(true), pick(false));
    let mut v = vec![1, 2, 3];
    let i = {
        v.push(4);
        v.len() - 1
    };
    v[i] += say("rhs", 5);
    println!("{v:?}");
    let ok = say("left", 1) == 2 && say("never", 1) == 1 || say("right", 3) == 3;
    println!("{ok}");
    let both = say("p", 0) == 0 && {
        let q = say("q", 1);
        q == 1
    };
    println!("{both}");
    let text = format!("{} {}", say("one", 1), match say("two", 2) {
        2 => {
            println!("arm");
            "yes"
        }
        _ => "no",
    });
    println!("{text}");
    let list = [say("l1", 1), if n > 3 { say("l2", 2) } else { 0 }, say("l3", 3)];
    println!("{list:?}");
}
