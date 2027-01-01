//! The letters of Gem Mine's maps, and the endless game's mines, made from the seed.
//!
//! `.` earth, `_` a tunnel, `*` a gem in the earth and `o` one on an open square, `#` stone, `$` a sack, `K` and `k` a key in the earth and on an
//! open square, `D` a door, `O` a portal (two in a mine), `~` a pool of lava, `C` where the cube starts, `B` the burrow and `F` where the fruit comes
//! (else the burrow).

use super::{COLS, Hard, Mine, ROWS, SIZE, WAYS, inside};
use crate::arcade::part_seed;
use crate::rng::Rng;

/// The tunnels a mine starts with: lines from square to square, the burrow at the first and the cube at the last.
const TUNNELS: [&[(i64, i64)]; 9] = [
    &[(5, 0), (5, 14)],
    &[(0, 0), (10, 0), (10, 14), (4, 14)],
    &[(5, 0), (0, 0), (0, 14), (5, 14), (10, 14), (10, 7), (5, 14)],
    &[(5, 0), (5, 3), (0, 3), (0, 9), (10, 9), (10, 14), (5, 14)],
    &[(0, 0), (4, 0), (4, 7), (0, 7), (0, 14), (6, 14)],
    &[(5, 0), (1, 0), (1, 6), (9, 6), (9, 14), (5, 14)],
    &[(5, 0), (9, 0), (9, 4), (2, 4), (2, 10), (8, 10), (8, 14), (5, 14)],
    &[(5, 0), (5, 5), (1, 5), (1, 10), (9, 10), (9, 5), (5, 5), (5, 14)],
    &[(10, 0), (3, 0), (3, 12), (8, 12), (8, 14)],
];
/// Gems come in small shapes.
const SHAPES: [&[(i64, i64)]; 8] = [
    &[(0, 0), (1, 0), (0, 1), (1, 1), (0, 2), (1, 2), (0, 3), (1, 3)],
    &[(0, 0), (1, 0), (2, 0), (3, 0), (0, 1), (1, 1), (2, 1), (3, 1)],
    &[(1, 0), (0, 1), (2, 1), (1, 2)],
    &[(0, 0), (1, 1), (2, 2), (3, 1), (4, 0)],
    &[(0, 0), (1, 0), (2, 0), (0, 1), (2, 1), (0, 2), (1, 2), (2, 2)],
    &[(0, 0), (1, 0), (2, 0), (3, 0), (4, 0)],
    &[(0, 0), (0, 1), (0, 2), (0, 3), (0, 4)],
    &[(1, 0), (0, 1), (1, 1), (2, 1), (1, 2)],
];
/// A vault: gems behind a door (its key lies elsewhere).
const VAULT: [&str; 4] = ["####", "#**#", "D**#", "####"];
/// Short walls, never long enough to shut anything in.
const WALLS: [&[(i64, i64)]; 5] = [&[(0, 0), (1, 0)], &[(0, 0), (0, 1)], &[(0, 0), (1, 0), (2, 0)], &[(0, 0), (0, 1), (1, 1)], &[(0, 0)]];

struct Draft {
    cells: Vec<u8>,
    rng: Rng,
}

impl Draft {
    fn at(&self, c: i64, r: i64) -> u8 {
        if inside(c, r) { self.cells[(r * COLS + c) as usize] } else { b'#' }
    }
    fn put(&mut self, c: i64, r: i64, cell: u8) {
        self.cells[(r * COLS + c) as usize] = cell;
    }
    /// Whether the squares all round a shape, and its own, are earth (`near`: round it too).
    fn room(&self, c: i64, r: i64, shape: &[(i64, i64)], near: i64) -> bool {
        shape.iter().all(|&(x, y)| {
            (-near..=near).all(|dc| (-near..=near).all(|dr| if (dc, dr) == (0, 0) { self.at(c + x, r + y) == b'.' } else { !inside(c + x + dc, r + y + dr) || self.at(c + x + dc, r + y + dr) == b'.' }))
        })
    }
    /// A place for a shape, tried a while.
    fn place(&mut self, shape: &[(i64, i64)], rows: (i64, i64), near: i64) -> Option<(i64, i64)> {
        (0..60).find_map(|_| {
            let (c, r) = (self.rng.between(0, COLS - 1), self.rng.between(rows.0, rows.1));
            self.room(c, r, shape, near).then_some((c, r))
        })
    }
}

/// The endless game's mine number `n` (from 0): the same seed, the same mine.
pub fn endless(seed: u64, n: i64) -> Mine {
    let cells = (0..)
        .map(|t| draw(Rng::new(part_seed(seed, "gem_mine.map", (n * 1_000 + t) as u64)), n))
        .find(|cells| whole(cells))
        .expect("a mine");
    Mine { cells: String::from_utf8(cells).expect("letters"), hard: hard(n) }
}

/// How hard mine `n` is: quicker monsters, more of them, more often diggers, a slower shot and a shorter feast.
fn hard(n: i64) -> Hard {
    let most = (1 + (n + 1) / 2).min(4);
    Hard {
        monsters: (most + 1 + n / 3).min(9),
        most,
        gap: (1_200 - n * 50).max(600),
        speed: (10 + n / 2).min(18),
        smart: (62 + n * 2).min(84),
        dig_every: if n < 2 { 0 } else { (2_800 - n * 130).max(1_200) },
        dig_for: (900 + n * 50).min(1_500),
        dig_speed: (7 + n / 3).min(12),
        charge: (800 + n * 60).min(1_500),
        feast: (1_900 - n * 50).max(1_200),
        dark: n % 6 == 5,
    }
}

fn draw(rng: Rng, n: i64) -> Vec<u8> {
    let mut d = Draft { cells: vec![b'.'; SIZE], rng };
    let tunnel = *d.rng.pick(&TUNNELS);
    let mirror = d.rng.below(2) == 1;
    let side = |(c, r): (i64, i64)| (if mirror { COLS - 1 - c } else { c }, r);
    for pair in tunnel.windows(2) {
        let ((mut c, mut r), to) = (side(pair[0]), side(pair[1]));
        d.put(c, r, b'_');
        while (c, r) != to {
            (c, r) = if c != to.0 { (c + (to.0 - c).signum(), r) } else { (c, r + (to.1 - r).signum()) };
            d.put(c, r, b'_');
        }
    }
    let (burrow, home) = (side(tunnel[0]), side(tunnel[tunnel.len() - 1]));

    // what a mine brings beside its gems and sacks comes one thing at a time, then together
    if n >= 4 && n % 3 == 1 {
        let shape: Vec<_> = (0..4).flat_map(|y| (0..4).map(move |x| (x, y))).collect();
        if let Some((c, r)) = d.place(&shape, (2, 11), 0).filter(|&(c, _)| c > 0) {
            for (y, row) in VAULT.iter().enumerate() {
                for (x, cell) in row.bytes().enumerate() {
                    d.put(c + x as i64, r + y as i64, cell);
                }
            }
            match d.place(&[(0, 0)], (1, ROWS - 2), 1) {
                Some((c, r)) => d.put(c, r, b'K'),
                None => return d.cells,
            }
        }
    }
    if n >= 3 && n % 3 == 0 {
        for rows in [(1, 5), (10, 13)] {
            if let Some((c, r)) = d.place(&[(0, 0)], rows, 1) {
                d.put(c, r, b'O');
            }
        }
    }
    if n >= 5 && n % 2 == 1 {
        for _ in 0..(1 + n / 8).min(2) {
            if let Some((c, r)) = d.place(&[(0, 0), (1, 0)], (2, 9), 1) {
                d.put(c, r, b'~');
                d.put(c + 1, r, b'~');
            }
        }
    }
    for _ in 0..if n >= 2 { (2 + n / 2).min(6) } else { 0 } {
        let wall = *d.rng.pick(&WALLS);
        if let Some((c, r)) = d.place(wall, (1, ROWS - 3), 1).filter(|&(c, r)| wall.iter().all(|&(x, y)| (1..COLS - 1).contains(&(c + x)) && r + y < ROWS - 1)) {
            for &(x, y) in wall {
                d.put(c + x, r + y, b'#');
            }
        }
    }
    let mut gems = d.cells.iter().filter(|&&c| c == b'*').count() as i64;
    for _ in 0..40 {
        if gems >= (26 + n * 2).min(44) {
            break;
        }
        let shape = *d.rng.pick(&SHAPES);
        if let Some((c, r)) = d.place(shape, (1, ROWS - 1), 0) {
            for &(x, y) in shape {
                d.put(c + x, r + y, b'*');
            }
            gems += shape.len() as i64;
        }
    }
    // a sack stands on earth or a gem, sometimes one on another
    for _ in 0..(3 + n / 2).min(7) {
        let high = if n >= 4 && d.rng.below(3) == 0 { 2 } else { 1 };
        let shape: Vec<_> = (0..high).map(|y| (0, y)).collect();
        let place = (0..40).find_map(|_| d.place(&shape, (1, 11), 0).filter(|&(c, r)| matches!(d.at(c, r + high), b'.' | b'*') && d.at(c, r - 1) != b'$'));
        if let Some((c, r)) = place {
            for y in 0..high {
                d.put(c, r + y, b'$');
            }
        }
    }
    d.put(burrow.0, burrow.1, b'B');
    d.put(home.0, home.1, b'C');
    d.cells
}

/// Whether everything in a mine can be had: each gem and key reached from the cube's start (a door only once a key is), two portals or none.
pub fn whole(cells: &[u8]) -> bool {
    let all = |letter: u8| (0..SIZE).filter(move |&i| cells[i] == letter);
    let portals: Vec<usize> = all(b'O').collect();
    if portals.len() == 1 || portals.len() > 2 || all(b'C').count() != 1 {
        return false;
    }
    let reach = |doors: bool| {
        let mut seen = [false; SIZE];
        let mut line: Vec<usize> = all(b'C').collect();
        while let Some(i) = line.pop() {
            if std::mem::replace(&mut seen[i], true) {
                continue;
            }
            line.extend(portals.iter().filter(|_| cells[i] == b'O'));
            for (dc, dr) in WAYS {
                let (c, r) = (i as i64 % COLS + dc, i as i64 / COLS + dr);
                if inside(c, r) && !matches!(cells[(r * COLS + c) as usize], b'#' | b'~') && (doors || cells[(r * COLS + c) as usize] != b'D') {
                    line.push((r * COLS + c) as usize);
                }
            }
        }
        seen
    };
    let (before, after) = (reach(false), reach(all(b'K').count() == 1));
    all(b'K').all(|i| before[i]) && (0..SIZE).all(|i| !matches!(cells[i], b'*' | b'o' | b'D' | b'$') || after[i])
}
