//! Report regions with repeated events in the bundled sample.

use foundry_rust_template::count_events;

fn main() {
    let input = include_str!("../regions.txt");

    for (region, count) in count_events(input) {
        if count > 1 {
            println!("{region} had {count} events");
        }
    }
}
