// A panic with the same message.
fn main() {
    println!("start");
    let r: Result<i32, String> = Err("why".into()); r.expect("it works");
}
