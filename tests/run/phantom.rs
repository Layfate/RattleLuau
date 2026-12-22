// Types that are only there for the checker.
use std::marker::PhantomData;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
struct Id<T> {
    n: u32,
    of: PhantomData<T>,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
struct Player;
#[derive(Clone, Copy, PartialEq, Eq, Default)]
struct Item;

impl<T> Id<T> {
    fn new(n: u32) -> Self {
        Id { n, of: PhantomData }
    }
}

struct Tag<T>(PhantomData<T>, &'static str);

fn player(id: Id<Player>) -> String {
    format!("player {}", id.n)
}

fn main() {
    let ann = Id::new(3);
    let copy = ann;
    println!("{} {}", player(ann), ann == copy);
    println!("{}", Id::<Item>::new(3) == Id::default());
    let tag = Tag::<Item>(PhantomData, "item");
    let Tag(_, name) = &tag;
    println!("{name} {}", tag.1);
}
