// Copies out of `&mut`: later changes don't reach them.
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
struct Bag {
    coins: i32,
    items: Vec<String>,
}

fn main() {
    let mut bags = HashMap::from([(1, Bag { coins: 5, items: vec!["hat".to_string()] })]);
    let mut copy = bags.get_mut(&1).cloned().unwrap();
    copy.items.push("pet".to_string());
    copy.coins += 1;
    println!("{copy:?} {:?}", bags[&1]);
    println!("{:?}", bags.get_mut(&2).cloned());

    let mut lists = vec![vec![1, 2], vec![3]];
    let mut last = lists.last_mut().cloned().unwrap_or_default();
    last.push(4);
    println!("{last:?} {lists:?}");

    let mut numbers = [1, 2, 3];
    let first = numbers.first_mut().copied();
    numbers[0] = 9;
    println!("{first:?} {:?} {numbers:?}", numbers.iter_mut().max().cloned());

    // References that can change things compare as what they refer to.
    let mut bags = [("a", 3), ("b", 7), ("c", 5)];
    if let Some((_, best)) = bags.iter_mut().map(|(name, coins)| (*name, coins)).max_by(|a, b| a.1.cmp(&b.1)) {
        *best = 0;
    }
    println!("{bags:?}");
    let (mut a, mut b) = (1, 2);
    let (x, y) = (&mut a, &mut b);
    println!("{} {} {:?}", x < y, x == y, x.cmp(&y));
    *x += 1;
    println!("{}", x == y);
}
