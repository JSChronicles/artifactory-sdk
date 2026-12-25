//! Look up counts for a fixed list of regions, including one with no events.

use foundry_rust_template::count_events;

fn main() {
    let counts = count_events("us-east-1\nus-east-1\nus-west-2\n");

    for region in ["us-east-1", "eu-west-1"] {
        let count = counts.get(region).copied().unwrap_or_default();
        println!("{region} {count}");
    }
}
