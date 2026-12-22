// A copy of a struct is a value of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pos {
    x: i32,
    y: i32,
}

#[derive(Clone, Copy, Debug)]
struct Unit {
    pos: Pos,
    hp: i32,
    tags: [u8; 3],
}

#[derive(Clone, Debug)]
struct Team {
    units: Vec<Unit>,
    lead: Unit,
    best: Option<Pos>,
}

fn moved(mut p: Pos) -> Pos {
    p.x += 100;
    p
}

fn main() {
    let a = Pos { x: 1, y: 2 };
    let mut b = a;
    b.x = 10;
    println!("{a:?} {b:?}");
    let c = moved(a);
    println!("{a:?} {c:?} {}", a == c);
    let u = Unit { pos: a, hp: 5, tags: [1, 2, 3] };
    let mut w = u;
    w.pos.y = 50;
    w.tags[1] = 9;
    println!("{u:?}");
    println!("{w:?}");
    let mut team = Team { units: vec![u, w, u], lead: u, best: Some(a) };
    team.lead.hp = 99;
    team.units[0].hp = 7;
    let mut old = team.clone();
    old.units[1].pos.x = -1;
    old.units.push(old.lead);
    old.lead.tags[0] = 77;
    println!("{team:?}");
    println!("{old:?}");
    if let Some(mut p) = team.best {
        p.x = 1000;
        println!("{p:?} {:?}", team.best);
    }
    if let Some(p) = &mut team.best {
        p.x = 2000;
    }
    println!("{:?} {a:?}", team.best);
    let mut grid = [[0; 3]; 2];
    grid[1][2] = 5;
    let row = grid[1];
    grid[1][0] = 6;
    println!("{grid:?} {row:?}");
    let mut t = (1, Pos { x: 3, y: 4 });
    let s = t;
    t.0 = 2;
    t.1.x = 9;
    println!("{t:?} {s:?}");
    let list = [a, b, c];
    for mut p in list {
        p.x += 1;
        print!("{} ", p.x);
    }
    println!("{list:?}");
    let mut arr = [a; 3];
    arr[0].x = 42;
    println!("{arr:?}");
}
