// The rest of `str`, `String`, `char` and formatting.
use std::fmt::{self, Display};
use std::str::FromStr;

struct Tag<T>(T);
impl<T: Display> Display for Tag<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[")?;
        self.0.fmt(f)?;
        f.write_str("]")
    }
}

struct Padded;
impl Display for Padded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if f.alternate() {
            return f.pad("alt");
        }
        match (f.width(), f.precision()) {
            (Some(w), Some(p)) => write!(f, "w{w}p{p}"),
            _ => f.pad("pad"),
        }
    }
}

#[derive(Debug, PartialEq)]
struct Rgb(u8, u8, u8);
impl FromStr for Rgb {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let s = s.strip_prefix('#').ok_or("no #")?;
        let part = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| e.to_string());
        Ok(Rgb(part(0)?, part(2)?, part(4)?))
    }
}

#[derive(Debug, Clone, Default)]
#[allow(dead_code)]
struct Deep {
    name: String,
    unit: (),
    tuple: (i32, f64),
    list: Vec<Option<i32>>,
    none: Option<Box<Deep>>,
}

fn main() {
    println!("{} {:>6} {:<5.1}|", Tag(5), Tag("ab"), Tag(1.25));
    println!("{Padded} {Padded:>5} {Padded:#} {Padded:4.2} {Padded:-^9}");
    println!("{:?} {:?}", "#ff0080".parse::<Rgb>(), Rgb::from_str("ff"));
    println!("{:?}", "#zz0000".parse::<Rgb>());
    let deep = Deep { list: vec![Some(1), None], none: Some(Box::default()), ..Default::default() };
    println!("{deep:?}");
    println!("{deep:#?}");
    println!("{:?} {:#?}", (1,), (1, "a"));
    println!("{:5}|{:<5}|{:^5}|{:>5}|{:?}", true, 'c', "é", 'd', ());
    println!("{:02}:{:02} {:>+5} {:#06x} {:#b}", 5, 7, 3, 255, 5);
    println!("{:3}|{:<3}|{:^3}|{:03}", -5, -5, -5, -5);
    println!("{:>1$} {:>width$.prec$} {2}", 7, 5, 9, width = 7, prec = 2);
    println!("{0:?} {0:5?} {1:.1?} {2:02?}", "a", 2.55, [1, 2]);
    let s = "Hello, World";
    println!("{:?} {:?} {:?}", s.split_at(5), s.rsplit_once('o'), s.char_indices().nth(3));
    println!("{} {}", s.to_ascii_uppercase(), s.to_ascii_lowercase());
    println!("{} {}", s.is_ascii(), "é".is_ascii());
    println!("{:?} {:?}", "xxaxx".trim_matches('x'), "xxaxx".trim_start_matches("x"));
    println!("{:?} {:?}", "12ab34".trim_end_matches(|c: char| c.is_ascii_digit()), "a.b.".split_terminator('.').collect::<Vec<_>>());
    println!("{:?} {:?}", "a, b;c".split([',', ';']).collect::<Vec<_>>(), "a1b2".split(|c: char| c.is_numeric()).collect::<Vec<_>>());
    println!("{:?} {:?}", "a-b-c".rsplit('-').collect::<Vec<_>>(), "a-b-c".rsplitn(2, '-').collect::<Vec<_>>());
    println!("{:?} {:?}", "a-b".split_inclusive('-').collect::<Vec<_>>(), "abcabc".matches("bc").count());
    println!("{:?} {:?}", "abcabc".match_indices('b').collect::<Vec<_>>(), "ab cd".split_ascii_whitespace().last());
    println!("{:?} {:?}", "".split(',').collect::<Vec<_>>(), "".lines().count());
    println!("{:?} {:?}", "abc".split("").collect::<Vec<_>>(), "aXX".split("X").collect::<Vec<_>>());
    println!("{} {}", "a".is_char_boundary(1), "é".is_char_boundary(1));
    println!("{:?} {:?}", "ab".as_bytes(), "ab".to_string().into_bytes());
    println!("{:?} {:?}", "é".get(0..1), "abc".get(1..));
    println!("{:?} {:?}", "x".parse::<char>(), "true".parse::<bool>());
    println!("{:?} {:?}", "xy".parse::<char>().map_err(|e| e.to_string()), "yes".parse::<bool>().map_err(|e| e.to_string()));
    println!("{:?} {:?}", "text".parse::<String>(), String::from('c'));
    let mut t = String::with_capacity(5);
    t += "hello world";
    t.retain(|c| c != 'l');
    println!("{t} {:?} {:?}", t.pop(), t.split_off(4));
    t.replace_range(1..3, "EY");
    println!("{t} {:?} {:?}", t.drain(..2).collect::<String>(), t.as_str());
    t.extend("xyz".chars());
    t.make_ascii_uppercase();
    println!("{t} {:?} {:?}", t.chars().max(), t.bytes().next());
    println!("{:?} {:?}", 'a'.is_alphanumeric(), 'Z'.is_uppercase());
    println!("{:?} {:?} {:?}", 'z'.is_lowercase(), '\n'.is_control(), '\u{85}'.is_control());
    println!("{:?} {:?}", 'F'.is_ascii_hexdigit(), '!'.is_ascii_punctuation());
    println!("{:?} {:?} {:?}", 'q'.is_ascii_uppercase(), 'q'.is_ascii_lowercase(), 'q'.is_ascii_alphabetic());
    println!("{:?} {:?} {:?}", 'a'.to_uppercase().next(), 'Q'.to_lowercase().to_string(), 'q'.is_ascii());
    println!("{:?} {:?} {:?}", char::from_u32(0x41), char::from_u32(0xD800), char::from(66));
    println!("{:?} {:?}", '7'.is_digit(8), '9'.is_digit(8));
    println!("{:?} {:?}", 'a'..='c', ('a'..'d').collect::<Vec<_>>());
    println!("{:?} {:?}", b'a', b"ab");
    println!("{:?} {:?}", b'a'.is_ascii_digit(), (b'a' + 2) as char);
    println!("{:?} {}", "tab\there \"q\" \u{1F600}", r#"raw "x" \n"#);
    println!("{}", "multi \
              line");
    println!("{:?} {:?}", "a" == String::from("a"), String::from("b") > "a".to_string());
    println!("{}", String::from("a") + "b" + &String::from("c"));
    println!("{:?}", format_args!("{} {}", 1, 2).to_string());
    println!("{:?}", "zebra apple".split(' ').map(str::to_owned).min());
    let name = "w";
    println!("{name:?} {name:>4} {0:>1$}", name, 3);
    println!("{}", concat!("a", 1, 2.5, true));
}
