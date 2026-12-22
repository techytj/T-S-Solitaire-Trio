//! Loads a progress file and writes it back: does everything in it survive?
fn main() {
    let f = std::env::args().nth(1).expect("a progress.json");
    let old: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
    let p: tstrio_core::progress::Progress = serde_json::from_value(old.clone()).unwrap();
    let new = serde_json::to_value(&p).unwrap();
    for (k, v) in old.as_object().unwrap() {
        let same = if k == "settings" { v.as_object().unwrap().iter().all(|(a, b)| new[k][a] == *b) } else { new[k] == *v };
        if k == "settings" { for (a, b) in v.as_object().unwrap() { if new[k][a] != *b { println!("  {a}: {b} -> {}", new[k][a]); } } }
        println!("{k:16} {}", if same { "kept" } else { "CHANGED" });
    }
}
