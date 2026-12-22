// The rest of the slice, `Vec`, `VecDeque`, map and set methods.
use std::collections::*;

fn main() {
    let mut v: Vec<i32> = Vec::with_capacity(10);
    println!("{} {}", v.len(), v.is_empty());
    v.extend_from_slice(&[1, 2, 3, 4, 5, 6]);
    v.reserve(5);
    v.retain_mut(|x| {
        *x *= 2;
        *x % 3 != 0
    });
    println!("{v:?}");
    v.rotate_right(1);
    v.dedup_by_key(|x| *x / 5);
    println!("{v:?} {:?} {:?}", v.as_slice(), v.split_last());
    if let Some(x) = v.first_mut() {
        *x = 100;
    }
    v.as_mut_slice().sort_unstable();
    println!("{v:?} {} {}", v.starts_with(&[2]), v.ends_with(&[100]));
    println!("{:?} {:?} {:?}", v.get(0..2), v.get(1..=2), v.get(5..));
    println!("{:?} {:?} {:?}", v.get(..2), v.get(..=0), v.get(2..1));
    println!("{:?} {:?}", &v[..=1], v[1..].to_vec());
    v.sort_unstable_by_key(|x| -x);
    println!("{v:?} {:?}", v.iter().rev().copied().collect::<Box<[i32]>>());
    v.clear();
    println!("{v:?} {:?} {:?}", v.pop(), v.first());
    let parts: [&[i32]; 2] = [&[1, 2], &[3]];
    println!("{:?} {:?} {}", parts.concat(), [[1, 2], [3, 4]].concat(), ["a", "b"].concat());
    let mut v = vec![1, 2, 3, 4, 5, 6, 7];
    println!("{:?}", v.chunks_exact(3).map(|c| c.iter().sum::<i32>()).collect::<Vec<_>>());
    println!("{:?}", v.rchunks(3).collect::<Vec<_>>());
    println!("{:?}", v.split(|x| x % 3 == 0).collect::<Vec<_>>());
    println!("{} {:?}", v.partition_point(|x| *x < 4), v.binary_search_by_key(&10, |x| x * 2));
    println!("{:?}", v.splice(1..3, [20, 30, 40]).collect::<Vec<_>>());
    println!("{v:?} {:?}", v.drain(2..).collect::<Vec<_>>());
    println!("{v:?}");
    v.resize_with(4, Default::default);
    println!("{v:?} {:?}", v.iter().skip(1).any(|x| *x == 0));
    v[1..3].iter().for_each(|x| print!("{x} "));
    v.copy_from_slice(&[9, 8, 7, 6]);
    println!("{v:?} {:?}", v.repeat(2));
    v.swap(0, 3);
    v.extend(&[1, 2]);
    println!("{v:?} {}", v.is_sorted());
    println!("{:?}", v.iter().copied().map(i64::from).collect::<LinkedOrVec>());
    let mut grid = vec![vec![0; 2]; 2];
    for (y, row) in grid.iter_mut().enumerate() {
        for (x, cell) in row.iter_mut().enumerate() {
            *cell = x + y * 10;
        }
    }
    println!("{grid:?} {}", grid.iter().map(|r| r.len()).sum::<usize>());
    grid[0][0] = grid[1][1];
    println!("{grid:?}");

    let mut q: VecDeque<i32> = VecDeque::from(vec![1, 2, 3]);
    q.extend([4, 5]);
    q[0] = 10;
    println!("{q:?} {} {:?} {:?}", q[1], q.front(), q.get(9));
    println!("{:?} {:?} {}", q.pop_back(), q.iter().rev().collect::<Vec<_>>(), q.contains(&2));
    q.rotate_left(1);
    q.retain(|x| *x != 3);
    q.push_front(0);
    if let Some(x) = q.back_mut() {
        *x += 1;
    }
    println!("{q:?} {:?} {:?}", q.remove(1), q.iter().sum::<i32>());
    q.insert(1, 77);
    q.truncate(2);
    println!("{q:?}");
    println!("{:?}", q.into_iter().collect::<Vec<_>>());

    let mut m: BTreeMap<String, i32> = BTreeMap::new();
    for w in "the cat the dog the end".split(' ') {
        *m.entry(w.to_string()).or_insert(0) += 1;
    }
    println!("{m:?} {:?} {}", m.last_key_value(), m["the"]);
    for (k, v) in &mut m {
        *v += k.len() as i32;
    }
    println!("{:?}", m.values().collect::<Vec<_>>());
    println!("{:?}", m.pop_first());
    m.retain(|_, v| *v > 4);
    println!("{m:?} {:?} {:?}", m.pop_last(), m.contains_key("dog"));
    m.extend([("z".to_string(), 1), ("a".to_string(), 2)]);
    if let Some(x) = m.get_mut("z") {
        *x = 5;
    }
    m.entry("z".into()).and_modify(|x| *x += 1).or_default();
    println!("{:?} {:?}", m.clone().into_keys().collect::<Vec<_>>(), m.clone().into_values().collect::<Vec<_>>());
    println!("{:?}", m.range("b".to_string()..).map(|(k, v)| format!("{k}{v}")).collect::<Vec<_>>());
    println!("{} {:?}", m == m.clone(), m.iter().next_back());
    let (x, y) = (BTreeMap::from([(1, 'b'), (2, 'a')]), BTreeMap::from([(1, 'a'), (3, 'a')]));
    println!("{:?}", x.cmp(&y));

    let mut s: BTreeSet<i32> = [5, 1, 3].into_iter().collect();
    println!("{} {} {:?}", s.insert(2), s.insert(5), s);
    println!("{:?} {:?} {:?}", s.first(), s.last(), s.range(2..=3).collect::<Vec<_>>());
    println!("{} {} {:?}", s.remove(&1), s.contains(&1), s.pop_first());
    let t = BTreeSet::from([3, 9]);
    println!("{:?} {:?}", s.union(&t).collect::<Vec<_>>(), s.intersection(&t).collect::<Vec<_>>());
    println!("{:?} {}", s.difference(&t).collect::<Vec<_>>(), s.is_subset(&t));

    let mut h: HashMap<(i32, i32), &str> = HashMap::from([((1, 2), "a")]);
    h.extend([((3, 4), "b")]);
    println!("{:?} {} {:?}", h.get(&(1, 2)), h.len(), h.get_key_value(&(3, 4)));
    println!("{:?} {:?}", h.remove_entry(&(1, 2)), h.get(&(1, 2)));
    println!("{h:?} {}", h == HashMap::from([((3, 4), "b")]));
    println!("{:?} {:?}", h.keys().next(), h.values().next());
    println!("{:?} {}", h.drain().collect::<Vec<_>>(), h.is_empty());
    let mut inv: HashMap<Vec<u8>, Option<bool>> = HashMap::new();
    inv.insert(vec![1, 2], Some(true));
    inv.insert(vec![], None);
    println!("{:?} {:?} {:?}", inv.get(&vec![1, 2]), inv.get(&vec![]), inv.get(&vec![9]));
    println!("{:?}", inv.into_values().flatten().collect::<Vec<_>>());
    let mut a: HashSet<char> = "hello".chars().collect();
    let b: HashSet<char> = "help".chars().collect();
    let mut d: Vec<_> = a.symmetric_difference(&b).collect();
    d.sort();
    println!("{d:?} {} {}", a.is_disjoint(&b), a.len());
    a.retain(|c| *c != 'o');
    println!("{} {} {}", a.is_subset(&b), a.remove(&'h'), a.take(&'q').is_none());
    let mut heap = BinaryHeap::from([3, 1, 4]);
    heap.push(9);
    println!("{:?} {:?} {}", heap.pop(), heap.peek(), heap.len());
    println!("{:?}", heap.into_sorted_vec());
}

#[derive(Debug)]
struct LinkedOrVec(Vec<i64>);
impl FromIterator<i64> for LinkedOrVec {
    fn from_iter<I: IntoIterator<Item = i64>>(iter: I) -> Self {
        LinkedOrVec(iter.into_iter().map(|x| x + 1).collect())
    }
}
