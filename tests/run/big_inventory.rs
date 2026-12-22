use std::collections::{BTreeMap, HashMap, VecDeque, BTreeSet};
use std::fmt::{self, Display};
use std::ops::{Add, AddAssign, Index, IndexMut, Mul, Neg, Sub};
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct ItemId(u32);

#[derive(Debug, Clone, PartialEq)]
pub enum Rarity { Common, Rare { bonus: f32 }, Legendary(String, u8) }

impl Default for Rarity { fn default() -> Self { Self::Common } }

#[derive(Debug, Clone, Default)]
pub struct Item { id: ItemId, name: String, rarity: Rarity, stack: Option<u32>, tags: BTreeSet<&'static str> }

#[derive(Debug)]
pub enum InvError { Full { cap: usize }, NotFound(ItemId), Parse(std::num::ParseIntError) }
impl Display for InvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Full { cap } => write!(f, "inventory is full ({cap} slots)"),
            Self::NotFound(ItemId(n)) => write!(f, "no item #{n:03}"),
            Self::Parse(e) => write!(f, "bad id: {e}"),
        }
    }
}
impl std::error::Error for InvError {}
impl From<std::num::ParseIntError> for InvError { fn from(e: std::num::ParseIntError) -> Self { Self::Parse(e) } }

impl FromStr for ItemId {
    type Err = InvError;
    fn from_str(s: &str) -> Result<Self, Self::Err> { Ok(ItemId(s.trim_start_matches('#').parse()?)) }
}

pub struct Inventory<const N: usize> { slots: [Option<Item>; N], log: VecDeque<String> }

impl<const N: usize> Inventory<N> {
    const LOG: usize = 3;
    pub fn new() -> Self { Self { slots: std::array::from_fn(|_| None), log: VecDeque::new() } }
    fn note(&mut self, msg: impl Into<String>) -> &mut Self {
        if self.log.len() == Self::LOG { self.log.pop_front(); }
        self.log.push_back(msg.into());
        self
    }
    pub fn add(&mut self, item: Item) -> Result<usize, InvError> {
        if let Some((i, Some(slot))) = self.slots.iter_mut().enumerate().find(|(_, s)| s.as_ref().is_some_and(|s| s.id == item.id && s.stack.is_some())) {
            *slot.stack.get_or_insert(0) += item.stack.unwrap_or(1);
            self.note(format!("stacked {}", item.name)).note("ok");
            return Ok(i);
        }
        let free = self.slots.iter().position(Option::is_none).ok_or(InvError::Full { cap: N })?;
        self.note(format!("added {}", item.name));
        self.slots[free] = Some(item);
        Ok(free)
    }
    pub fn take(&mut self, id: ItemId) -> Result<Item, InvError> {
        for slot in &mut self.slots {
            if matches!(slot, Some(Item { id: i, .. }) if *i == id) {
                return Ok(slot.take().unwrap());
            }
        }
        Err(InvError::NotFound(id))
    }
    pub fn iter(&self) -> impl Iterator<Item = &Item> + '_ { self.slots.iter().flatten() }
}

impl<const N: usize> Index<usize> for Inventory<N> { type Output = Option<Item>; fn index(&self, i: usize) -> &Self::Output { &self.slots[i] } }
impl<const N: usize> IndexMut<usize> for Inventory<N> { fn index_mut(&mut self, i: usize) -> &mut Self::Output { &mut self.slots[i] } }

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct V2 { x: f64, y: f64 }
impl Add for V2 { type Output = V2; fn add(self, o: V2) -> V2 { V2 { x: self.x + o.x, y: self.y + o.y } } }
impl Sub for V2 { type Output = V2; fn sub(self, o: V2) -> V2 { self + -o } }
impl Neg for V2 { type Output = V2; fn neg(self) -> V2 { V2 { x: -self.x, y: -self.y } } }
impl Mul<f64> for V2 { type Output = V2; fn mul(self, k: f64) -> V2 { V2 { x: self.x * k, y: self.y * k } } }
impl Mul<V2> for f64 { type Output = V2; fn mul(self, v: V2) -> V2 { v * self } }
impl AddAssign for V2 { fn add_assign(&mut self, o: V2) { *self = *self + o; } }
impl std::iter::Sum for V2 { fn sum<I: Iterator<Item = V2>>(it: I) -> V2 { it.fold(V2::default(), |a, b| a + b) } }

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut inv: Inventory<3> = Inventory::new();
    let sword = Item { id: ItemId(1), name: "Sword".into(), rarity: Rarity::Rare { bonus: 0.25 }, ..Default::default() };
    let potion = Item { id: "#2".parse()?, name: String::from("Potion"), stack: Some(3), tags: ["drink", "heal"].into(), ..Item::default() };
    println!("{:?}", inv.add(sword.clone())?);
    println!("{:?}", inv.add(potion.clone())?);
    println!("{:?}", inv.add(potion)?);
    println!("{:?}", inv.add(sword.clone()));
    match inv.add(Item::default()) { Err(e @ InvError::Full { .. }) => println!("{e}"), other => println!("{other:?}") }
    println!("{:#?}", inv[1]);
    if let Some(item) = &mut inv[1] { item.name.push_str(" of Life"); item.rarity = Rarity::Legendary("x".repeat(3), 9); }
    println!("{:?}", inv.iter().map(|i| (&i.name[..], &i.rarity)).collect::<Vec<_>>());
    println!("{:?} / {}", inv.take(ItemId(9)).unwrap_err(), inv.take(ItemId(7)).unwrap_err());
    println!("{}", inv.take(ItemId(1))?.name);
    println!("{:?} {:?}", inv.log, inv[0].is_none());
    println!("{:?}", "abc".parse::<ItemId>().map_err(|e| e.to_string()));
    let path = [V2 { x: 1.0, y: 2.0 }, V2 { x: 0.5, y: -2.0 }];
    let mut total: V2 = path.iter().copied().sum();
    total += 2.0 * path[0] - path[1];
    println!("{total:?} {:?}", path.iter().map(|p| p.x.hypot(p.y)).fold(f64::NEG_INFINITY, f64::max));
    let mut by_len: BTreeMap<usize, Vec<&str>> = BTreeMap::new();
    for w in "the quick brown fox jumps over the lazy dog".split_whitespace() { by_len.entry(w.len()).or_default().push(w); }
    for (len, words) in by_len.iter().rev() { println!("{len}: {}", words.join(",")); }
    let (short, long): (Vec<_>, Vec<_>) = by_len.into_values().flatten().partition(|w| w.len() < 4);
    println!("{short:?} {long:?}");
    let counts = "mississippi".chars().fold(HashMap::new(), |mut m, c| { *m.entry(c).or_insert(0usize) += 1; m });
    let mut counts: Vec<_> = counts.into_iter().collect();
    counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    println!("{counts:?}");
    Ok(())
}
