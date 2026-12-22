// A panic with the same message.
fn main() {
    println!("start");
    let v: Vec<u8> = Vec::new(); println!("{}", v.len() - 1);
}
