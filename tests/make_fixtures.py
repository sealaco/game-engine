"""Writes the parity fixtures: the server's Python rules run on many boards, so the Rust tests can
check the engine gives the same answers. Run from apps/api with its venv:
    PYTHONPATH=. python ../../packages/games-engine/tests/make_fixtures.py
"""

import json
import random
from pathlib import Path

from app.games.bridges.game import build_edges, count_solutions as bridge_count, is_solved as bridges_solved, make_board as bridge_board
from app.games.cage_maths.game import _cut, _latin, _op, _tuples, is_solved as cages_solved, make_puzzle as cage_puzzle, solve as cage_solve
from app.games.crowns.game import breaks_rule as cedar_breaks, is_solved as cedars_solved, make_puzzle as cedars_puzzle, solutions as cedar_solutions, thinness
from app.games.crowns.settings import CedarsDay
from app.games.light_up.game import BLACK, WHITE, count_solutions, is_solved, make_board
from app.games.safe_sweep.game import logic_solve, make_board as sweep_board
from app.games.sun_moon.game import Logic, breaks_rule, is_solved as hh_solved, make_puzzle, valid_lines
from app.games.sun_moon.settings import HalfDay
from app.games.pixel_art.game import clues as pic_clues, line_solve, random_solvable, solve_line
from app.games.pipe_pairs.game import is_filled, make_board as pipe_board
from app.games.trail.game import Search as TrailSearch, is_solved as trail_solved, make_puzzle as trail_puzzle, numbers_reached
from app.games.trail.settings import TrailDay
from app.games.tube_sort.game import is_sorted, make_level, pour, pour_count, solve

OUT = Path(__file__).parent / "fixtures"


def tube_sort() -> list[dict]:
    cases = []
    for seed in range(40):
        rng = random.Random(seed)
        colors = 3 + seed % 5
        tubes, _ = make_level(rng, colors)
        solution, used = solve(tubes, 20_000)
        pours, now = [], tubes
        for _ in range(40):
            a, b = rng.randrange(len(now)), rng.randrange(len(now))
            after = pour(now, a, b)
            pours.append({"a": a, "b": b, "count": pour_count(now, a, b), "after": after})
            if after is not None:
                now = after
        cases.append(
            {"tubes": tubes, "solution": solution, "used": used, "pours": pours,
             "sorted": is_sorted(now)}
        )
    return cases


def light_up() -> list[dict]:
    cases = []
    for seed in range(30):
        rng = random.Random(seed)
        n = 5 + seed % 5
        board = make_board(rng, n, 0.2, 0.5, seed % 2 == 0)
        cells, bulbs = board["cells"], board["bulbs"]
        bare = [BLACK if v != WHITE else v for v in cells]
        whites = [k for k, v in enumerate(cells) if v == WHITE]
        tries = [bulbs, bulbs[1:], sorted(set(bulbs) | {rng.choice(whites)})]
        cases.append(
            {"size": n, "cells": cells, "bulbs": bulbs,
             "count": list(count_solutions(n, cells)),
             "bare": bare, "bare_count": list(count_solutions(n, bare)),
             "checks": [{"bulbs": t, "solved": is_solved(n, cells, set(t))} for t in tries]}
        )
    return cases


def half_half() -> dict:
    cases = []
    for seed in range(30):
        rng = random.Random(seed)
        size = (6, 8)[seed % 2]
        row = HalfDay(size=size, given=(10, 14)[seed % 2], eq=3, x=4, fast_s=60)
        p = make_puzzle(rng, row)
        signs = p["signs"]
        logic = Logic(size, signs)
        givens = p["givens"]
        solved = logic.solve(givens)
        partial = list(p["solution"])
        for cell in rng.sample(range(size * size), size * size // 2):
            partial[cell] = None
        noisy = list(partial)  # half the cells emptied, then some set at random
        for cell in rng.sample(range(size * size), size):
            noisy[cell] = rng.choice([0, 1, None])
        partners: dict = {}
        for a, b, kind in signs:
            partners.setdefault(a, []).append((b, kind))
            partners.setdefault(b, []).append((a, kind))
        content = {"size": size, "signs": signs, "givens": givens}
        flipped = list(p["solution"])
        flipped[0] = 1 - flipped[0]
        cases.append({
            "size": size, "signs": signs, "givens": givens, "solution": p["solution"],
            "solve": solved, "checks": logic.checks,
            "noisy": noisy, "breaks": [breaks_rule(noisy, size, k, partners) for k in range(size * size)],
            "solved": [hh_solved(content, p["solution"]), hh_solved(content, flipped), hh_solved(content, noisy)],
            "flipped": flipped,
        })
    return {"valid": {n: list(valid_lines(n)) for n in (4, 6, 8)}, "cases": cases}


def seeds() -> list[dict]:
    cases = []
    rows = [(6, "simple"), (6, "mixed"), (7, "simple"), (7, "mixed"), (8, "mixed"), (8, "tricky")]
    for seed in range(18):
        rng = random.Random(seed)
        size, shape = rows[seed % len(rows)]
        regions, solution, _, _ = cedars_puzzle(rng, CedarsDay(size=size, shape=shape, given=0, fast_s=60))
        loose = list(regions)
        for cell in rng.sample(range(size * size), size):
            loose[cell] = rng.randrange(size)
        picks = [sorted(rng.sample(range(size * size), size)) for _ in range(3)] + [sorted(solution)]
        cases.append({
            "size": size, "regions": regions, "solution": sorted(solution),
            "solutions": cedar_solutions(size, regions, 4),
            "loose": loose, "loose_solutions": cedar_solutions(size, loose, 4),
            "picks": [{"seeds": p, "breaks": [cedar_breaks(size, regions, set(p), c) for c in p],
                       "solved": cedars_solved({"size": size, "regions": regions}, set(p))} for p in picks],
            "thinness": thinness(size, regions),
        })
    return cases


def pipe_pairs() -> list[dict]:
    cases = []
    for seed in range(30):
        rng = random.Random(seed)
        size = 5 + seed % 5
        pieces = pipe_board(rng, size)
        dots = [[p[0], p[-1]] for p in pieces]
        tries = [
            pieces,
            [list(reversed(p)) for p in pieces],
            pieces[:-1] + [pieces[-1][:-1]],
            [pieces[1], pieces[0]] + pieces[2:],
            [pieces[0] + [pieces[0][-1]]] + pieces[1:],
            [pieces[0][:1] + pieces[0][2:]] + pieces[1:],
        ]
        cases.append({"size": size, "dots": dots,
                      "tries": [{"paths": t, "filled": is_filled(size, dots, t)} for t in tries]})
    return cases


def trail() -> list[dict]:
    cases = []
    rows = [(5, 9, 1), (6, 12, 2), (6, 10, 3), (7, 10, 4)]
    for seed in range(12):
        rng = random.Random(seed)
        size, nums, walls = rows[seed % len(rows)]
        content, _ = trail_puzzle(rng, TrailDay(size=size, nums=nums, walls=walls, fast_s=30))
        numbers, wall_list, line = content["numbers"], content["walls"], content["solution"]
        loose = [numbers[0], numbers[len(numbers) // 2], numbers[-1]]
        searches = []
        for nums_, walls_ in ((numbers, wall_list), (loose, wall_list), (loose, [])):
            s_ = TrailSearch(size, nums_, walls_, 8, 100_000)
            searches.append({"numbers": nums_, "walls": walls_, "count": s_.count, "states": s_.states,
                             "lines": s_.lines(limit=8) if s_.count is not None else None})
        tries = [line, line[:-1], line[:5], list(reversed(line)), line[:3] + line[4:3:-1] + line[5:]]
        cases.append({"size": size, "numbers": numbers, "walls": wall_list, "searches": searches,
                      "tries": [{"line": t, "reached": numbers_reached(content, t), "solved": trail_solved(content, t)} for t in tries]})
    return cases


def nonogram() -> dict:
    rng = random.Random(7)
    lines = []
    for _ in range(300):
        n = rng.randint(3, 15)
        full = [int(rng.random() < 0.55) for _ in range(n)]
        clue = pic_clues([full])[0][0]
        if rng.random() < 0.2:
            clue = clue + [1]  # sometimes a clue that can't fit
        known = [v if rng.random() < 0.3 else -1 for v in full]
        lines.append({"line": known, "clue": clue, "out": solve_line(known, clue)})
    pictures = []
    for seed in range(12):
        r = random.Random(seed)
        n = (5, 7, 10, 12)[seed % 4]
        pic = random_solvable(r, n) if seed % 3 else [[int(r.random() < 0.5) for _ in range(n)] for _ in range(n)]
        rows, cols = pic_clues(pic)
        cells, solved = line_solve(rows, cols)
        pictures.append({"picture": pic, "rows": rows, "cols": cols, "cells": cells, "solved": solved})
    return {"lines": lines, "pictures": pictures}


def bridges() -> list[dict]:
    cases = []
    for seed in range(20):
        rng = random.Random(seed)
        size = 6 + seed % 4
        b = bridge_board(rng, size, 8 + seed % 10, 2)
        pts = [(r, c) for r, c, _ in b["islands"]]
        edges, crosses = build_edges(size, size, pts)
        needs = [n for _, _, n in b["islands"]]
        loose = list(needs)
        loose[0] = max(1, loose[0] - 1)  # often no solution, sometimes several
        sol = b["solution"]
        broken = list(sol)
        broken[0] = (broken[0] + 1) % 3
        cases.append({
            "size": size, "islands": b["islands"], "edges": [list(e) for e in edges], "crosses": crosses,
            "count": list(bridge_count(needs, edges, crosses, 2)),
            "loose": loose, "loose_count": list(bridge_count(loose, edges, crosses, 2)),
            "pairs": b["crosses"],
            "tries": [{"bridges": t, "solved": bridges_solved(b, t)} for t in (sol, broken, [0] * len(sol))],
        })
    return cases


def cage_maths() -> list[dict]:
    cases = []
    for seed in range(16):
        rng = random.Random(seed)
        n, ops, big = [(4, "add", 3), (4, "all", 3), (5, "all", 4), (6, "all", 4)][seed % 4]
        p = cage_puzzle(rng, n, ops, big)
        sol = p["solution"]
        rough = []
        for cells in _cut(rng, n, big):  # a first cut, often with several solutions
            cells = sorted(cells)
            op, target = _op(rng, [sol[c] for c in cells], ops)
            rough.append({"cells": cells, "op": op, "target": target})
        broken = list(sol)
        broken[0], broken[1] = broken[1], broken[0]
        cases.append({
            "size": n, "cages": p["cages"], "solution": sol,
            "tuples": [_tuples(n, c) for c in p["cages"]],
            "solve": list(cage_solve(n, p["cages"], 2, 4000)),
            "rough": rough, "rough_solve": list(cage_solve(n, rough, 5, 300_000)),
            "tries": [{"grid": g, "solved": cages_solved(p, g)} for g in (sol, broken)],
        })
    return cases


def safe_sweep() -> list[dict]:
    cases = []
    for seed in range(20):
        rng = random.Random(seed)
        rows, cols, want = [(8, 8, 8), (10, 8, 12), (12, 9, 18), (14, 10, 26)][seed % 4]
        b = sweep_board(rng, rows, cols, want)
        raw = set(rng.sample([k for k in range(rows * cols) if k != b["start"]], want))  # often stuck
        out = []
        for mines in (set(b["mines"]), raw):
            opened, flagged = logic_solve(rows, cols, mines, b["start"])
            out.append({"mines": sorted(mines), "opened": sorted(opened), "flagged": sorted(flagged)})
        cases.append({"rows": rows, "cols": cols, "start": b["start"], "solves": out})
    return cases


OUT.mkdir(exist_ok=True)
(OUT / "tube_sort.json").write_text(json.dumps(tube_sort()))
(OUT / "light_up.json").write_text(json.dumps(light_up()))
(OUT / "half_half.json").write_text(json.dumps(half_half()))
(OUT / "seeds.json").write_text(json.dumps(seeds()))
(OUT / "pipe_pairs.json").write_text(json.dumps(pipe_pairs()))
(OUT / "trail.json").write_text(json.dumps(trail()))
(OUT / "nonogram.json").write_text(json.dumps(nonogram()))
(OUT / "bridges.json").write_text(json.dumps(bridges()))
(OUT / "cage_maths.json").write_text(json.dumps(cage_maths()))
(OUT / "safe_sweep.json").write_text(json.dumps(safe_sweep()))
