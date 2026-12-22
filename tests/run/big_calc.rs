use std::collections::HashMap;
use std::iter::Peekable;
use std::str::Chars;
use std::rc::Rc;

#[derive(Debug, Clone, PartialEq)]
enum Token { Num(f64), Ident(String), Op(char), LParen, RParen, Comma }

struct Lexer<'a> { chars: Peekable<Chars<'a>> }
impl<'a> Lexer<'a> { fn new(s: &'a str) -> Self { Lexer { chars: s.chars().peekable() } } }
impl<'a> Iterator for Lexer<'a> {
    type Item = Result<Token, String>;
    fn next(&mut self) -> Option<Self::Item> {
        while self.chars.next_if(|c| c.is_whitespace()).is_some() {}
        let c = *self.chars.peek()?;
        Some(Ok(match c {
            '0'..='9' | '.' => {
                let mut s = String::new();
                while let Some(&d) = self.chars.peek() {
                    if d.is_ascii_digit() || d == '.' { s.push(d); self.chars.next(); } else { break }
                }
                match s.parse() { Ok(n) => Token::Num(n), Err(_) => return Some(Err(format!("bad number {s:?}"))) }
            }
            c if c.is_alphabetic() => {
                let mut s = String::new();
                while let Some(d) = self.chars.next_if(|d| d.is_alphanumeric() || *d == '_') { s.push(d); }
                Token::Ident(s)
            }
            '(' => { self.chars.next(); Token::LParen }
            ')' => { self.chars.next(); Token::RParen }
            ',' => { self.chars.next(); Token::Comma }
            '+' | '-' | '*' | '/' | '^' => { self.chars.next(); Token::Op(c) }
            other => return Some(Err(format!("unexpected {other:?}"))),
        }))
    }
}

#[derive(Debug, Clone)]
enum Expr {
    Num(f64),
    Var(String),
    Neg(Box<Expr>),
    Bin(Box<Expr>, char, Box<Expr>),
    Call { name: String, args: Vec<Expr> },
}

struct Parser { toks: Vec<Token>, pos: usize }
type PResult = Result<Expr, String>;
impl Parser {
    fn parse(src: &str) -> PResult {
        let toks = Lexer::new(src).collect::<Result<Vec<_>, _>>()?;
        let mut p = Parser { toks, pos: 0 };
        let e = p.expr(0)?;
        match p.peek() { None => Ok(e), Some(t) => Err(format!("leftover {t:?}")) }
    }
    fn peek(&self) -> Option<&Token> { self.toks.get(self.pos) }
    fn bump(&mut self) -> Option<Token> { let t = self.toks.get(self.pos).cloned(); self.pos += 1; t }
    fn power(op: char) -> (u8, u8) { match op { '+' | '-' => (1, 2), '*' | '/' => (3, 4), '^' => (8, 7), _ => unreachable!("{op}") } }
    fn expr(&mut self, min: u8) -> PResult {
        let mut left = match self.bump().ok_or_else(|| "unexpected end".to_owned())? {
            Token::Num(n) => Expr::Num(n),
            Token::Op('-') => Expr::Neg(Box::new(self.expr(5)?)),
            Token::LParen => { let e = self.expr(0)?; if self.bump() != Some(Token::RParen) { return Err("expected )".into()); } e }
            Token::Ident(name) if self.peek() == Some(&Token::LParen) => {
                self.bump();
                let mut args = vec![];
                if self.peek() != Some(&Token::RParen) {
                    loop {
                        args.push(self.expr(0)?);
                        if let Some(Token::Comma) = self.peek() { self.pos += 1; continue; }
                        break;
                    }
                }
                let Some(Token::RParen) = self.bump() else { return Err(format!("unclosed call of {name}")) };
                Expr::Call { name, args }
            }
            Token::Ident(name) => Expr::Var(name),
            t => return Err(format!("unexpected {t:?}")),
        };
        while let Some(&Token::Op(op)) = self.peek() {
            let (l, r) = Self::power(op);
            if l < min { break; }
            self.bump();
            let right = self.expr(r)?;
            left = Expr::Bin(Box::new(left), op, Box::new(right));
        }
        Ok(left)
    }
}

type Func = Rc<dyn Fn(&[f64]) -> Result<f64, String>>;
struct Env<'p> { vars: HashMap<String, f64>, funcs: HashMap<&'static str, Func>, parent: Option<&'p Env<'p>> }
impl<'p> Env<'p> {
    fn var(&self, n: &str) -> Option<f64> { self.vars.get(n).copied().or_else(|| self.parent.and_then(|p| p.var(n))) }
    fn func(&self, n: &str) -> Option<Func> { self.funcs.get(n).cloned().or_else(|| self.parent?.func(n)) }
    fn eval(&self, e: &Expr) -> Result<f64, String> {
        Ok(match e {
            Expr::Num(n) => *n,
            Expr::Var(v) => self.var(v).ok_or(format!("unknown {v}"))?,
            Expr::Neg(e) => -self.eval(e)?,
            Expr::Bin(a, op, b) => {
                let (a, b) = (self.eval(a)?, self.eval(b)?);
                match op { '+' => a + b, '-' => a - b, '*' => a * b, '/' if b == 0.0 => return Err("divide by zero".into()), '/' => a / b, '^' => a.powf(b), _ => unreachable!() }
            }
            Expr::Call { name, args } => {
                let args = args.iter().map(|a| self.eval(a)).collect::<Result<Vec<f64>, String>>()?;
                self.func(name).ok_or_else(|| format!("no function {name}"))?(&args)?
            }
        })
    }
}
fn show(e: &Expr) -> String {
    match e {
        Expr::Num(n) => n.to_string(),
        Expr::Var(v) => v.clone(),
        Expr::Neg(e) => format!("-{}", show(e)),
        Expr::Bin(a, op, b) => format!("({} {op} {})", show(a), show(b)),
        Expr::Call { name, args } => format!("{name}({})", args.iter().map(show).collect::<Vec<_>>().join(", ")),
    }
}
fn main() {
    let mut funcs: HashMap<&'static str, Func> = HashMap::new();
    funcs.insert("max", Rc::new(|a| a.iter().copied().reduce(f64::max).ok_or("max of nothing".to_string())));
    funcs.insert("sqrt", Rc::new(|a| match a { [x] if *x >= 0.0 => Ok(x.sqrt()), [_] => Err("negative".into()), _ => Err(format!("sqrt takes 1, got {}", a.len())) }));
    let root = Env { vars: HashMap::from([("pi".to_string(), 3.0)]), funcs, parent: None };
    let env = Env { vars: [("x".to_string(), 4.0)].into_iter().collect(), funcs: HashMap::new(), parent: Some(&root) };
    for src in ["1 + 2 * 3", "-x ^ 2", "2 ^ 3 ^ 2", "(1 + 2) * -3", "max(1, x, sqrt(16) + pi)", "max()", "sqrt(1, 2)", "sqrt(0-1)", "1 / (x - 4)", "1 +", "foo(1)", "y", "1 $ 2", "1.2.3", "max(1", "1 2", "0.1 + 0.2"] {
        let r = Parser::parse(src).and_then(|e| { let v = env.eval(&e)?; Ok((show(&e), v)) });
        match r { Ok((s, v)) => println!("{src} => {s} = {v}"), Err(e) => println!("{src} => error: {e}") }
    }
}
