//! Referência local de custo por mapa, sem medir geração de dados ou E/S.
use melkor_boot::{Descriptor, Kind, LOW, PAGE, physical_memory};
use std::hint::black_box;
use std::time::Instant;

fn main() {
    for count in [16, 64, 256] {
        for (name, spacing) in [("contíguo", 1), ("fragmentado", 2)] {
            let mut input: Vec<_> = (0..count)
                .map(|i| Descriptor {
                    start: LOW + i * spacing * PAGE,
                    pages: 1,
                    kind: Kind::Conventional,
                })
                .collect();
            for order in ["crescente", "decrescente"] {
                let mut samples = [0; 11];
                for sample in &mut samples {
                    let start = Instant::now();
                    for _ in 0..1000 {
                        let map =
                            physical_memory::<256>(black_box(&input).iter().copied()).unwrap();
                        black_box(&map);
                    }
                    *sample = start.elapsed().as_nanos() / 1000;
                }
                samples.sort_unstable();
                println!("{count:3}   {name:12} {order:12} {:6} ns/mapa", samples[5]);
                input.reverse();
            }
        }
    }
}
