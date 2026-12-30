//! Paper Fold: every level is the same twice, takes the fewest folds it says (found again here by a second writing of the
//! rule and a plain search), has a target no other level has, can be failed by folding the right folds in the wrong order, and
//! the hint walks a shortest way that the table agrees with square by square.

use game_engine::paper_fold::{self, Crease, Fold, Puzzle, Target};
use game_engine::call;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::time::Instant;

/// The layers on each square of the table, bottom first: the sheet's square, turned across the vertical creases, turned across the horizontal.
type Piles = Vec<Vec<(usize, bool, bool)>>;

fn laid(p: &Puzzle) -> Piles {
    (0..p.cols * p.rows).map(|c| if p.paper[c] > 0 { vec![(c, false, false)] } else { vec![] }).collect()
}

/// The rule as the how-to says it: the paper on one side of the crease turns over it and lands on top, upside down.
fn folded(p: &Puzzle, piles: &Piles, f: Fold) -> Option<Piles> {
    let c = p.creases[f.crease];
    let side = |cell: usize| (if c.vertical { cell % p.cols } else { cell / p.cols } >= c.at) == f.high;
    let across = |cell: usize| {
        let (x, y) = ((cell % p.cols) as i64, (cell / p.cols) as i64);
        let (nx, ny) = if c.vertical { (2 * c.at as i64 - 1 - x, y) } else { (x, 2 * c.at as i64 - 1 - y) };
        ((0..p.cols as i64).contains(&nx) && (0..p.rows as i64).contains(&ny)).then(|| (ny * p.cols as i64 + nx) as usize)
    };
    let moving: Vec<usize> = (0..piles.len()).filter(|&i| side(i) && !piles[i].is_empty()).collect();
    let staying = (0..piles.len()).any(|i| !side(i) && !piles[i].is_empty());
    if moving.is_empty() || !staying || moving.iter().any(|&i| across(i).is_none()) {
        return None;
    }
    let mut now = piles.clone();
    for i in moving {
        let pile = std::mem::take(&mut now[i]);
        let to = across(i)?;
        now[to].extend(pile.into_iter().rev().map(|(s, x, y)| if c.vertical { (s, !x, y) } else { (s, x, !y) }));
    }
    Some(now)
}

/// The look of each square: 0 nothing, 2 a back, else 1 + 2 × the mark (+ 8 for a leaf turned half round).
fn looks(p: &Puzzle, piles: &Piles) -> Vec<u8> {
    piles
        .iter()
        .map(|pile| match pile.last() {
            None => 0,
            Some(&(_, x, y)) if x != y => 2,
            Some(&(s, x, _)) => {
                let mark = p.paper[s] - 1;
                1 + 2 * mark + if mark == paper_fold::LEAF && x { 8 } else { 0 }
            }
        })
        .collect()
}

fn cropped(p: &Puzzle, looks: &[u8]) -> Target {
    let cells: Vec<(usize, usize)> = (0..looks.len()).filter(|&i| looks[i] > 0).map(|i| (i % p.cols, i / p.cols)).collect();
    let (x0, x1) = (cells.iter().map(|c| c.0).min().unwrap(), cells.iter().map(|c| c.0).max().unwrap());
    let (y0, y1) = (cells.iter().map(|c| c.1).min().unwrap(), cells.iter().map(|c| c.1).max().unwrap());
    Target { cols: x1 - x0 + 1, rows: y1 - y0 + 1, cells: (y0..=y1).flat_map(|y| (x0..=x1).map(move |x| looks[y * p.cols + x])).collect() }
}

fn shows(p: &Puzzle, piles: &Piles) -> bool {
    piles.iter().any(|s| !s.is_empty()) && cropped(p, &looks(p, piles)) == p.target
}

fn all_folds(p: &Puzzle) -> Vec<Fold> {
    (0..p.creases.len()).flat_map(|crease| [false, true].map(|high| Fold { crease, high })).collect()
}

/// The fewest folds to the target by a plain search over the positions, up to `limit`.
fn fewest(p: &Puzzle, limit: u32) -> Option<u32> {
    let mut seen: HashSet<Piles> = HashSet::from([laid(p)]);
    let mut now = vec![laid(p)];
    for depth in 0..=limit {
        if now.iter().any(|s| shows(p, s)) {
            return Some(depth);
        }
        let mut next = vec![];
        for s in &now {
            for f in all_folds(p) {
                if let Some(t) = folded(p, s, f).filter(|t| seen.insert(t.clone())) {
                    next.push(t);
                }
            }
        }
        now = next;
    }
    None
}

#[test]
fn levels_are_proven_and_fair() {
    let mut slowest = (0.0_f64, 0);
    let (mut targets, mut bests, mut irregular) = (HashSet::new(), vec![], 0);
    for n in 1..=100 {
        let t = Instant::now();
        let p = paper_fold::level(n);
        if t.elapsed().as_secs_f64() > slowest.0 {
            slowest = (t.elapsed().as_secs_f64(), n);
        }
        let again = paper_fold::level(n);
        assert!(p.paper == again.paper && p.creases == again.creases && p.target == again.target && p.best == again.best, "level {n} differs the second time");
        assert!(targets.insert((p.target.cols, p.target.rows, p.target.cells.clone())), "level {n}: a target another level has");
        bests.push(p.best);
        irregular += usize::from(n >= 7 && p.target.cells.contains(&0));
        assert!(p.creases.iter().all(|c: &Crease| c.at >= 1 && c.at < if c.vertical { p.cols } else { p.rows }), "level {n}: a crease off the sheet");
        // the fewest folds, found again by the second writing of the rule
        assert!(!shows(&p, &laid(&p)), "level {n}: the sheet starts as the target");
        assert_eq!(fewest(&p, p.best), Some(p.best), "level {n}: its fewest folds");
        // the hint walks a shortest way, and the table agrees with the second writing square by square on the way
        let (mut folds, mut piles) = (vec![], laid(&p));
        while let Some(f) = paper_fold::hint(&p, &folds) {
            folds.push(f);
            piles = folded(&p, &piles, f).unwrap_or_else(|| panic!("level {n}: the hint's fold can't be made"));
            let view = paper_fold::play(&p, &folds).expect("the hint is a real fold");
            assert_eq!(view.looks, looks(&p, &piles), "level {n}: the table after {} folds", folds.len());
            assert_eq!(view.layers.iter().map(|&l| l as usize).collect::<Vec<_>>(), piles.iter().map(Vec::len).collect::<Vec<_>>());
            assert_eq!(view.solved, shows(&p, &piles));
            assert!(folds.len() <= p.best as usize, "level {n}: the hint's way is long");
        }
        assert!(folds.len() == p.best as usize && shows(&p, &piles), "level {n}: the hint's way ({} folds)", folds.len());
        // the order matters: some other order of the same folds can be made and fails
        if p.best >= 2 {
            let failing = permutations(folds.len()).into_iter().filter(|o| order(&p, &folds, o).is_some_and(|s| !shows(&p, &s))).count();
            assert!(failing >= 1, "level {n}: every order of its folds works");
        }
    }
    assert!(bests.windows(2).all(|w| w[0] <= w[1]) && bests[0] == 1 && bests[99] == 6, "folds by level: {bests:?}");
    assert!(irregular >= 60, "only {irregular} of the levels from 7 on have a target that isn't a rectangle");
    println!("slowest level {slowest:?}; folds by level: {bests:?}");
}

fn permutations(n: usize) -> Vec<Vec<usize>> {
    if n == 0 {
        return vec![vec![]];
    }
    permutations(n - 1).into_iter().flat_map(|p| (0..n).map(move |at| [&p[..at], &[n - 1], &p[at..]].concat())).collect()
}

/// The folds of a way made in another order, if they can all be made.
fn order(p: &Puzzle, folds: &[Fold], order: &[usize]) -> Option<Piles> {
    order.iter().try_fold(laid(p), |s, &i| folded(p, &s, folds[i]))
}

#[test]
fn a_fold_that_cannot_be_made_is_refused() {
    // a strip of three squares with a crease before the second
    let p = Puzzle { cols: 3, rows: 1, paper: vec![1, 2, 1], creases: vec![Crease { vertical: true, at: 1 }], target: Target { cols: 0, rows: 0, cells: vec![] }, best: 1 };
    let lower = Fold { crease: 0, high: false };
    // the right side would land off the table
    assert!(paper_fold::play(&p, &[Fold { crease: 0, high: true }]).is_none());
    // the left square turns over onto the second: its back shows, the dot under it is hidden
    let view = paper_fold::play(&p, &[lower]).expect("the left side turns over");
    assert_eq!((view.looks, view.layers), (vec![0, 2, 1], vec![0, 2, 1]));
    // then nothing is left on the side that turns over
    assert!(paper_fold::play(&p, &[lower, lower]).is_none());
    // a crease that isn't there
    assert!(paper_fold::play(&p, &[Fold { crease: 1, high: false }]).is_none());
}

#[test]
fn the_calls_play_a_level_through() {
    let ask = |name: &str, args: Value| -> Value { serde_json::from_str(&call(&json!({"fn": name, "args": args}).to_string())).unwrap() };
    let level = ask("paper_fold.level", json!({"level": 7}))["ok"].clone();
    let mut folds = vec![];
    for _ in 0..level["best"].as_u64().unwrap() {
        let mut args = level.clone();
        args["folds"] = json!(folds);
        let next = ask("paper_fold.hint", args)["ok"].clone();
        assert!(next.is_object(), "the hint is a fold");
        folds.push(next);
    }
    let mut args = level.clone();
    args["folds"] = json!(folds);
    assert_eq!(ask("paper_fold.play", args.clone())["ok"]["solved"], json!(true));
    // what doesn't fit the table is refused, never a panic
    args["creases"] = json!([{"vertical": true, "at": 99}]);
    assert!(ask("paper_fold.play", args)["error"].is_string());
}
