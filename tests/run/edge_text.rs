// Text, iterators and patterns at their edges.
fn classify(s: &str) -> &'static str {
    match s { "" => "empty", x if x.len() > 3 => "long", "a" | "b" => "ab", _ => "other" }
}
fn bucket(n: i32) -> char { match n { i32::MIN..=-1 => '-', 0 => '0', 1..=9 => 'd', 10.. => '+' } }
fn at(v: &[i32]) -> String {
    match v { [] => "none".into(), [x] => format!("one {x}"), [a, .., b] if a == b => format!("same {a}"), [a, mid @ .., b] => format!("{a} {} {b}", mid.len()) }
}
struct Countdown { n: u32 }
impl Iterator for Countdown { type Item = u32; fn next(&mut self) -> Option<u32> { if self.n == 0 { None } else { self.n -= 1; Some(self.n) } } }

fn main() {
    println!("{} {} {} {}", classify(""), classify("long"), classify("b"), classify("é"));
    println!("{}", [-5, 0, 5, 50].map(bucket).iter().collect::<String>());
    println!("{} | {} | {} | {}", at(&[]), at(&[1]), at(&[1, 2, 1]), at(&[1, 2, 3]));
    println!("{:?}", "a,b,,c,".split(',').collect::<Vec<_>>());
    println!("{:?}", "a,b,,c,".split_terminator(',').rev().collect::<Vec<_>>());
    println!("{:?} {:?}", "a=b=c".split_once('='), "a=b=c".rsplit_once('='));
    println!("{:?} {:?}", "a-b_c".split(['-', '_']).collect::<Vec<_>>(), "a1b22c".split(|c: char| c.is_ascii_digit()).collect::<Vec<_>>());
    println!("{:?} {:?}", "x.y.z".splitn(2, '.').collect::<Vec<_>>(), "%d(%w)".replace("%", "%%"));
    println!("{:?} {:?} {:?}", "  a b\t\n".trim(), "xxaxx".trim_matches('x'), "abcabc".trim_start_matches("abc"));
    println!("{:?} {:?} {:?}", "abc".strip_prefix("ab"), "abc".strip_suffix("x"), "[a]".find("[a"));
    println!("{:?}", "one\ntwo\r\n\nthree".lines().collect::<Vec<_>>());
    let mut s = String::from("añb");
    s.insert(1, '€'); s.insert_str(0, "«"); println!("{s} {:?} {:?}", s.pop(), s.remove(0));
    s.truncate(1); s.extend(['x', 'y']); s.push_str(&"z".repeat(3)); println!("{s} {:?}", s.chars().rev().collect::<String>());
    println!("{:?} {}", "straße 1".to_ascii_uppercase(), "AbC".to_lowercase());
    println!("{:?} {:?}", "tab\t\"q\" \\ \u{7f} é".to_string(), '\'');
    println!("{:?}", "a b c".char_indices().filter(|(_, c)| *c != ' ').map(|(i, _)| i).collect::<Vec<_>>());
    println!("{:?} {:?}", Countdown { n: 5 }.step_by(2).collect::<Vec<_>>(), Countdown { n: 3 }.chain(Countdown { n: 2 }).enumerate().last());
    let mut it = Countdown { n: 5 };
    println!("{:?} {:?} {:?}", it.by_ref().take(2).sum::<u32>(), it.next(), it.collect::<Vec<_>>());
    let mut p = [1, 1, 2, 3, 3].into_iter().peekable();
    let mut runs = vec![];
    while let Some(x) = p.next() { let mut n = 1; while p.next_if_eq(&x).is_some() { n += 1; } runs.push((x, n)); }
    println!("{runs:?}");
    println!("{:?}", (1..=3).flat_map(|a| (a..=3).map(move |b| (a, b))).filter(|(a, b)| (a + b) % 2 == 0).collect::<Vec<_>>());
    println!("{:?} {:?}", (0..0).max(), [1.5, 0.5].iter().cloned().fold(f64::INFINITY, f64::min));
    println!("{:?} {:?}", ["b", "a"].iter().zip(1..).unzip::<_, _, Vec<&&str>, Vec<i32>>(), [3, 1, 2].iter().is_sorted());
    println!("{:?} {:?}", [1, 2, 3, 4].iter().rev().skip(1).step_by(2).collect::<Vec<_>>(), (1..=4).product::<i32>());
    println!("{:?}", ["x", "yy", "zz"].iter().max_by_key(|s| s.len()).zip(["x", "yy", "zz"].iter().min_by_key(|s| s.len())));
    println!("{:?}", vec![vec![1], vec![], vec![2, 3]].concat().iter().map(|x| x * 2).try_fold(0i8, |a, x: i8| a.checked_add(x)));
    println!("{:?}", [1, 5, 2].iter().any(|x| *x > 4) && ![1].iter().all(|x| *x > 1));
    println!("{:>6}|{:-^7}|{:<4}|{:?}", "é", "ab", 'c', format_args!("{:03}", 7).to_string());
    println!("{0} {1} {0} {name}", 1, 2, name = "n");
    println!("{{}} {:?} {:?}", (1,), ());
    println!("{:6.2}|{:<8.3}|{:+.1}|{:08.2}|{:.3?}", 3.14159, 2.0, 1.25, -1.5, 1.0);
    println!("{:?} {:?}", "z".cmp("a"), "é".bytes().map(|b| b as u32).sum::<u32>());
    let words = ["apple", "bob"]; let [first, second] = words;
    println!("{}", first.bytes().zip(second.bytes()).filter(|(a, b)| a < b).count());
    println!("{:?}", "3 4 +".split(' ').map(|t| t.parse::<i32>().map_err(|e| e.to_string())).collect::<Vec<_>>());
}
