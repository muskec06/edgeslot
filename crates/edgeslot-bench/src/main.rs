//! Benchmarks for Edgeslot. Real measurements arrive in step 06; until then
//! this binary only accepts the flags scripts will call it with.

fn main() {
    let quick = std::env::args().any(|a| a == "--quick");
    println!("edgeslot-bench: no benchmarks yet (quick={quick}); results: not measured");
}
