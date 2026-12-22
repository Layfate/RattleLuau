// A panic with the same message.
fn main() {
    println!("start");
    let a = 1; assert_eq!(a + 1, 3, "sum of {a}");
}
