//! cave-void: a build shared out among threads is the same build, to the last bit.
mod common;
use cave_mesh::RingSource;
use cave_survey::Vec3;
use cave_void::build::VoidBuild;
use cave_void::crew::Crew;
use cave_void::fuse::Reading;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Threads(usize);
impl Crew for Threads {
    fn hands(&self) -> usize {
        self.0
    }
    fn run(&self, count: usize, job: &(dyn Fn(usize) + Sync)) {
        let next = AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..self.0 {
                s.spawn(|| {
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= count {
                            return;
                        }
                        job(i);
                    }
                });
            }
        });
    }
}

/// Two clips' worth of readings on a wall a little inside the survey's, more than one batch of them.
fn clip(at: f64, lidar: bool) -> Vec<Reading> {
    let mut out = Vec::new();
    for i in 0..4500 {
        let (a, b) = ((i % 95) as f64 / 95.0 - 0.5, (i / 95) as f64 / 95.0 - 0.5);
        out.push(Reading {
            camera: Vec3 {
                x: at,
                y: 0.0,
                z: 0.0,
            },
            point: Vec3 {
                x: at + a * 1.3,
                y: b * 1.1,
                z: 0.8 + 0.03 * ((i * 7919) % 13) as f64 / 13.0,
            },
            lidar,
            compass: !lidar,
        });
    }
    out
}

fn start(clips: Vec<Vec<Reading>>, prev: Option<VoidBuild>) -> VoidBuild {
    let tube = common::tube(0.0, 10.0, 1.0, RingSource::Lrud, RingSource::Lrud);
    VoidBuild::new(vec![tube], 0.05, clips, prev)
}

/// Everything the page draws and counts, as bits.
fn bits(b: &VoidBuild) -> Vec<u64> {
    let s = b.stats();
    let mut out = vec![
        s.void_m3.to_bits(),
        s.cut_back_m3.to_bits(),
        b.drawn_count() as u64,
        b.reused() as u64,
    ];
    out.extend(s.shares.map(f64::to_bits));
    for (k, c) in b.meshes() {
        out.extend(k.0.map(|x| x as u64));
        out.extend(c.labels.iter().map(|l| *l as u64));
        out.extend(c.mesh.tris.iter().flatten().map(|i| *i as u64));
        for v in &c.mesh.verts {
            out.extend([
                v.p.x.to_bits(),
                v.p.y.to_bits(),
                v.p.z.to_bits(),
                v.source as u64,
                v.leg as u64,
            ]);
        }
    }
    out
}

#[test]
fn threads_build_the_same_void() {
    let clips = || vec![clip(3.0, true), clip(6.0, false)];
    let mut alone = start(clips(), None);
    while !alone.finished() {
        alone.step(1);
    }
    let want = bits(&alone);
    assert!(want.len() > 1000, "clips changed something");
    for (hands, max) in [(2, 3), (7, 64)] {
        let mut b = start(clips(), None);
        while !b.finished() {
            b.step_with(max, &Threads(hands));
        }
        assert!(bits(&b) == want, "{hands} hands, {max} a step");
        // and built again with nothing changed, every chunk is reused
        let mut again = start(clips(), Some(b));
        while !again.finished() {
            again.step_with(max, &Threads(hands));
        }
        assert_eq!(again.reused(), again.total_chunks());
    }
}
