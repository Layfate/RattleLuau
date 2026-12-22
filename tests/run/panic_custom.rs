// A panic with the same message.
fn main() {
    println!("start");
    let n = 3; if n > 2 { panic!("n is {n}"); }
}
