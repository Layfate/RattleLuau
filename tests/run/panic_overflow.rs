// A panic with the same message.
fn main() {
    println!("start");
    let v: Vec<i32> = vec![i32::MAX]; println!("{}", v[0]); let s: i32 = v.iter().sum::<i32>() + 1; println!("{s}");
}
