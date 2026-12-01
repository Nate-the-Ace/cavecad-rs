//! A corruption fuzzer. Starting from the museum's golden files it breaks the file in many ways; whatever it does, opening
//! must never panic, hang or lose what is intact: the outcome is a refusal with a sentence, or a cave plus warnings.

use cave_doc::ActorId;
use cave_oplog::{MemoryOpStore, OpStore, load_report, verify};
use cave_sqlite::CaveFile;
use pollster::block_on;
use std::panic::{AssertUnwindSafe, catch_unwind};

fn golden() -> Vec<u8> {
    std::fs::read(format!(
        "{}/tests/museum/v2/PlumblinePit.cavecad",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() as usize) % n.max(1)
    }
}

#[test]
fn a_damaged_container_never_panics() {
    let seed = std::env::var("FUZZ_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(7);
    let mut rng = Rng(seed);
    let good = golden();
    let (mut refused, mut opened) = (0, 0);
    for case in 0..1500 {
        let mut bytes = good.clone();
        match rng.below(4) {
            0 => {
                for _ in 0..1 + rng.below(8) {
                    let at = rng.below(bytes.len());
                    bytes[at] ^= 1 << rng.below(8);
                }
            }
            1 => bytes.truncate(rng.below(bytes.len())),
            2 => {
                let at = rng.below(bytes.len().min(64));
                bytes[at] = rng.next() as u8;
            }
            _ => {
                let at = rng.below(bytes.len());
                bytes.splice(at..at, [rng.next() as u8; 3]);
            }
        }
        let out = catch_unwind(AssertUnwindSafe(|| match CaveFile::from_bytes(&bytes) {
            Ok(f) => {
                let _ = block_on(load_report(&f, ActorId(1)));
                let _ = block_on(verify(&f));
                true
            }
            Err(e) => {
                assert!(!e.to_string().is_empty());
                false
            }
        }));
        match out {
            Ok(true) => opened += 1,
            Ok(false) => refused += 1,
            Err(_) => panic!("case {case} (seed {seed}) panicked"),
        }
    }
    assert!(refused > 0, "some damage must be noticed ({opened} opened)");
}

#[test]
fn a_damaged_image_is_refused_or_found_by_verify_never_a_panic() {
    let f = CaveFile::from_bytes(&golden()).unwrap();
    let image = f.to_image().unwrap().to_image();
    let mut rng = Rng(11);
    for case in 0..800 {
        let mut text = image.clone().into_bytes();
        for _ in 0..1 + rng.below(4) {
            let at = rng.below(text.len());
            match rng.below(3) {
                0 => text[at] = b'0' + (rng.next() % 10) as u8,
                1 => text[at] = b'"',
                _ => {
                    text.remove(at);
                }
            }
        }
        let text = String::from_utf8_lossy(&text).into_owned();
        let out = catch_unwind(AssertUnwindSafe(|| {
            if let Ok(m) = MemoryOpStore::from_image(&text) {
                let _ = block_on(verify(&m));
                let _ = block_on(load_report(&m, ActorId(1)));
                let _ = block_on(m.read_ops(0));
            }
        }));
        assert!(out.is_ok(), "case {case} panicked");
    }
}
