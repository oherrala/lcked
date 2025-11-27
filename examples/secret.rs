use lcked;

fn main() {
    let sala = String::from("salasalasalasalasalasalasalasalasalasalasalasalasalasalasalasala");
    let lcked = lcked::LockedBox::try_from(sala).unwrap();
    lcked
        .slice_with(|s| {
            let t = std::str::from_utf8(s).unwrap();
            println!("{t}");
        })
        .unwrap();
}
