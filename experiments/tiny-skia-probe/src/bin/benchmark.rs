//! Comparative host observations, not guest compositor or input latency.
use indianos_tiny_skia_probe::{scalar_rect,candidate_rect,candidate_rounded,BYTES};
use std::{hint::black_box,time::Instant};

fn main() {
    const ITERATIONS:usize=300;
    let mut pixels=vec![0;BYTES];
    for round in 0..5 {
        let methods:[(&str,fn(&mut [u8])->bool);3]=[
            ("scalar_rect",scalar_rect),("candidate_rect",candidate_rect),("candidate_rounded",candidate_rounded)
        ];
        for index in 0..methods.len() {
            let (name,draw)=methods[(index+round)%methods.len()];
            let start=Instant::now();
            for _ in 0..ITERATIONS {
                pixels.fill(0);
                assert!(draw(black_box(&mut pixels)));
                black_box(&pixels);
            }
            println!("round={round} method={name} frames={ITERATIONS} elapsed_ns={} scope=host_clear_and_draw",start.elapsed().as_nanos());
        }
    }
}
