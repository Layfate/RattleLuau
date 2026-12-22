// A panic with the same message.
fn main() {
    println!("start");
    let v: Vec<i32> = vec![]; let x: Option<&i32> = v.first(); println!("a"); println!("{}", x.unwrap());
}
