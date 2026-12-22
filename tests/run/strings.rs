// Text, with characters of more than one byte.
use std::fmt::Write;

fn main() {
    let s = String::from("héllo wörld");
    println!("{} {}", s.len(), s.chars().count());
    println!("{} {}", "hello".to_uppercase(), "ABC Def".to_lowercase());
    println!("{:?}", s.char_indices().filter(|(_, c)| !c.is_ascii()).collect::<Vec<_>>());
    println!("{} {}", &s[..3], &s[3..]);
    println!("{:?}", s.split(' ').collect::<Vec<_>>());
    println!("{:?}", "a,b,,c".split(',').collect::<Vec<_>>());
    println!("{:?}", "  a  b c ".split_whitespace().collect::<Vec<_>>());
    println!("{:?}", "one\ntwo\r\nthree\n".lines().collect::<Vec<_>>());
    println!("{:?} {:?}", "k=v=w".split_once('='), "none".split_once('='));
    println!("{:?}", "a-b-c".splitn(2, '-').collect::<Vec<_>>());
    println!("[{}] [{}] [{}]", "  x ".trim(), "  x ".trim_start(), "  x ".trim_end());
    println!("{:?} {:?}", "prefix-x".strip_prefix("prefix-"), "x".strip_suffix("y"));
    println!("{} {}", "aXbXc".replace('X', "--"), "aaa".replacen("a", "b", 2));
    println!("{:?} {:?} {:?}", "hello".find('l'), "hello".rfind("l"), "hello".find("zz"));
    println!("{} {} {}", "hello".starts_with("he"), "hello".ends_with('o'), "hello".contains("ell"));
    println!("{}", "ab".repeat(3));
    println!("{}", s.chars().rev().collect::<String>());
    println!("{:?}", "héy".bytes().collect::<Vec<u8>>());
    let mut t = String::new();
    t.push('a');
    t.push_str("bcd");
    t += "ef";
    t.insert(1, 'é');
    t.insert_str(0, ">>");
    println!("{t} {:?} {t}", t.clone().pop());
    println!("{:?} {t}", t.remove(3));
    t.truncate(4);
    println!("{t} {}", t.is_empty());
    t.clear();
    println!("[{t}] {}", t.is_empty());
    write!(t, "{}-{:?}", 1, "q\"uote\n").unwrap();
    writeln!(t, "!").unwrap();
    print!("{t}");
    println!("{:?} {:?} {:?}", "tab\t\\", 'x', '\'');
    println!("{:?} {:?}", "it's", "\u{1}\u{7f}é");
    println!("{:>6}|{:<6}|{:^6}|{:*^7}|{:.2}", "ab", "cd", "ef", "x", "truncated");
    println!("{:>w$}|{:>1$}|{:.*}", 7, 4, 2, 1.23456, w = 5);
    println!("{}", ["a", "b", "c"].join("+"));
    println!("{}", vec!["x".to_string(), "y".to_string()].concat());
    println!("{:?}", "abc".chars().map(|c| ((c as u8) + 1) as char).collect::<String>());
    println!("{} {}", "abc" < "abd", "Z" < "a");
    println!("{:?} {:?}", "b".cmp("a"), "a".partial_cmp("b"));
    println!("{:?} {:?}", 'z'.to_digit(36), char::from_digit(7, 10));
    println!("{} {} {}", 'a'.is_alphabetic(), '1'.is_numeric(), ' '.is_whitespace());
    println!("{} {}", 'é'.len_utf8(), 'a'.to_ascii_uppercase());
    println!("{:?}", "3 4 x 5".split(' ').filter_map(|p| p.parse::<i32>().ok()).collect::<Vec<_>>());
    println!("{:?}", "a1b22".chars().filter(char::is_ascii_digit).collect::<String>());
    println!("{}", "x".eq_ignore_ascii_case("X"));
    let words = vec!["apple", "bob", "cat"];
    let caps: Vec<String> = words
        .iter()
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        })
        .collect();
    println!("{caps:?}");
    println!("{{}} {{{}}} `{}`", 1, "$x");
    println!("{}", "nul\0byte".len());
    println!("{:?} {:?}", "abc".chars().nth(1), "abc".get(0..2));
}
