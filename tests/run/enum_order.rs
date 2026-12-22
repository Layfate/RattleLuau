// Rust orders an enum's variants by their numbers, not by where they are.
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Rank {
    Gold = 10,
    Bronze = -1,
    /// 0, one after the last.
    Silver,
    Iron = 5 - 7,
}

#[derive(Debug, PartialEq, PartialOrd)]
enum Plain {
    B,
    A(i32),
}

fn main() {
    let mut all = [Rank::Gold, Rank::Bronze, Rank::Silver, Rank::Iron];
    all.sort();
    println!("{all:?} {:?}", all.map(|r| r as i32));
    println!("{:?} {:?}", all.iter().max(), Rank::Gold.cmp(&Rank::Bronze));
    println!("{} {:?}", Rank::Silver < Rank::Iron, Rank::Iron.partial_cmp(&Rank::Iron));
    let by_rank: BTreeMap<Rank, &str> = [(Rank::Gold, "g"), (Rank::Silver, "s"), (Rank::Iron, "i")].into();
    println!("{by_rank:?}");
    println!("{} {} {}", Plain::B < Plain::A(0), Plain::A(1) < Plain::A(2), Plain::A(-1) < Plain::B);
}
