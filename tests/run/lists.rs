// Vectors, slices and iterators.
#[derive(Debug, Clone, PartialEq)]
struct Item {
    name: String,
    n: i32,
}

fn sum(v: &[i32]) -> i32 {
    v.iter().sum()
}

fn bump(v: &mut Vec<i32>) {
    for x in v.iter_mut() {
        *x += 1;
    }
    v.push(0);
}

fn set_first(v: &mut [i32]) {
    v[0] = 99;
    v.swap(0, 1);
}

fn main() {
    let mut v = vec![5, 3, 8, 1];
    v.sort();
    println!("{v:?} {} {}", v.len(), sum(&v));
    v.sort_by(|a, b| b.cmp(a));
    println!("{v:?} {:?} {:?}", v.first(), v.last());
    bump(&mut v);
    set_first(&mut v);
    println!("{v:?} {}", sum(&v[1..3]));
    println!("{:?} {:?}", v.iter().max(), v.iter().min_by_key(|x| (**x - 4).abs()));
    println!("{:?} {:?}", v.iter().position(|&x| x == 99), v.binary_search(&1000));
    println!("{:?}", v.iter().map(|x| x * 2).filter(|x| x % 3 != 0).collect::<Vec<i32>>());
    println!("{:?}", v.iter().enumerate().map(|(i, x)| i as i32 * x).collect::<Vec<_>>());
    println!("{}", v.iter().fold(String::new(), |s, x| s + &x.to_string() + ","));
    println!("{} {}", v.iter().any(|&x| x > 50), v.iter().all(|&x| x > 50));
    println!("{:?}", v.iter().zip("abc".chars()).collect::<Vec<_>>());
    println!("{:?}", v.iter().rev().skip(1).step_by(2).collect::<Vec<_>>());
    println!("{:?}", v.iter().take_while(|x| **x != 2).count());
    println!("{:?} {:?}", v.chunks(2).collect::<Vec<_>>(), v.windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>());
    v.retain(|x| *x > 1);
    println!("{v:?}");
    v.extend([7, 7, 2]);
    v.dedup();
    println!("{v:?} {} {}", v.remove(1), v.swap_remove(0));
    println!("{v:?}");
    v.insert(1, 50);
    let tail = v.split_off(2);
    println!("{v:?} {tail:?}");
    let d: Vec<i32> = v.drain(..1).collect();
    println!("{d:?} {v:?}");
    v.append(&mut vec![1, 2, 3]);
    v.reverse();
    println!("{v:?} {}", v.contains(&2));
    println!("{:?} {:?}", v.get(1), v.get(100));
    if let Some(x) = v.get_mut(0) {
        *x *= 10;
    }
    println!("{v:?}");
    let mut items = vec![
        Item { name: "b".into(), n: 2 },
        Item { name: "a".into(), n: 2 },
        Item { name: "c".into(), n: 1 },
    ];
    items.sort_by_key(|i| i.n);
    println!("{:?}", items.iter().map(|i| i.name.as_str()).collect::<Vec<_>>());
    items.sort_by(|a, b| a.name.cmp(&b.name));
    items[0].n = 40;
    for item in &mut items {
        item.n += 1;
    }
    println!("{items:?}");
    let best = items.iter().max_by_key(|i| i.n).unwrap();
    println!("{}", best.name);
    let (big, small): (Vec<Item>, Vec<Item>) = items.into_iter().partition(|i| i.n > 2);
    println!("{} {}", big.len(), small.len());
    let nested = vec![vec![1, 2], vec![], vec![3]];
    println!("{:?} {}", nested.concat(), nested.iter().flatten().sum::<i32>());
    println!("{:?}", nested.iter().flat_map(|v| v.iter().map(|x| x * 10)).collect::<Vec<_>>());
    println!("{:?}", (1..=3).flat_map(|x| (0..x).map(move |y| (x, y))).collect::<Vec<_>>());
    println!("{:?}", (0..10).step_by(3).chain(20..22).collect::<Vec<_>>());
    println!("{:?} {:?}", (1..4).rev().collect::<Vec<_>>(), (1..=5).product::<i32>());
    println!("{:?}", ('a'..='e').collect::<String>());
    let mut it = [1, 2, 3, 4].iter().peekable();
    while let Some(x) = it.next() {
        if let Some(next) = it.peek() {
            print!("{x}<{next} ");
        } else {
            println!("{x}");
        }
    }
    let mut fs = vec![2.5, -1.0, 9.0];
    fs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!("{fs:?} {}", fs.iter().cloned().fold(f64::MIN, f64::max));
    println!("{:?}", fs.iter().sum::<f64>());
    let mut scan = (1..=4).scan(0, |acc, x| {
        *acc += x;
        Some(*acc)
    });
    println!("{:?} {:?}", scan.next(), scan.collect::<Vec<_>>());
    println!("{:?}", vec![1, 2, 3] == [1, 2, 3]);
    println!("{:?} {}", vec![1, 2] < vec![1, 3], [0u8; 4].len());
    println!("{:?}", v.iter().copied().reduce(|a, b| a.max(b)));
    println!("{:?}", v.iter().last());
    let (a, b): (Vec<i32>, Vec<char>) = vec![(1, 'a'), (2, 'b')].into_iter().unzip();
    println!("{a:?} {b:?}");
    let r: Result<Vec<i32>, String> = vec!["1", "x"].iter().map(|s| s.parse::<i32>().map_err(|e| e.to_string())).collect();
    println!("{r:?}");
    let mut arr = [3, 1, 2];
    arr.sort_unstable_by(|a, b| b.cmp(a));
    println!("{arr:?} {:?}", arr.map(|x| x * 2));
    let mut m = vec![vec!['.'; 3]; 2];
    m[1][2] = '#';
    for row in &m {
        println!("{}", row.iter().collect::<String>());
    }
    v.rotate_left(1);
    v.truncate(2);
    println!("{v:?} {:?}", v.split_first());
    v.fill(4);
    v.resize(4, 0);
    println!("{v:?}");
}
