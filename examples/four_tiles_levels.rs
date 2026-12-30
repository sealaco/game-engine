//! The boards of Four Tiles' levels, one JSON line each, appended as found (a key already in the file is skipped), so a run can
//! stop and go on: `cargo run --release --example four_tiles_levels <file.jsonl>`. `FT_CAP` (seconds a board may take, 60) and `FT_ONLY`
//! (a key's start, to make some only) are read. scripts/four-tiles-levels.py picks the 100 levels from the file.

use game_engine::four_tiles::{self as f, Kind};
use std::io::Write;
use std::time::{Duration, Instant};

fn main() {
    let out = std::env::args().nth(1).expect("output file");
    let have = std::fs::read_to_string(&out).unwrap_or_default();
    let mut jobs: Vec<(String, usize, Kind)> = vec![("L1".into(), 4, Kind::Squares), ("L2".into(), 5, Kind::Touching), ("L3".into(), 5, Kind::Joining)];
    for (size, kind, count) in [(5, Kind::Plain, 9), (6, Kind::Plain, 15), (7, Kind::Plain, 25), (8, Kind::Hard, 48), (9, Kind::Hard, 28)] {
        jobs.extend((0..count).map(|i| (format!("s{size}-{i}"), size, kind)));
    }
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&out).unwrap();
    for (key, size, kind) in jobs {
        if std::env::var("FT_ONLY").is_ok_and(|p| !key.starts_with(&p)) || have.contains(&format!("\"key\":\"{key}\"")) {
            continue;
        }
        let (start, mut seed) = (Instant::now(), key.bytes().fold(7u64, |h, b| h.wrapping_mul(31).wrapping_add(b as u64)));
        let found = loop {
            if let Some(p) = f::make(seed, size, kind, 4) {
                let (_, human) = f::steps(p.size, &p.area);
                if human && f::solve(p.size, &p.area, 2).len() == 1 {
                    break Some(p);
                }
            }
            seed = seed.wrapping_add(1000);
            if start.elapsed() > Duration::from_secs(std::env::var("FT_CAP").ok().and_then(|c| c.parse().ok()).unwrap_or(60)) {
                break None;
            }
        };
        let ms = start.elapsed().as_millis();
        match found {
            Some(p) => {
                let areas = p.area.iter().max().unwrap() + 1;
                writeln!(file, "{}", serde_json::json!({"key": key, "size": p.size, "area": p.area, "solution": p.solution, "grade": p.grade, "par_s": 20 + 12 * areas, "ms": ms})).unwrap();
                eprintln!("{key} grade {} {ms} ms", p.grade);
            }
            None => eprintln!("{key}: none in 60 s"),
        }
    }
}
