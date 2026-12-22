use std::cmp::{Ordering, Reverse};
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};
use std::borrow::Cow;

mod geo {
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
    pub struct Pos { pub r: i32, pub c: i32 }
    impl Pos {
        pub const DIRS: [(i32, i32); 4] = [(0, 1), (1, 0), (0, -1), (-1, 0)];
        pub fn near(self) -> impl Iterator<Item = Pos> { Self::DIRS.into_iter().map(move |(r, c)| Pos { r: self.r + r, c: self.c + c }) }
        pub fn dist(&self, o: &Pos) -> u32 { self.r.abs_diff(o.r) + self.c.abs_diff(o.c) }
    }
    impl From<(usize, usize)> for Pos { fn from((r, c): (usize, usize)) -> Self { Pos { r: r as i32, c: c as i32 } } }
}
use geo::Pos;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
enum Cell { Wall = b'#', Open = b'.', Mud = b'~' }
impl TryFrom<char> for Cell {
    type Error = String;
    fn try_from(c: char) -> Result<Self, String> { match c { '#' => Ok(Cell::Wall), '.' | 'S' | 'E' => Ok(Cell::Open), '~' => Ok(Self::Mud), c => Err(format!("bad cell {c}")) } }
}
impl Cell { const fn cost(self) -> Option<u32> { match self { Cell::Wall => None, Cell::Open => Some(1), Cell::Mud => Some(5) } } }

struct Grid { cells: Vec<Vec<Cell>>, start: Pos, end: Pos }
#[derive(PartialEq, Eq)]
struct State { cost: u32, pos: Pos }
impl Ord for State { fn cmp(&self, o: &Self) -> Ordering { o.cost.cmp(&self.cost).then_with(|| self.pos.cmp(&o.pos)) } }
impl PartialOrd for State { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) } }

impl Grid {
    fn parse(text: &str) -> Result<Grid, String> {
        let (mut start, mut end) = (None, None);
        let cells = text.lines().map(str::trim).filter(|l| !l.is_empty()).enumerate().map(|(r, line)| {
            line.char_indices().map(|(c, ch)| { match ch { 'S' => start = Some(Pos::from((r, c))), 'E' => end = Some((r, c).into()), _ => {} } Cell::try_from(ch) }).collect()
        }).collect::<Result<Vec<Vec<_>>, _>>()?;
        Ok(Grid { cells, start: start.ok_or("no start")?, end: end.ok_or_else(|| "no end".to_string())? })
    }
    fn get(&self, p: Pos) -> Option<Cell> {
        let row = usize::try_from(p.r).ok()?;
        self.cells.get(row)?.get(usize::try_from(p.c).ok()?).copied()
    }
    fn dijkstra(&self) -> Option<(u32, Vec<Pos>)> {
        let mut best: HashMap<Pos, u32> = HashMap::new();
        let mut from: HashMap<Pos, Pos> = HashMap::new();
        let mut heap = BinaryHeap::new();
        heap.push(State { cost: 0, pos: self.start });
        best.insert(self.start, 0);
        while let Some(State { cost, pos }) = heap.pop() {
            if pos == self.end {
                let mut path = vec![pos];
                let mut at = pos;
                while let Some(&p) = from.get(&at) { path.push(p); at = p; }
                path.reverse();
                return Some((cost, path));
            }
            if best.get(&pos).is_some_and(|&b| cost > b) { continue; }
            for next in pos.near() {
                let Some(step) = self.get(next).and_then(Cell::cost) else { continue };
                let total = cost + step;
                if best.get(&next).map_or(true, |&b| total < b) { best.insert(next, total); from.insert(next, pos); heap.push(State { cost: total, pos: next }); }
            }
        }
        None
    }
    fn flood(&self) -> usize {
        let mut seen = HashSet::from([self.start]);
        let mut queue: VecDeque<_> = [self.start].into();
        while let Some(p) = queue.pop_front() { queue.extend(p.near().filter(|n| !matches!(self.get(*n), None | Some(Cell::Wall))).filter(|n| seen.insert(*n)).collect::<Vec<_>>()); }
        seen.len()
    }
}
fn tidy(s: &str) -> Cow<'_, str> { if s.contains(' ') { Cow::Owned(s.replace(' ', "")) } else { Cow::Borrowed(s) } }
fn rotate<T: Copy + Default, const R: usize, const C: usize>(m: [[T; C]; R]) -> [[T; R]; C] {
    let mut out = [[T::default(); R]; C];
    for (r, row) in m.iter().enumerate() { for (c, v) in row.iter().enumerate() { out[c][R - 1 - r] = *v; } }
    out
}
fn main() {
    let g = Grid::parse("\n S.~.E\n .#.#.\n .....\n").unwrap();
    let (cost, path) = g.dijkstra().unwrap();
    println!("{cost} {} {:?}", path.len(), path.iter().map(|p| (p.r, p.c)).collect::<Vec<_>>());
    println!("{} {}", g.flood(), g.start.dist(&g.end));
    println!("{:?} {:?}", Grid::parse("S.x").err(), Grid::parse("S..").err());
    println!("{} {}", tidy("a b c"), tidy("abc").into_owned() + "!");
    println!("{:?}", rotate([[1, 2, 3], [4, 5, 6]]));
    let mut words = vec!["pear", "fig", "apple", "kiwi"];
    words.sort_by_key(|w| (Reverse(w.len()), *w));
    println!("{words:?} {}", Cell::Mud as u8 as char);
    let mut heap: BinaryHeap<Reverse<(u32, &str)>> = words.iter().map(|w| Reverse((w.len() as u32, *w))).collect();
    while let Some(Reverse((n, w))) = heap.pop() { print!("{n}{w} "); }
    println!();
    let mut board = [['.'; 3]; 3];
    'outer: for r in 0..3 { for c in 0..3 { if r * c == 2 { break 'outer; } board[r][c] = if (r + c) % 2 == 0 { 'X' } else { 'O' }; } }
    println!("{}", board.iter().map(|r| r.iter().collect::<String>()).collect::<Vec<_>>().join("/"));
    let windows: Vec<i32> = [3, 1, 4, 1, 5, 9, 2, 6].windows(3).map(|w| w.iter().sum()).collect();
    println!("{windows:?} {:?}", windows.iter().zip(&windows[1..]).filter(|(a, b)| a < b).count());
    let mut v: Vec<i32> = (1..=10).collect();
    v.retain(|x| x % 3 != 0); v.swap(0, 1); v.dedup(); v.rotate_left(2); v.insert(1, 99); v.truncate(6);
    let drained: Vec<_> = v.drain(1..3).collect();
    println!("{v:?} {drained:?} {:?}", v.binary_search(&5));
    println!("{:?}", v.chunks(2).map(|c| c.to_vec()).rev().collect::<Vec<_>>());
}
