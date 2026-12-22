//# missing brace
fn main() { let x = 1;
//# missing semicolon
fn main() { let x = 1 let y = 2; }
//# unclosed text
fn main() { println!("a); }
//# bad format
fn main() { println!("{} {}", 1); }
//# unused format argument
fn main() { println!("{}", 1, 2); }
//# bad character
fn main() { let x = 1 € 2; }
