// cargo run --example upstream_benchmark --release

use rand::{RngExt as _, SeedableRng as _};
use std::hint::black_box;
use std::time::{Duration, Instant};

const SAMPLES: usize = 10000;
const ITERATIONS: usize = 1000;

struct MeanAndVariance {
    n: i64,
    mean: f64,
    m2: f64,
}

impl MeanAndVariance {
    fn new() -> Self {
        MeanAndVariance {
            n: 0,
            mean: 0.0,
            m2: 0.0,
        }
    }

    fn update(&mut self, duration: Duration, conversions: usize) {
        let x = duration.as_nanos() as f64 / conversions as f64;
        self.n += 1;
        let d = x - self.mean;
        self.mean += d / self.n as f64;
        let d2 = x - self.mean;
        self.m2 += d * d2;
    }

    fn variance(&self) -> f64 {
        self.m2 / (self.n - 1) as f64
    }

    fn stddev(&self) -> f64 {
        self.variance().sqrt()
    }
}

fn measure<T: Copy>(
    samples: impl Iterator<Item = T>,
    iterations: usize,
    classic: bool,
    mut format: impl FnMut(T) -> usize,
) -> (MeanAndVariance, usize) {
    let mut mv = MeanAndVariance::new();
    let mut throwaway = 0;
    if classic {
        for sample in samples {
            let start = Instant::now();
            for _ in 0..iterations {
                throwaway += format(sample);
            }
            mv.update(start.elapsed(), iterations);
        }
    } else {
        let samples: Vec<_> = samples.collect();
        for _ in 0..iterations {
            let start = Instant::now();
            for &sample in &samples {
                throwaway += format(sample);
            }
            mv.update(start.elapsed(), samples.len());
        }
    }
    (mv, throwaway)
}

macro_rules! benchmark {
    ($name:ident, $ty:ident) => {
        fn $name(classic: bool) -> usize {
            let mut rng = rand_xorshift::XorShiftRng::from_seed([123u8; 16]);
            let samples = (0..SAMPLES).map(|_| loop {
                let f = $ty::from_bits(rng.random());
                if f.is_finite() {
                    break f;
                }
            });
            let (mv, throwaway) = measure(samples, ITERATIONS, classic, |f| {
                ryu::Buffer::new().format_finite(black_box(f)).len()
            });
            println!(
                "{:12} {:8.3} {:8.3}",
                concat!(stringify!($name), ":"),
                mv.mean,
                mv.stddev(),
            );
            throwaway
        }
    };
}

benchmark!(pretty32, f32);
benchmark!(pretty64, f64);

fn main() {
    let mut classic = false;
    for arg in std::env::args_os().skip(1) {
        if arg != "-classic" {
            eprintln!("Usage: upstream_benchmark [-classic]");
            std::process::exit(1);
        }
        classic = true;
    }
    println!("{:>20}{:>9}", "Average", "Stddev");
    let mut throwaway = 0;
    throwaway += pretty32(classic);
    throwaway += pretty64(classic);
    if std::env::var_os("ryu-benchmark").is_some() {
        // Prevent the compiler from optimizing the code away.
        println!("{}", throwaway);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traversal_order() {
        for (classic, expected, groups) in [
            (false, [1, 2, 3, 1, 2, 3], 2),
            (true, [1, 1, 2, 2, 3, 3], 3),
        ] {
            let mut seen = Vec::new();
            let (stats, sum) = measure(1..=3, 2, classic, |n| {
                seen.push(n);
                n
            });
            assert_eq!(seen, expected);
            assert_eq!(stats.n, groups);
            assert_eq!(sum, 12);
        }
    }

    #[test]
    fn per_conversion_statistics() {
        let mut stats = MeanAndVariance::new();
        stats.update(Duration::from_nanos(12), 3);
        stats.update(Duration::from_nanos(16), 2);
        assert_eq!(stats.mean, 6.0);
        assert_eq!(stats.variance(), 8.0);
    }
}
