"""Writes the parity fixtures: the server's Python rules run on many boards, so the Rust tests can
check the engine gives the same answers. Needs a La Promo checkout: run it from La Promo's
apps/api with its venv, giving the path to this file:
    PYTHONPATH=. uv run python /path/to/game-engine/tests/make_fixtures.py [game ...]
Games named on the command line are the only ones written (all of them otherwise).
"""

import json
import random
import sys
from pathlib import Path

from app.games import hints as hint_rules
import csv
import dataclasses
import unicodedata

from app.games.base import MoveError, Verdict
from app.games.in_order.bank import BankItem, BankSet
from app.games.in_order.game import InOrder, _round as order_round
from app.games.in_order.settings import Settings as OrderSettings
from app.games.flip_arrows.game import DIRS as ARROW_DIRS, FlipArrows, expected as arrow_expected
from app.games.flip_arrows.settings import Settings as FlipSettings
from app.games.liftoff import answers as lift_answers
from app.games.link_chain.chains import BankChain, ChainBank, Compounds, chain_problems, split_words, word_errors
from app.games.link_chain.game import LinkChain, _content as chain_content, _tiles as chain_tiles
from app.games.link_chain.settings import ChainDay, Settings as ChainRules
from app.games.liftoff.game import Liftoff
from app.games.liftoff.settings import Settings as LiftSettings
from app.games.lone_tile.game import LoneTile
from app.games.lone_tile.settings import Settings as LoneSettings
from app.games.number_chain.game import NumberChain
from app.games.number_chain.settings import Settings as ChainSettings
from app.games.one_to_25.game import OneTo25, replay as grid_replay, solution_taps as grid_solution
from app.games.one_to_25.settings import Settings as GridSettings
from app.games.trace.game import Trace, make_grid as trace_grid, path_load as trace_load
from app.games.trace.settings import Settings as TraceSettings
from app.games.triples.game import Triples, find_triples
from app.games.triples.settings import Settings as TripleSettings
from app.games.beirut_traffic import game as traffic
from app.games.code_breaker.game import clue as code_clue, code_space, make_secret
from app.games.make_24 import solver as m24
from app.games.mini_golf import course as golf
from app.games.sprint_2048 import game as g2048
from app.games.waterworks import game as water
from app.games.bridges.settings import Settings as BridgesSettings
from app.games.bridges.game import Bridges, _complete as bridges_complete, _legal as bridges_legal, build_edges, count_solutions as bridge_count, is_solved as bridges_solved, make_board as bridge_board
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

from datetime import date, timedelta

from app.games.base import NoContentError
from app.games.common import arith as eq_arith
from app.games.equation.game import Equation as EqGame, check as eq_check, normalized as eq_normalized, pool as eq_pool, starter_score as eq_starter_score, swapped as eq_swapped
from app.games.equation.settings import EquationDay as EqDay, Settings as EqSettings
from app.games.equation.shapes import SHAPES as eq_shapes, equations as eq_equations, result_of as eq_result_of
from app.games.honeycomb import words as hc_words
from app.games.honeycomb.game import Honeycomb as HcGame
from app.games.honeycomb.settings import Settings as HcSettings
from app.games.letter_cross.game import LetterCross as LcGame, all_words as lc_all_words, layout as lc_layout, runs_valid as lc_runs_valid, spelled_by as lc_spelled_by, spells as lc_spells
from app.games.letter_cross.settings import Settings as LcSettings
from app.games.missing_piece.game import MissingPiece as PieceGame
from app.games.missing_piece.settings import Settings as PieceSettings
from app.games.nerdle.game import Nerdle as NerdleGame, canonical as nerdle_canonical, make_equation, why_not as nerdle_why
from app.games.nerdle.settings import Settings as NerdleSettings
from app.games.odd_one_out.game import EMOJIS as odd_emojis, GLYPHS as odd_glyphs, OddOneOut as OddGame, make_round as odd_round, round_of as odd_round_of
from app.games.odd_one_out.settings import Settings as OddSettings
from app.games.waffle.game import Waffle as WfGame, cells_of as wf_cells_of, colours as wf_colours, lines_of as wf_lines_of, make_puzzle as wf_make_puzzle, min_swaps as wf_min_swaps, swap_plan as wf_swap_plan
from app.games.waffle.settings import SWAPS as WF_SWAPS, Settings as WfSettings
from app.games.what_comes_next.game import WhatComesNext as WcnGame
from app.games.what_comes_next.matrix import _fixers as wcn_fixers, fig_consistent, fix_text as wcn_fix_text, make_complete, make_intruder, row_rule_holds
from app.games.what_comes_next.settings import Settings as WcnSettings
from app.games.word_search.game import WordSearch as WsGame, line_cells as ws_line_cells
from app.games.word_search.settings import Settings as WsSettings
from app.games.anagram_rush.game import AnagramRush as ArGame, answers as ar_answers, valid as ar_valid
from app.games.anagram_rush.settings import Settings as ArSettings
from app.games.bac_sprint.game import BacSprint as BacGame
from app.games.bac_sprint.questions import data as bac_data
from app.games.bac_sprint.settings import Settings as BacSettings
from app.games.chimp_test.game import MemoryLane as MlGame, labels_of as ml_labels
from app.games.chimp_test.settings import Settings as MlSettings
from app.games.color_clash.game import ColorClash as CcGame, answer_of as cc_answer
from app.games.color_clash.settings import Settings as CcSettings
from app.games.globle.countries import countries as world_countries
from app.games.go_no_go.game import GoNoGo as GngGame
from app.games.go_no_go.settings import Settings as GngSettings
from app.games.keep_track.game import KeepTrack as KtGame, round_wait_ms as kt_wait
from app.games.keep_track.settings import RoundRow as KtRow, Settings as KtSettings
from app.games.math_sprint.game import MathSprint as MsGame
from app.games.math_sprint.settings import Settings as MsSettings, Step as MsStep
from app.games.n_back.game import NBack as NbGame
from app.games.n_back.settings import Settings as NbSettings
from app.games.number_recall.game import NumberRecall as NrGame
from app.games.number_recall.settings import Settings as NrSettings
from app.games.signal.game import Signal as SgGame, round_wait_ms as sg_wait
from app.games.signal.settings import DayLevels as SgDays, LevelRow as SgLevel, RoundRow as SgRow, Settings as SgSettings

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


def bridges_play() -> list[dict]:
    """The contract's calls on Bridges: the view and reveal Python sends, and for many answers (good,
    broken and malformed) whether the server reads them as a board and what it counts."""
    cases = []
    for seed in range(30):
        rng = random.Random(100 + seed)
        size, max_b = 6 + seed % 5, 1 + seed % 2
        game = Bridges(BridgesSettings(max_bridges=max_b))
        b = bridge_board(rng, size, 8 + seed % 12, max_b)
        links = len(b["edges"])
        sol = list(b["solution"])
        answers = [sol, [0] * links, sol[1:], [*sol, 0], [k + 1 for k in sol], [-1] + sol[1:], "bridges", None,
                   [True] + sol[1:], [str(k) for k in sol], [float(k) for k in sol], {"0": 1}, [1.5] + sol[1:]]
        for _ in range(10):
            answers.append([rng.randrange(max_b + 1) for _ in range(links)])
        for _ in range(6):  # the solution with a link or two changed
            changed = list(sol)
            for e in rng.sample(range(links), min(links, rng.randint(1, 2))):
                changed[e] = (changed[e] + 1) % (max_b + 1)
            answers.append(changed)
        for x, y in b["crosses"][:3]:  # two crossing links both built
            both = [0] * links
            both[x] = both[y] = 1
            answers.append(both)
        marked = []
        for a in answers:
            got = game._bridges(b, a)
            row = {"answers": a, "valid": got is not None}
            if got is not None:
                row.update(legal=bridges_legal(b, got), done=bridges_complete(b, got), solved=bridges_solved(b, got),
                           built=sum(got))
            marked.append(row)
        taps, answers_now, after = [], [0] * links, []
        for _ in range(60):  # taps: each link's bridges go 0, 1, .. max, 0; a link a built bridge crosses stays
            e = rng.randrange(links) if rng.random() < 0.8 else rng.choice([x for p in b["crosses"] for x in p] or [0])
            blocked = any((x == e and answers_now[y]) or (y == e and answers_now[x]) for x, y in b["crosses"])
            if not blocked or answers_now[e]:
                answers_now[e] = (answers_now[e] + 1) % (max_b + 1)
            taps.append(e)
            after.append({"answers": list(answers_now), "legal": bridges_legal(b, answers_now),
                          "done": bridges_complete(b, answers_now), "solved": bridges_solved(b, answers_now)})
            if after[-1]["solved"]:
                break
        needs = [n for _, _, n in b["islands"]]
        pts = [(r, c) for r, c, _ in b["islands"]]
        edges, crosses = build_edges(size, size, pts)
        cases.append({"puzzle": {**b, "max_bridges": max_b}, "view": game.public_view(b, game.new_state(b, None, None)),
                      "reveal": game.reveal(b, {}), "marked": marked, "taps": taps, "after": after,
                      "solve": list(bridge_count(needs, edges, crosses, max_b, 2))})
    return cases


class _Judge:
    """The context a move gets: the AI judge's verdict (or none)."""

    def __init__(self, verdict):
        self._verdict = verdict

    def verdict(self, ask):
        return self._verdict


def _drive(game, content, choose, steps, drop_view=(), drop_response=("points", "score")):
    """Plays a step game through Python's own `move`: `choose(state, n)` gives each move and the
    clock it comes at. Each step records the move, Python's answer (or the code it refused with),
    whether the game finished, the pause taken off the clock and the view after it; two more
    moves are tried once the game is over."""
    state = game.new_state(content, None, None)
    first = game.public_view(content, state)
    out, over = [], 0
    for n in range(steps):
        mv, ms, *rest = choose(state, n)
        verdict = rest[0] if rest else None
        if isinstance(mv, dict) and "__hint" in mv:  # a hint, as the server gives and records it
            key, request = mv["__hint"], {k: v for k, v in mv.items() if k != "__hint"}
            lock = game.hint_lock(content, state, ms)
            if lock is not None and lock.get("code") == "time_up":
                continue  # a clock rule: the caller's
            rec = {"hint": key, "request": request, "ms": ms}
            try:
                if game.hint_unavailable(content, state, key) is not None or lock is not None:
                    raise MoveError("unavailable")
                hint = game.give_hint(content, state, key, request, None)
            except MoveError:
                out.append({**rec, "error": True})
                continue
            state = hint_rules.recorded(state, {"key": key, "cost": 7, "at_ms": ms, "hint": hint})
            view = game.public_view(content, state)
            out.append({**rec, "given": hint,
                        "view": {k: v for k, v in view.items() if k not in ("score", *drop_view)}})
            continue
        rec = {"move": mv, "ms": ms}
        if rest:  # Liftoff: the question the judge is asked, and what it says
            ask = game.judge_ask(content, state, mv)
            rec["ask"] = dataclasses.asdict(ask) if ask else None
            rec["verdict"] = dataclasses.asdict(verdict) if verdict else None
        try:
            res = game.move(content, state, mv, ms, _Judge(verdict))
        except MoveError as e:
            rec["error"] = e.code
            out.append(rec)
            over += state.get("finished", False)
            if over > 2:
                break
            continue
        state, response, finished = res[0], res[1], res[2]
        view = game.public_view(content, state)
        rec.update(
            response={k: v for k, v in response.items() if k not in drop_response},
            finished=finished, pause=res[3] if len(res) > 3 else 0, reshuffles=state.get("reshuffles", 0),
            deck=state.get("deck"), table=state.get("table"),
            view={k: v for k, v in view.items() if k not in ("score", *drop_view)},
        )
        out.append(rec)
        over += finished
        if over > 2:
            break
    return {"view": {k: v for k, v in first.items() if k != "score"}, "steps": out}, state


def one_to_25_play() -> list[dict]:
    cases = []
    for seed in range(30):
        rng = random.Random(500 + seed)
        size = 3 + seed % 5
        game = OneTo25(GridSettings(size=size, shuffle_on_tap=seed % 2 == 1, colors=seed % 3 == 0))
        content = game.generate(seed * 7919 + 1, None, None)
        sol, cells = grid_solution(content), size * size
        noisy = []
        for cell in sol:  # a wrong tap now and then before each right one
            while rng.random() < 0.3:
                noisy.append(rng.randrange(cells))
            noisy.append(cell)
        answers = [sol, sol[:-1], sol[: cells // 2], [], [*sol, 0, 1], noisy, [*noisy, 3, 3],
                   [rng.randrange(cells) for _ in range(40)], [rng.randrange(cells) for _ in range(1000)],
                   [cells], [-1], [0.0], [True], ["1"], None, "abc", {"a": 1}, [0] * 1001, [0, None, 1]]
        marked = []
        for a in answers:
            taps = game._taps(content, a)
            found, mistakes = grid_replay(content, taps)
            marks, f = [], 0  # each tap's mark, walking the grid as the server does
            for cell in taps:
                if f == cells:
                    marks.append("left_out")
                elif content["layouts"][min(f, len(content["layouts"]) - 1)][cell] == f + 1:
                    marks.append("right")
                    f += 1
                else:
                    marks.append("wrong")
            marked.append({"answers": a, "found": found, "mistakes": mistakes, "marks": marks,
                           "valid": isinstance(a, list) and game._taps(content, a) == a})
        cases.append({"puzzle": content, "view": game.public_view(content, {}), "solution": sol, "marked": marked})
    return cases


def flip_arrows_play() -> list[dict]:
    cases = []
    for seed in range(24):
        rng = random.Random(900 + seed)
        limit, yellow = (20, 40, 60, 120)[seed % 4], (0, 35, 60, 80)[seed % 4]
        perfect = seed % 8 == 0  # points that never reach 1,000: the arrows run out
        pts = dict(points_right=1, streak_max=0, points_wrong=0) if perfect else {}
        game = FlipArrows(FlipSettings(time_limit_s=limit, yellow_pct=yellow, **pts))
        content = game.generate(seed * 31 + 5, None, None)
        arrows, clock = content["arrows"], [0]

        def choose(state, n):
            at = state["at"]
            clock[0] += rng.randint(100, 900) if not perfect else 150
            if not perfect and rng.random() < 0.02:
                clock[0] += rng.choice([2000, 20000, limit * 1000 - clock[0] + rng.randint(-200, 1800)])
            now = arrows[min(at, len(arrows) - 1)]
            r = rng.random()
            if perfect or r < 0.7:
                return {"index": at, "answer": arrow_expected(now)}, clock[0]
            if r < 0.85:
                return {"index": at, "answer": rng.choice([d for d in ARROW_DIRS if d != arrow_expected(now)])}, clock[0]
            if r < 0.91:
                return {"index": at + rng.choice([-1, 1, 5]), "answer": "up"}, clock[0]
            if r < 0.95:
                return {"index": at, "answer": rng.choice(["sideways", 5, None, "UP"])}, clock[0]
            return rng.choice([{"index": -1, "answer": "up"}, {"index": "x"}, {"index": True, "answer": "up"}, {}, None]), clock[0]

        played, final = _drive(game, content, choose, 260 if perfect else 150, drop_view=("arrows",))
        cases.append({"puzzle": {**content, "time_limit_s": limit}, "end": final.get("end"),
                      "reveal": game.reveal(content, final), **played})
    return cases


def lone_tile_play() -> list[dict]:
    cases = []
    for seed in range(20):
        rng = random.Random(1200 + seed)
        game = LoneTile(LoneSettings(rounds=3 + seed % 6, first_pairs=2 + seed % 5))
        content = game.generate(seed * 17 + 3, None, None)
        clock = [0]

        def choose(state, n):
            at = state["at"]
            board = content["rounds"][min(at, len(content["rounds"]) - 1)]
            clock[0] += rng.randint(200, 4000)
            r = rng.random()
            if r < 0.4:
                return {"round": at, "tile": board["lone"]}, clock[0]
            if r < 0.8:
                return {"round": at, "tile": rng.choice([k for k in range(len(board["tiles"])) if k != board["lone"]])}, clock[0]
            if r < 0.87:
                return {"round": at + rng.choice([-1, 1]), "tile": 0}, clock[0]
            if r < 0.94:
                return {"round": at, "tile": rng.choice([-1, len(board["tiles"]), "x", True, None])}, clock[0]
            return rng.choice([{}, None, {"round": "0", "tile": 0}]), clock[0]

        played, final = _drive(game, content, choose, 120)
        taps = [{k: t[k] for k in ("round", "tile", "right", "ms")} for t in final["taps"]]
        reveal = {"rounds": [{k: v for k, v in r.items() if k != "points"} for r in game.reveal(content, final)["rounds"]]}
        cases.append({"puzzle": content, "taps": taps, "reveal": reveal, **played})
    return cases


def number_chain_play() -> list[dict]:
    cases = []
    for seed in range(24):
        rng = random.Random(1500 + seed)
        game = NumberChain(ChainSettings(
            rounds=2 + seed % 5, steps=2 + seed % 4, grow=seed % 3 != 0, max_number=(20, 60, 100, 500)[seed % 4],
            ops=("+-", "+-*", "+-*/")[seed % 3], step_ms=(500, 1200, 2200, 4000)[seed % 4],
            show_chain=seed % 4 != 3, time_limit_s=(30, 90, 180, 900)[seed % 4]))
        content = game.generate(seed * 13 + 1, None, None)
        clock, flash = [0], [0]

        def choose(state, n):
            r = rng.random()
            clock[0] += rng.randint(300, 20000 if r < 0.1 else 3000)
            if not state["showing"]:
                if r < 0.9:
                    flash[0] = game._flash_ms(content, len(content["chains"][min(state["at"], len(content["chains"]) - 1)]["steps"]))
                    return {"type": "next"}, clock[0]
                return {"chain": state["at"], "answer": "5"}, clock[0]  # no chain on screen
            chain = content["chains"][state["at"]]
            if r < 0.8:  # about when the flash is over: a little before, on time, or late
                clock[0] = max(clock[0], state["shown_ms"] + flash[0] + rng.choice([-2500, -1200, -900, 0, 500, 3000, 5000]))
            right = chain["answer"]
            wrong = right + rng.choice([-3, -1, 1, 7])
            answers = [right, str(right), f" {right} ", wrong, str(wrong), "abc", "1234567", -1, 5.5, True, None, "", "12 3"]
            weights = [8, 6, 2, 4, 2, 1, 1, 1, 1, 1, 1, 1, 1]
            return rng.choice([
                {"chain": state["at"], "answer": rng.choices(answers, weights)[0]},
                {"chain": state["at"], "answer": right},
                {"chain": state["at"] + 1, "answer": right},
                {"type": "next"}, {"chain": "x"}, {},
            ]), clock[0]

        played, final = _drive(game, content, choose, 140)
        reveal = game.reveal(content, final)
        reveal.pop("score")
        log = [{k: e[k] for k in ("chain", "given", "right", "value", "ms")} for e in final["log"]]
        cases.append({"puzzle": {**content, "time_limit_s": game.settings.time_limit_s}, "log": log,
                      "end": final["end"], "reveal": reveal, **played})
    return cases


def triples_play() -> list[dict]:
    cases = []
    for seed in range(24):
        rng = random.Random(1800 + seed)
        s = TripleSettings(time_limit_s=(30, 120, 300)[seed % 3], features=3 + seed % 2, table=(9, 12, 15)[seed % 3],
                           hint_button=seed % 5 != 4, show_count=seed % 2 == 0)
        game = Triples(s)
        content = game.generate(seed * 101 + 9, None, None)
        nf, clock = s.features, [0]

        def choose(state, n):
            clock[0] += rng.randint(300, 4000)
            if rng.random() < 0.015:
                clock[0] += rng.choice([s.time_limit_s * 1000 - clock[0] + rng.randint(-100, 1900), 30000])
            table, r = state["table"], rng.random()
            if r < 0.5:
                return {"type": "pick", "slots": list(rng.choice(find_triples(table, nf)))}, clock[0]
            if r < 0.7:
                return {"type": "pick", "slots": rng.sample(range(len(table)), 3)}, clock[0]
            if r < 0.8:
                return {"type": "hint"}, clock[0]
            if r < 0.9:
                return rng.choice([
                    {"type": "pick", "slots": [0, 0, 1]}, {"type": "pick", "slots": [0, 1]},
                    {"type": "pick", "slots": [0, 1, len(table)]}, {"type": "pick", "slots": ["0", 1, 2]},
                    {"type": "pick", "slots": [[0], 1, 2]}, {"type": "pick"}, {"type": "pick", "slots": [True, 1, 2]},
                ]), clock[0]
            return rng.choice([{"type": "deal"}, {}, None, {"type": 5}]), clock[0]

        played, final = _drive(game, content, choose, 130)
        cases.append({"puzzle": {**content, "hint_button": s.hint_button, "show_count": s.show_count,
                                 "time_limit_s": s.time_limit_s},
                      "reveal": game.reveal(content, final), "found": final["found"], "wrong": final["wrong"],
                      "hints": final["hints"], "at_ms": final["at_ms"], "end": final["end"], **played})
    return cases


def _order_set(rng: random.Random, n: int, k: int) -> BankSet:
    """A bank set of `n` items with numbers `k` apart or so (whole, or halves)."""
    keys = rng.sample(range(-40, 3000), n)
    if k % 3 == 0:
        keys = [key + 0.5 for key in keys]
    items = tuple(BankItem(f"Item {i}", f"{key}", key) for i, key in enumerate(keys))
    return BankSet(f"set{k}", f"Prompt {k}", items, k % 2 == 1, ("history", "science")[k % 2], ("easy", "medium", "hard")[k % 3])


def _order_dict(bset: BankSet) -> dict:
    return {"id": bset.id, "prompt": bset.prompt, "category": bset.category, "difficulty": bset.difficulty,
            "descending": bset.descending, "items": [{"label": i.label, "shown": i.shown, "key": i.key} for i in bset.items]}


def _strip(value, keys):
    """`value` without the keys (points and what they are made of, which stay in Python), at any depth."""
    if isinstance(value, dict):
        return {k: _strip(v, keys) for k, v in value.items() if k not in keys}
    if isinstance(value, list):
        return [_strip(v, keys) for v in value]
    return value


def in_order() -> dict:
    """In Order: the items a round takes from a set (the widest gaps), and whole plays."""
    spreads = []
    for k in range(60):
        rng = random.Random(2000 + k)
        bset = _order_set(rng, 4 + k % 5, k)
        n = 4 + k % min(3, len(bset.items) - 3)
        rnd = order_round(random.Random(k), bset, n)
        keys = sorted(item["key"] for item in rnd["items"])
        spreads.append({"set": _order_dict(bset), "items": n, "round_keys": [item["key"] for item in rnd["items"]],
                        "gap": min(b - a for a, b in zip(keys, keys[1:])), "span": keys[-1] - keys[0]})
    plays = []
    for seed in range(24):
        rng = random.Random(2500 + seed)
        rounds, items, clock = 1 + seed % 3, 4 + seed % 3, (10, 45, 60, 300)[seed % 4]
        game = InOrder(OrderSettings(rounds=rounds, items=items, clock_s=clock))
        sets = [_order_set(rng, rng.randint(items, 8), 100 + seed * 3 + r) for r in range(rounds)]
        content = {"rounds": [order_round(rng, b, items) for b in sets], "levels": [], "relaxed": [], "source": "picked"}
        clock_ms, shown = [0], [0]

        def choose(state, n):
            at = min(state["at"], rounds - 1)
            rnd = content["rounds"][at]
            r = rng.random()
            if state["revealing"]:
                clock_ms[0] = (state["answered_ms"] or 0) + rng.choice([500, 3000, 40000])
                if r < 0.85:
                    return {"type": "next"}, clock_ms[0]
                return {"order": list(range(items))}, clock_ms[0]
            if r < 0.12:
                clock_ms[0] = max(clock_ms[0], state["shown_ms"]) + rng.randint(100, 2000)
                return {"__hint": "place_one"}, clock_ms[0]
            at_ms = state["shown_ms"] + rng.choice([800, 3000, clock * 1000 - 1200, clock * 1000 - 100, clock * 1000 + 800,
                                                    clock * 1000 + 1800, clock * 1000 + 25000])
            clock_ms[0] = max(clock_ms[0], at_ms)
            right = [rnd["order"].index(k) for k in range(items)]
            bad = [[*right, 0], right[:-1], [0] * items, [*right[:-1], items], [*right[:-1], -1], "abc", [*right[:-1], True],
                   [str(k) for k in right], [float(k) for k in right]]
            if r < 0.5:
                return {"order": right}, clock_ms[0]
            if r < 0.7:
                return {"order": rng.sample(range(items), items)}, clock_ms[0]
            if r < 0.78:
                return {"order": None}, clock_ms[0]
            if r < 0.88:
                return {"order": rng.choice(bad)}, clock_ms[0]
            return rng.choice([{}, None, {"order": "x"}, {"type": "skip"}, []]), clock_ms[0]

        played, final = _drive(game, content, choose, 90)
        played = _strip(played, ("share", "points", "bonus", "score"))
        plays.append({"puzzle": {**content, "clock_s": clock}, "answers": [
            {k: a[k] for k in ("index", "result", "placed", "right", "ms")} for a in final["answers"]],
            "reveal": {"rounds": [{k: v for k, v in r.items() if k not in ("share", "points", "bonus")}
                                  for r in game.reveal(content, final)["rounds"]]}, **played})
    return {"spreads": spreads, "plays": plays}


def trace_play() -> list[dict]:
    """Trace: the paths' difficulty and times from the settings, and whole runs of strokes (good,
    broken, early, late) through Python's own `move`."""
    rows = [
        {}, {"direction": "order"}, {"direction": "reverse", "lives": 2}, {"grid": "3", "target": 8},
        {"grid": "hex", "revisit": True, "hazards": 2}, {"grid": "5", "hazards": 3, "coal_ends_run": False},
        {"turn": "quarter", "lives": 1}, {"turn": "mix", "preview": "draw", "lives": 4},
        {"twist_from": 2, "twist_odds": 100, "twist_max": 2, "twist_two": 100, "twist_mirror": True, "twist_back": True,
         "twist_ink": True, "target": 12},
        {"preview": "flash", "step_ms": 450, "hazards": 1, "coal_near": False}, {"revisit": True, "load_start": 6.0, "load_end": 9.0},
        {"target": 5, "stretch_paths": 5, "stretch_step": 3.0, "grid": "4"},
    ]
    cases = []
    for seed in range(24):
        rng = random.Random(3000 + seed)
        settings = dict(rows[seed % len(rows)])
        game = Trace(TraceSettings(**settings))
        content = game.generate(seed * 53 + 11, None, None)
        s = game.settings
        loads = [[trace_load(trace_grid(r["kind"])[0], r["path"]) for r in [rnd, *spares]]
                 for rnd, spares in zip(content["rounds"], content["spares"])]
        clock = [0]

        def choose(state, n):
            at, tries = state["at"], state["tries"]
            rnd = game._round(content, min(at, len(content["rounds"]) - 1), tries) or content["rounds"][-1]
            before = game._before_ms(rnd, state["waived"])
            ahead = state["since_ms"] + before
            path, dots = rnd["path"], len(trace_grid(rnd["kind"])[0])
            r = rng.random()
            # when the stroke comes: in time, as early as allowed, a hair too early, as late as allowed, a hair late
            when = state["since_ms"] + rng.choice([
                before + rng.randint(0, rnd["limit_ms"]), before - 250, before - 251, before - 1500,
                before + rnd["limit_ms"] + 2500, before + rnd["limit_ms"] + 2501])
            when = when if r < 0.5 else ahead + rng.randint(0, rnd["limit_ms"])
            good = list(path) if rng.random() < 0.5 else list(reversed(path))
            off = [d for d in range(dots) if d not in path]
            options = [
                good, good, good, good[:-1], good[:1], good[1:], [*good, good[-1]], [*good, rng.randrange(dots)],
                [good[0], rng.randrange(dots), *good[1:]], [*off[:1], *good], [*good[:2], *rnd["hazards"][:1], *good[2:]],
                rnd["hazards"][:1] + good, [], [dots], [-1], [0] * 41, "abc", None, [True, 1], good + good,
            ]
            trail = rng.choice(options)
            mv = {"round": at, "try": tries, "trail": trail}
            if rng.random() < 0.07:
                mv = rng.choice([{"round": at + 1, "try": tries, "trail": good}, {"round": at, "try": tries + 1, "trail": good},
                                 {"round": at, "trail": good}, {"round": -1, "trail": good}, {"trail": good}, {}, None,
                                 {"round": "0", "try": 0, "trail": good}])
            clock[0] = when
            return mv, when

        played, final = _drive(game, content, choose, 140, drop_response=("score",))
        for rec in [played, *played["steps"]]:  # the engine says `traced` where Python says `points`
            for part in (rec.get("response"), rec.get("view")):
                if part is not None and "points" in part:
                    part["traced"] = part.pop("points")
        cases.append({"settings": settings, "puzzle": {**content, "direction": s.direction, "lives": s.lives,
                                                       "coal_ends_run": s.coal_ends_run},
                      "loads": loads, "traced": final["points"], "lost": final["lost"], "why": final["why"],
                      "reveal": game.reveal(content, final), **played})
    return cases


def liftoff() -> dict:
    """Liftoff: how a typed answer is found on a prompt's list (names, accents, plurals, a letter
    off), and whole days played with and without the judge's verdicts."""
    rng = random.Random(77)
    listed = lift_answers.prompts()
    prompts = {p["id"]: p for p in rng.sample(listed, 12)}

    def typos(name):
        out = [name, name.upper(), name.lower(), f"  {name}  ", f"the {name}", f"le {name}", f"{name}s", f"{name}es", name[:-1], name + "x",
               name.replace(" ", ""), f"{name}!", unicodedata.normalize("NFKD", name).encode("ascii", "ignore").decode()]
        if len(name) > 3:
            i = rng.randrange(len(name) - 1)
            out += [name[:i] + name[i + 1] + name[i] + name[i + 2:], name[:i] + "q" + name[i + 1:], name[:i] + name[i + 1:], name[:i] + "z" + name[i:]]
        return out

    finds = []
    for pid, prompt in prompts.items():
        for answer in prompt["answers"]:
            names = [answer["en"], *answer["fr"], *answer["aka"]]
            for name in rng.sample(names, min(2, len(names))):
                for typed in typos(name):
                    finds.append({"prompt": pid, "typed": typed, "index": lift_answers.find(pid, typed)})
        for typed in ["", " ", "???", "the", "a b c", "zzzzzzzz", "x" * 70, "ça"]:
            finds.append({"prompt": pid, "typed": typed, "index": lift_answers.find(pid, typed)})
    hits = [f for f in finds if f["index"] is not None]
    finds = [f for f in finds if f["index"] is None] + rng.sample(hits, min(len(hits), 3500))
    norms = ["Crème brûlée", "L'Éléphant", "The  Ocean!", "Ça va?", "İstanbul", "ǅ", "ﬁsh", "Ｔｏｋｙｏ", "Æsir", "straße", "Ørsted",
             "Łódź", "the", "an apple", "an  ", "A-1", "l'eau", "Al-Mina", "El Salvador", "Sao Tomé & Príncipe", "Zürich", "Đà Nẵng",
             "ñandú", "naïve café", "ǆ", "½", "x²", "Ǳ", "Ὀδυσσεύς", "日本", "مرحبا", "Lac Léman", "Dr. Who?", "UN", "une idée"]
    norms += [n for p in prompts.values() for a in p["answers"][:6] for n in (a["en"], *a["fr"], *a["aka"])]
    norms = [{"text": t, "norm": lift_answers.norm(t)} for t in norms]

    plays = []
    for seed in range(20):
        rng = random.Random(4000 + seed)
        rounds, clock = 3 + seed % 5, (10, 20, 45, 60)[seed % 4]
        game = Liftoff(LiftSettings(rounds=rounds, clock_s=clock))
        ids = rng.sample(list(prompts), rounds) if rounds <= len(prompts) else list(prompts)[:rounds]
        content = {"day": 1, "prompts": ids}
        window, now = clock * 1000, [0]

        def choose(state, n):
            at = min(state["at"], rounds - 1)
            prompt = prompts[ids[at]]
            r = rng.random()
            if state["revealing"]:
                now[0] = (state["answered_ms"] or 0) + rng.choice([400, 2500, 40000])
                if r < 0.85:
                    return {"type": "next"}, now[0]
                return {"index": at, "answer": "anything"}, now[0]
            inside = state["shown_ms"] + rng.randint(300, window - 1500)
            known = rng.choice(prompt["answers"])
            name = rng.choice(typos(rng.choice([known["en"], *known["fr"], *known["aka"]])))
            verdicts = [None, Verdict(False), Verdict(True, "jet"), Verdict(True, "satellite", "x"), Verdict(True, "space"),
                        Verdict(True), Verdict(True, "balloon", rng.choice(prompt["answers"])["en"]),
                        Verdict(True, "paper_plane", known["en"]), Verdict(True, "stratosphere", "no such answer")]
            if r < 0.5:
                now[0] = inside
                return {"index": at, "answer": name}, now[0], rng.choice(verdicts)
            if r < 0.68:
                now[0] = inside
                return {"index": at, "answer": rng.choice(["Zorblax", "xx yy", "Mount Nothing", "a" * 59, "Fiji Islands 2"])}, now[0], rng.choice(verdicts)
            if r < 0.76:
                now[0] = state["shown_ms"] + window + rng.choice([-1500, -1001, -999, 0, 1000, 1500, 1501, 3000])
                return {"index": at, "timeout": True}, now[0]
            if r < 0.82:
                now[0] = state["shown_ms"] + window + rng.choice([1400, 1501, 2000, 40000])
                return {"index": at, "answer": name}, now[0], rng.choice(verdicts)
            now[0] = inside
            return rng.choice([{"index": at + 1, "answer": name}, {"index": at, "answer": ""}, {"index": at, "answer": "  "},
                               {"index": at, "answer": "b" * 61}, {"index": at, "answer": 5}, {"index": at}, {}, None,
                               {"index": "0", "answer": name}, {"type": "skip"}]), now[0], rng.choice(verdicts)

        played, final = _drive(game, content, choose, 120)
        played = _strip(played, ("points", "score", "km", "band"))
        reveal = _strip(game.reveal(content, final), ("points", "score", "km", "band"))
        answers = [{k: a[k] for k in ("index", "result", "tier", "ms")} for a in final["answers"]]
        plays.append({"puzzle": {"day": 1, "prompts": [prompts[i] for i in ids], "clock_s": clock},
                      "answers": answers, "reveal": {"prompts": reveal["prompts"]}, **played})
    return {"prompts": list(prompts.values()), "finds": finds, "norms": norms, "plays": plays}


def _chain_rows() -> tuple[Compounds, list[tuple[list[str], list[str | None]]], list[list[str]]]:
    pairs = [(r["first"], r["second"]) for r in csv.DictReader(open("scripts/data/link_compounds.csv", encoding="utf-8"))]
    chains = []
    for r in csv.DictReader(open("scripts/data/link_chains.csv", encoding="utf-8")):
        clues = [c or None for c in (r["clues"] or "").split("|")]
        chains.append((split_words(r["words"]), clues))
    return Compounds.of(pairs), chains, [list(p) for p in pairs]


def link_chain() -> dict:
    """Link Chain: which chains can't be played (the compound list, a word that fits twice), the tiles
    a day's chain is made with, and whole games through Python's own `move` and hints."""
    compounds, chains, pairs = _chain_rows()
    rng = random.Random(5150)
    candidates = [words for words, _ in chains]
    for words in rng.sample(candidates, 120):  # a word swapped, or the chain cut or stretched: often no longer a chain
        swapped = list(words)
        swapped[rng.randrange(len(words))] = rng.choice(rng.choice(candidates))
        candidates.append(swapped)
        candidates.append(words[: rng.randint(2, len(words))])
    candidates += [["A"], ["CROSS", "WIND"], ["CROSS", "WIND", "MILL", "STONE", "AGE", "LONG", "TIME", "OUT", "BACK"],
                   ["CROSS", "W1ND", "MILL"], ["CROSS", "WINDOWSILLS", "MILL"], ["cross", "wind", "mill"], ["", "WIND", "MILL"]]
    problems = []
    for words in candidates:
        why = word_errors(words) or [p.message for p in chain_problems(words, compounds)]
        problems.append({"words": words, "why": why})

    # the playable chains, one of each size and then more, with a row each
    playable = [(w, c) for w, c in chains if not chain_problems(w, compounds)]
    made, plays = [], []
    for k, (words, clues) in enumerate(rng.sample(playable, 60)):
        links = len(words) - 2
        mode = ("tiles", "tiles", "keys")[k % 3]
        row = ChainDay(links=links, mode=mode, decoys=k % 5, first_letter=k % 4 == 1, fast_s=60)
        chain = BankChain(f"c{k}", tuple(words), "everyday", tuple(clues))
        bank = ChainBank((chain,), compounds)
        tiles = chain_tiles(random.Random(k), chain, row, bank)
        if tiles is None:
            continue
        content = chain_content(chain, row, tiles, "auto")
        made.append({"content": {"id": chain.id, "words": words, "clues": clues,
                                 "row": {"links": links, "mode": mode, "decoys": row.decoys, "first_letter": row.first_letter}},
                     "python": content})
        if len(plays) >= 30:
            continue
        rules = {"order": ("top", "any")[k % 2], "show_compound": k % 3 != 2, "passes": k % 4, "wrong_per_link": (0, 1, 3, 5)[k % 4]}
        game = LinkChain(ChainRules(**rules))
        clock = [0]

        def choose(state, n, words=words, content=content, game=game, k=k):
            can = game.can_solve(state) or [0]
            clock[0] += rng.randint(500, 9000)
            i = rng.choice(can) if rng.random() < 0.6 else min(can[0], len(content["tiles"]) - 1)
            word = words[i + 1]
            tiles_here = list(content["tiles"][i]) or [rng.choice("ABCDEFGHIKLMNOPRSTUWY") for _ in word]
            shuffled = rng.sample(tiles_here, len(tiles_here))
            near = "".join(shuffled[: len(word)])
            if len(near) < len(word):
                near += "".join(rng.choice("ABCDEFGHIKLMNOPRSTUWY") for _ in range(len(word) - len(near)))
            ask = {"word": i} if rng.random() < 0.5 else {}
            r = rng.random()
            if r < 0.30:
                return {**ask, "guess": rng.choice([word, word.lower(), f" {word} "])}, clock[0]
            if r < 0.50:
                return {**ask, "guess": near}, clock[0]
            if r < 0.58:
                return {**ask, "guess": rng.choice(["", "A", word + "S", "12", 5, None, "é" * len(word), word[:-1] + "1"])}, clock[0]
            if r < 0.64:
                return {**ask, "action": "pass"}, clock[0]
            if r < 0.68:
                return {**ask, "action": rng.choice(["guess", "skip", None, 5]), "guess": near}, clock[0]
            if r < 0.80:
                return {"__hint": rng.choice(["first_letter", "remove_decoys", "clue"]), **ask}, clock[0]
            if r < 0.84:
                return {"word": rng.choice([-1, 99, "0", True, links]), "guess": word}, clock[0]
            if r < 0.88:
                return rng.choice([{}, None, {"guess": near, "word": None}]), clock[0]
            return {**ask, "guess": near}, clock[0]

        played, final = _drive(game, content, choose, 90, drop_response=("points", "score", "hints", "cost"))
        facts = {"links": links, "found": sum(o == "found" for o in final["outcomes"]),
                 "passed": sum(o == "passed" for o in final["outcomes"]), "auto_passed": sum(o == "auto" for o in final["outcomes"]),
                 "wrong": sum(final["wrong"]), "passes": final["passes"], "done_ms": final["done_ms"],
                 "hints": len(final.get("hints") or [])}
        plays.append({"puzzle": {**content, **rules}, "facts": facts, "reveal": game.reveal(content, final), **played})
    return {"compounds": pairs, "problems": problems, "made": made, "plays": plays}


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


def unjam() -> list[dict]:
    cases = []
    for seed in range(16):
        rng = random.Random(seed)
        n = (6, 6, 5, 6)[seed % 4]
        difficulty = ("easy", "medium", "hard", "expert")[seed % 4]
        b = traffic.make_board(rng, n, 12, 0.25, difficulty, seed % 3)
        vs = [(bool(a), ln, line) for a, ln, line in b["vehicles"]]
        start = tuple(b["start"])
        layouts = [(vs, list(start))]
        for t in range(3):  # random layouts: some stuck, some loose
            lvs, lpos = traffic._random_layout(rng, n, (n - 1) // 2, 6 + 3 * t, 0.3, b["walls"])
            layouts.append((lvs, lpos))
        clusters = []
        for lvs, lpos in layouts:
            for cap in (10**6, 500):
                c = traffic._Cluster(n, lvs, tuple(lpos), b["walls"], cap)
                clusters.append({
                    "vehicles": [[a, ln, line] for a, ln, line in lvs], "start": lpos, "cap": cap,
                    "size": c.size, "big": c.big, "max_dist": c.max_dist,
                    "dist": None if c.big else c.dist[0],
                    "path": c.path(0) if not c.big and c.dist[0] >= 0 else None,
                })
        grid = traffic._occupied(n, vs, start, b["walls"])
        ranges = [list(traffic.slide_range(n, vs, start, i, grid)) for i in range(len(vs))]
        logs = ["".join(b["solution"])]
        for _ in range(12):
            parts = []
            for _ in range(rng.randrange(1, 25)):
                x = rng.random()
                parts.append("-" if x < 0.1 else "*" if x < 0.13 else f"{chr(97 + rng.randrange(len(vs) + 1))}{rng.randrange(n)}")
            logs.append("".join(parts))
        logs += ["a", "A1", logs[0] + "b1", "-" + logs[0]]
        replays = []
        for log in logs:
            for undo in (True, False):
                out = traffic.replay(b, [log], undo)
                replays.append({"log": log, "undo": undo, "out": None if out is None else list(out)})
        cases.append({"size": n, "vehicles": b["vehicles"], "start": b["start"], "walls": b["walls"],
                      "optimal": b["optimal"], "clusters": clusters, "ranges": ranges, "replays": replays})
    return cases


def waterworks() -> list[dict]:
    cases = []
    for seed in range(30):
        rng = random.Random(seed)
        size = 5 + seed % 4
        start, built, route = water.make_board(rng, size)
        boards = [start, built]
        for _ in range(4):
            boards.append([water.rotate(m, rng.randrange(4)) for m in built])
        boards.append([rng.randrange(16) for _ in built])
        cases.append({
            "size": size, "tiles": start, "built": built, "route": route,
            "rotations": [[water.rotate(m, k) for k in range(6)] for m in range(16)] if seed == 0 else None,
            "right": [water.right_turns(t, b) for t, b in zip(start, built)],
            "boards": [{"masks": m, "wet": sorted(water.wet_tiles(size, m)), "solved": water.is_solved(size, m)} for m in boards],
        })
    return cases


def sprint_2048() -> dict:
    rng = random.Random(3)
    swipes = []
    for _ in range(300):
        n = rng.randint(3, 5)
        board = [rng.choice([0, 0, 0, 2, 2, 4, 8, 16, 32, 64, 128]) for _ in range(n * n)]
        swipes.append({"size": n, "board": board, "value": g2048._value(board, n),
                       "can_move": g2048.can_move(board, n),
                       "swipes": {d: list(g2048.swipe(board, n, d)) for d in g2048.DIRS}})
    games = []
    real_spawn = g2048.spawn
    for seed in range(8):
        steps = []

        def spawn(board, s, k, four_pct):
            out = real_spawn(board, s, k, four_pct)
            steps.append({"before": list(board), "after": out[0]})
            return out

        g2048.spawn = spawn
        try:
            n = 4 + seed % 2
            played = g2048.bot_play(n, seed, 10, 120)
        finally:
            g2048.spawn = real_spawn
        start = steps[:2]
        games.append({"size": n, "start": start[1]["after"], "steps": steps[2:], **played})
    return {"swipes": swipes, "games": games}


def make_24() -> dict:
    rng = random.Random(24)
    rules_list = [
        (24, "+-*/", False), (24, "+-*/", True), (24, "+-*", False), (10, "+-*/", False),
        (27, "+-*/", False), (36, "*/", True), (0, "+-", False), (13, "+-*/", True),
    ]
    sets = []
    for i in range(240):
        target, ops, fractions = rules_list[i % len(rules_list)]
        nums = tuple(sorted(rng.randint(0 if i % 11 == 0 else 1, 13) for _ in range(4)))
        found = m24.solve(nums, m24.Rules.of(target, ops, fractions))
        sets.append({"numbers": list(nums), "target": target, "ops": list(ops), "fractions": fractions,
                     "solved": None if found is None else [found.ways, found.answer, found.last]})
    answers = []
    texts = ["(13-10+1)*6", "4*6", "8/(3-8/3)", "8/(3-8/3)", "6*4", "3*8", "(1+2+3)*4", "1+2+3*4",
             "", "  ", "4*", "((4)*6)", "4 * 6", "4*06", "2-3+25", "6/4*16", "2*(3+4)*", "2**3",
             "1/0", "7-8+9*3", "x+1", "(2+2)*(3+3)", "99999999999999999999*1", "4×6"]
    numbers = [[1, 6, 10, 13], [4, 6], [3, 3, 8, 8], [3, 3, 8, 8], [4, 6], [3, 8], [1, 2, 3, 4], [1, 2, 3, 4],
               [4, 6], [4, 6], [4, 6], [4, 6], [4, 6], [4, 6], [2, 3, 25], [4, 6, 16], [2, 3, 4], [2, 3],
               [0, 1], [7, 8, 9, 3], [1, 1], [2, 2, 3, 3], [1, 1], [4, 6]]
    for k, (text, nums) in enumerate(zip(texts, numbers, strict=True)):
        for fractions in (False, True):
            rules = m24.Rules.of(24, "+-*" if k == 19 else "+-*/", fractions)
            try:
                done = m24.check(text, nums, rules)
                out = {"steps": [[m24.plain(a), op, m24.plain(b), m24.plain(v)] for a, op, b, v in done]}
            except m24.AnswerError as e:
                out = {"code": e.code, "message": e.message}
            answers.append({"answer": text, "numbers": nums, "fractions": fractions,
                            "ops": "+-*" if k == 19 else "+-*/", **out})
    return {"sets": sets, "answers": answers}


def code_breaker() -> list[dict]:
    cases = []
    rng = random.Random(5)
    for i in range(200):
        length, symbols = rng.randint(3, 6), rng.randint(6, 10)
        repeats = i % 2 == 0
        secret = make_secret(rng, length, symbols, repeats)
        guess = [rng.randrange(symbols) for _ in range(length)]
        cases.append({"secret": secret, "guess": guess, "clue": list(code_clue(secret, guess)),
                      "self": list(code_clue(secret, secret)), "space": code_space(length, symbols, repeats),
                      "length": length, "symbols": symbols, "repeats": repeats})
    return cases


def mini_golf() -> list[dict]:
    cases = []
    for seed in range(10):
        rng = random.Random(seed)
        hole = golf.draw_hole(rng, seed % 2 == 1)
        rolls = []
        for _ in range(25):
            if rng.random() < 0.7:
                x, y = hole["tee"]["x"], hole["tee"]["y"]
            else:
                x, y = round(rng.uniform(3, 97), 2), round(rng.uniform(3, 137), 2)
            angle, power = rng.randrange(3600), rng.randint(5, 100)
            r = golf.roll(hole, x, y, angle, power)
            rolls.append({"x": x, "y": y, "angle": angle, "power": power, "to": [r.x, r.y], "sunk": r.sunk,
                          "steps": r.steps, "closest": r.closest, "path": r.path})
        ace = golf.find_ace(hole) if seed < 6 else None
        if ace is not None:
            r = golf.roll(hole, hole["tee"]["x"], hole["tee"]["y"], round(ace["angle"] * 10), round(ace["power"] * 100))
            rolls.append({"x": hole["tee"]["x"], "y": hole["tee"]["y"], "angle": round(ace["angle"] * 10),
                          "power": round(ace["power"] * 100), "to": [r.x, r.y], "sunk": r.sunk,
                          "steps": r.steps, "closest": r.closest, "path": r.path})
        cases.append({"hole": hole, "rolls": rolls, "ace": ace, "searched": seed < 6})
    return cases


# ---------------------------------------------------------------- batch 2: word and pattern games


def _fnv(texts) -> str:
    """FNV-1a (64 bit) of the texts joined by newlines, in hex: what the Rust tests compare long lists by."""
    h = 0xCBF29CE484222325
    for byte in "\n".join(texts).encode():
        h = ((h ^ byte) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return f"{h:016x}"


def missing_piece_play() -> list[dict]:
    """Missing Piece: whole games through Python's own `move` (right and wrong picks, the wrong puzzle, bad picks)."""
    cases = []
    for seed in range(24):
        rng = random.Random(7000 + seed)
        count, options = 3 + seed % 8, 3 + seed % 4
        game = PieceGame(PieceSettings(puzzles=count, options=options))
        content = game.generate(seed * 13 + 1, None, None)
        clock = [0]

        def choose(state, n):
            at = state["at"]
            puzzle = content["puzzles"][min(at, count - 1)]
            clock[0] += rng.randint(300, 12000)
            r = rng.random()
            if r < 0.5:
                return {"index": at, "choice": puzzle["answer"]}, clock[0]
            if r < 0.75:
                return {"index": at, "choice": rng.choice([k for k in range(options) if k != puzzle["answer"]])}, clock[0]
            if r < 0.82:
                return {"index": at + rng.choice([-1, 1, 3]), "choice": 0}, clock[0]
            if r < 0.9:
                return {"index": at, "choice": rng.choice([-1, options, "1", True, None, 1.5])}, clock[0]
            return rng.choice([{}, None, {"index": "0", "choice": 0}, {"index": True, "choice": 0}, {"choice": 0}]), clock[0]

        played, final = _drive(game, content, choose, 60, drop_view=("score",))
        played = _strip(played, ("points", "bonus", "score"))
        cases.append({"puzzle": content, "answers": [{k: a[k] for k in ("index", "choice", "result", "ms")} for a in final["answers"]],
                      "reveal": _strip(game.reveal(content, final), ("points",)), **played})
    return cases


def odd_one_out_play() -> dict:
    """Odd One Out: the rounds' shape by level, curve and kind (the draws are the engine's own), and whole games where
    each tap is the odd tile or another (`_as`), so the engine can tap its own."""
    rounds = []
    for curve in ("gentle", "normal", "steep"):
        for level in range(0, 45, 3):
            for kind in ("colour", "glyph", "emoji", "rotation"):
                s = OddSettings(kind=kind, curve=curve, start_grid=3, max_grid=9)
                made = [odd_round(random.Random(level * 101 + i), s, level) for i in range(40)]
                per_grow, shrink = {"gentle": (4, 0.045), "normal": (3, 0.065), "steep": (2, 0.09)}[curve]
                strength = max(0.04, 1 - level * shrink)
                tier = 0 if strength > 0.66 else 1 if strength > 0.33 else 2
                row = {"curve": curve, "level": level, "kind": kind, "n": made[0]["n"], "ns": sorted({m["n"] for m in made})}
                if kind in ("colour", "rotation"):
                    def gap(m):
                        a, b = m["cells"][0 if m["odd"] else 1], m["cells"][m["odd"]]
                        if kind == "colour":
                            a, b = (float(x.split(", ")[2].rstrip("%)")) for x in (a, b))
                        return round(abs(b - a), 1)
                    row["gaps"] = sorted({gap(m) for m in made})
                else:
                    pairs = (odd_glyphs if kind == "glyph" else odd_emojis)[tier]
                    row["pairs"] = [[a, b] for a, b in pairs] + [[b, a] for a, b in pairs]
                rounds.append(row)
    plays = []
    for seed in range(24):
        rng = random.Random(8000 + seed)
        settings = {"kind": ("mixed", "colour", "glyph", "emoji", "rotation")[seed % 5], "curve": ("gentle", "normal", "steep")[seed % 3],
                    "start_grid": 2 + seed % 4, "max_grid": 4 + seed % 6, "step_back": seed % 2 == 1,
                    "time_limit_s": (10, 20, 45, 60)[seed % 4]}
        game = OddGame(OddSettings(**settings))
        content = game.generate(seed * 977 + 5, None, None)
        limit = settings["time_limit_s"] * 1000
        clock = [0]

        def choose(state, n):
            clock[0] += rng.randint(200, 2500)
            if rng.random() < 0.04:
                clock[0] += rng.choice([limit // 2, limit - clock[0] + rng.randint(-1200, 1800)])
            rnd = odd_round_of(content, state, game.settings)
            serial, r = state["serial"], rng.random()
            if r < 0.6:
                return {"serial": serial, "tap": rnd["odd"], "_as": "odd"}, clock[0]
            if r < 0.8:
                return {"serial": serial, "tap": rng.choice([k for k in range(rnd["n"] ** 2) if k != rnd["odd"]]), "_as": "wrong"}, clock[0]
            if r < 0.86:
                return {"serial": serial + rng.choice([-1, 1, 7]), "tap": 0, "_as": "raw"}, clock[0]
            if r < 0.92:
                return {"serial": serial, "tap": rnd["n"] ** 2 + rng.choice([0, 1, 5]), "_as": "raw"}, clock[0]
            return rng.choice([{}, None, {"serial": "0", "tap": 0, "_as": "raw"}, {"serial": serial, "tap": True, "_as": "raw"},
                               {"serial": serial, "tap": -1, "_as": "raw"}, {"serial": 100001, "tap": 0, "_as": "raw"},
                               {"serial": serial, "tap": 81, "_as": "raw"}]), clock[0]

        played, final = _drive(game, content, choose, 80, drop_view=("score",))
        played = _strip(played, ("score",))
        plays.append({"puzzle": {**content, **{k: v for k, v in settings.items()}}, "found": final["found"], "wrong": final["wrong"],
                      "took_ms": final["took_ms"], "level": final["max_level"] + 1, "max_grid": final["max_grid"], "end": final["end"],
                      "reveal": game.reveal(content, final), **played})
    return {"rounds": rounds, "plays": plays}


def _wcn_grid(rng: random.Random) -> list[list[int]]:
    kind = rng.randrange(4)
    if kind == 0:
        return [[rng.randrange(5)] * 3 for _ in range(3)]
    if kind == 1:
        step = rng.choice([-2, -1, 1, 2, 3])
        return [[(b := rng.randrange(5)) % 5, (b + step) % 5, (b + 2 * step) % 5] for _ in range(3)]
    if kind == 2:
        vals = rng.sample(range(5), 3)
        return [[vals[(c + r * rng.choice([1, 2])) % 3] for c in range(3)] for r in range(3)]
    return [[rng.randrange(5) for _ in range(3)] for _ in range(3)]


def what_comes_next_play() -> dict:
    """What Comes Next: the row rules, the cells a swap mends, whole matrices of both kinds and whole games."""
    rng = random.Random(9000)
    grids = []
    for _ in range(300):
        g = _wcn_grid(rng)
        if rng.random() < 0.5:  # one cell off
            g[rng.randrange(3)][rng.randrange(3)] = rng.randrange(5)
        a = rng.choice(["count", "size", "shape", "colour", "fill", "rot"])
        probe = [row[:] for row in g]
        grids.append({"grid": g, "attr": a, "plain": row_rule_holds(g, False), "cyclic": row_rule_holds(g, True),
                      "fixers": sorted(wcn_fixers(probe, a))})
    matrices = []
    for seed in range(180):
        r = random.Random(seed * 7 + 1)
        rules, options = 1 + seed % 3, 3 + seed % 6
        m = make_intruder(r, rules) if seed % 3 == 2 else make_complete(r, rules, options)
        entry = {"rules": rules, "options": options, "matrix": m}
        if m["kind"] == "complete":
            entry["consistent"] = [fig_consistent(m["grid"], f) for f in m["options"]]
        else:
            a = m["fix"]["attr"]
            g = [[f[a] for f in row] for row in m["grid"]]
            entry["holds"] = row_rule_holds(g, a == "rot")
            entry["fixers"] = sorted(wcn_fixers(g, a))
        entry["fix_text"] = wcn_fix_text(m["fix"]) if m["kind"] == "intruder" else None
        matrices.append(entry)
    plays = []
    for seed in range(24):
        r = random.Random(9500 + seed)
        settings = {"rounds": 3 + seed % 8, "round_s": (5, 10, 40, 120)[seed % 4], "rules": 1 + seed % 3, "options": 3 + seed % 6,
                    "intruder_pct": (0, 25, 50, 100)[seed % 4], "show_rule": seed % 3 != 0, "time_limit_s": (20, 120, 300)[seed % 3]}
        game = WcnGame(WcnSettings(**settings))
        content = game.generate(seed * 31 + 7, None, None)
        round_ms, limit = settings["round_s"] * 1000, settings["time_limit_s"] * 1000
        clock = [0]

        def choose(state, n):
            at = min(state["at"], len(content["puzzles"]) - 1)
            puzzle = content["puzzles"][at]
            if state["phase"] == "reveal":
                clock[0] = (state["answered_ms"] or 0) + r.choice([300, 2000, 9000, 20000])
                if r.random() < 0.88:
                    return {"type": "next"}, clock[0]
                return {"index": at, "choice": 0}, clock[0]
            took = r.choice([500, round_ms // 3, round_ms - 1500, round_ms - 500, round_ms + 800, round_ms + 2500, round_ms + 9000])
            clock[0] = max(clock[0], state["shown_ms"] + took)
            if r.random() < 0.05:
                clock[0] = max(clock[0], limit + r.choice([-300, 0, 400, 3000]))
            field = "choice" if puzzle["kind"] == "complete" else "cell"
            top = len(puzzle["options"]) if puzzle["kind"] == "complete" else 9
            right = puzzle["answer"] if puzzle["kind"] == "complete" else puzzle["cell"]
            x = r.random()
            if x < 0.45:
                return {"index": at, field: right}, clock[0]
            if x < 0.65:
                return {"index": at, field: r.choice([k for k in range(top) if k != right])}, clock[0]
            if x < 0.78:
                return {"index": at, field: None}, clock[0]
            if x < 0.84:
                return {"index": at + r.choice([-1, 1]), field: 0}, clock[0]
            if x < 0.9:
                return {"index": at, field: r.choice([-1, top, "0", True, 1.5])}, clock[0]
            if x < 0.94:
                return {"index": at, "choice" if field == "cell" else "cell": 0}, clock[0]
            return r.choice([{}, None, {"index": "0"}, {"type": "skip"}, {"index": 2000, field: 0}]), clock[0]

        played, final = _drive(game, content, choose, 90, drop_view=("score",))
        played = _strip(played, ("points", "score"))
        plays.append({"puzzle": {**content, "time_limit_s": settings["time_limit_s"]},
                      "log": final["log"], "end": final["end"], "reveal": _strip(game.reveal(content, final), ("score",)), **played})
    return {"grids": grids, "matrices": matrices, "plays": plays}


def nerdle_play() -> dict:
    """Nerdle: which texts are true equations and their canonical form, the equations Python makes, and whole games."""
    rng = random.Random(10_000)
    pool = []
    for length in range(5, 11):
        for ops in ("+-", "+-*", "+-*/"):
            for i in range(14):
                pool.append(make_equation(random.Random(length * 1000 + len(ops) * 100 + i), length, ops)[0])
    texts = list(pool)
    for eq in pool:
        left, right = eq.split("=")
        i = rng.randrange(len(eq))
        texts += [eq[:i] + rng.choice("0123456789+-*/=") + eq[i + 1:], eq[:i] + eq[i + 1:], eq + "0", eq.replace("=", "==", 1), left, "=" + right,
                  left + "=" + right + "0", "0" + eq, eq.replace("+", "+0", 1), left + "=0" + right]
    texts += ["", "=", "1=1", "1+1", "1+1=", "=2", "5/0+1=1", "7/2*2=7", "12/4/3=1", "3*4/6=2", "3+-4=-1", "+1+1=2", "2*=4", "1  +1=2",
              "1+1=2=2", "10-10=0", "0+0=0", "00+1=1", "2*0=0", "1/3*3=1", "9/3=3", "9/4*4=9"]
    checks = []
    for t in texts:
        why = nerdle_why(t)
        row = {"text": t, "why": why}
        if why is None:
            row["canonical"] = nerdle_canonical(t)
        checks.append(row)
    made = []
    for length in range(5, 11):
        for ops in ("+-", "+-*", "+-*/"):
            for seed in range(10):
                eq, fallback = make_equation(random.Random(seed * 17 + length), length, ops)
                made.append({"length": length, "ops": ops, "equation": eq, "fallback": fallback})
    plays = []
    for seed in range(24):
        r = random.Random(10_500 + seed)
        settings = {"length": 5 + seed % 6, "guesses": 3 + seed % 6, "ops": ("+-", "+-*", "+-*/")[seed % 3], "commutative": seed % 4 != 0,
                    "hard_mode": seed % 3 == 1, "time_limit_s": (30, 120, 300)[seed % 3]}
        game = NerdleGame(NerdleSettings(**settings))
        content = game.generate(seed * 53 + 9, None, None)
        answer, length = content["equation"], content["length"]
        others = [make_equation(random.Random(seed * 100 + k), length, settings["ops"])[0] for k in range(30)]
        clock = [0]

        def swap_around(eq):
            left, right = eq.split("=")
            for op in "+*":
                if left.count(op) == 1 and not any(c in left for c in "-/" + ("*" if op == "+" else "+")):
                    a, b = left.split(op)
                    return f"{b}{op}{a}={right}"
            return eq

        def choose(state, n):
            clock[0] += r.randint(500, 20000)
            if r.random() < 0.05:
                clock[0] += r.choice([settings["time_limit_s"] * 1000 - clock[0] + r.randint(-500, 700), 100000])
            x = r.random()
            green = {i: g[i] for g, ms in zip(state["guesses"], state["marks"]) for i, m in enumerate(ms) if m == "right"}
            if x < 0.2:
                return {"guess": answer}, clock[0]
            if x < 0.3:
                return {"guess": swap_around(answer)}, clock[0]
            if x < 0.6:
                return {"guess": r.choice(others)}, clock[0]
            if x < 0.7 and green:  # a guess that drops a green, and one that keeps them
                for _ in range(20):
                    cand = r.choice(others)
                    if all(cand[i] == ch for i, ch in green.items()) == (r.random() < 0.5):
                        return {"guess": cand}, clock[0]
            if x < 0.8:
                return {"guess": r.choice(["  {} \n", "\x1c{}\x1f", "\u00a0{}\u3000", "\t{}"]).format(r.choice(others))}, clock[0]
            return r.choice([{"guess": answer[:-1]}, {"guess": answer + "1"}, {"guess": "a" * length}, {"guess": "1+1=3" + "0" * (length - 5)},
                             {"guess": "9" * length}, {"guess": "="* length}, {"guess": 5}, {}, None, {"guess": ""}]), clock[0]

        played, final = _drive(game, content, choose, 40, drop_view=())
        plays.append({"puzzle": {**content, "hard_mode": settings["hard_mode"], "commutative": settings["commutative"],
                                 "time_limit_s": settings["time_limit_s"]},
                      "solved": final["solved"], "guesses": final["guesses"], "marks": final["marks"],
                      "reveal": game.reveal(content, final), **played})
    return {"checks": checks, "made": made, "plays": plays}


class _EqCtx:
    """The little the Equation's build reads from a day's context: the date and the promo year."""

    def __init__(self, day, promo_year=None):
        self.game_date = day
        if promo_year is not None:
            self.promo_year = promo_year


def equation_play() -> dict:
    """Equation: every hidden equation of each shape (by count and a hash), which texts are equations and why not,
    the promo years' lengths, and whole games with first guesses, locks, hints and the not-found places."""
    pools = []
    for length in (6, 8):
        for shape in [s for n in eq_shapes for s in eq_shapes[n]]:
            texts = eq_equations(shape, length)
            pools.append({"shape": shape, "length": length, "count": len(texts), "hash": _fnv(texts), "first": list(texts[:3]), "last": list(texts[-3:])})
    rng = random.Random(11_000)
    base = [t for length in (6, 8) for ops in ("+-*/", "+-", "*/", "+*") for t in rng.sample(eq_pool(length, ops), 30)]
    texts = list(base)
    for eq in base:
        i = rng.randrange(len(eq))
        texts += [eq[:i] + rng.choice("0123456789+-*/=x×÷− ") + eq[i + 1:], eq[:i] + eq[i + 1:], eq.replace("*", " × ").replace("/", "÷"),
                  eq.replace("*", "x"), eq.replace("-", "−"), "  " + eq + " ", eq.replace("=", "=0", 1), eq.upper(), eq + "1"]
    texts += ["", "=", "1+1", "1+1=", "=2", "5/0+1=1", "7/2*2=7", "12/4/3=1", "3*4/6=2", "3+-4=-1", "+1+1=2", "2*=4", "٣+٣=6", "1+1=2=2",
              "10-10=0", "0+0=0", "00+1=1", "2*0=0", "1/3*3=1", "9/3=3", "9/4*4=9", "1/3=0", "7/2*3=10", "1/7+1=1", "10/3*3=10", "123456*7=8", "9*3=27",
              "9\x1c*\x1d3=27", "9\u00a0*3=27", "9\u3000*3\t=27\n", "9*3=27\u200b", "\x1f9*3=27\x1e"]
    checks = []
    for t in texts:
        row = {"text": t, "norm": eq_normalized(t), "is": eq_arith.is_equation(t), "swapped": eq_swapped(t), "why": eq_arith.why_not_equation(t),
               "check": {ops: eq_check(eq_normalized(t), list(ops)) for ops in ("+-*/", "+-", "*/")}}
        checks.append(row)
    scores = [{"text": t, "answer": a, "score": eq_starter_score(t, a)} for a in rng.sample(eq_pool(6, "+-*/"), 12) for t in rng.sample(eq_pool(6, "+-*/"), 6)]
    promos = []
    for ops in (("+", "-", "*", "/"), ("+", "-"), ("*", "/"), ("+",)):
        for length in (6, 8):
            for year in (2026, 2027, 2028, 2031, 2033, 2040, 2055, 2060, 2077, 2099, 2100):
                s = EqSettings(ops_allowed=ops, promo_days=("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"),
                               week=tuple(EqDay(length=length, starter=False, show_eq=False, fast_s=60) for _ in range(7)))
                try:
                    content = EqGame(s).generate(year * 3 + length, None, _EqCtx(date(2026, 12, 14), year))
                except NoContentError:
                    promos.append({"ops": list(ops), "length": length, "year": year, "none": True})
                    continue
                promos.append({"ops": list(ops), "length": length, "year": year, "got_length": content["length"], "promo": content["promo"],
                               "result": eq_result_of(content["equation"]), "message": content["message"]})
    plays = []
    for seed in range(28):
        r = random.Random(11_500 + seed)
        ops = (("+", "-", "*", "/"), ("+", "-", "*"), ("+", "-"), ("*", "/", "+"))[seed % 4]
        settings = {"tries": 3 + seed % 6, "ops_allowed": ops, "accept_swapped": seed % 3 != 0, "keep_green": seed % 4 != 1,
                    "show_yellow": seed % 5 != 2, "starter_mode": "none" if seed % 7 == 6 else "given", "hints_from_try": 1,
                    "promo_days": ("Fri", "Sat") if seed % 2 else ()}
        game = EqGame(EqSettings(**settings))
        day = date(2026, 12, 14) + timedelta(days=seed % 7)
        content = game.generate(seed * 71 + 3, None, _EqCtx(day, 2027 + seed % 9))
        puzzle = {k: content[k] for k in ("length", "max_tries", "ops", "show_eq", "equation", "promo", "message", "starter")}
        puzzle.update(accept_swapped=settings["accept_swapped"], keep_green=settings["keep_green"], show_yellow=settings["show_yellow"])
        answer, length, allowed = content["equation"], content["length"], content["ops"]
        others = eq_pool(length, allowed)
        clock = [0]

        def choose(state, n):
            clock[0] += r.randint(500, 9000)
            x = r.random()
            if x < 0.2:
                return {"__hint": r.choice(["eq_spot", "operation", "result", "place_char", "place_char", "nothing"])}, clock[0]
            if x < 0.32:
                return {"guess": answer}, clock[0]
            if x < 0.4:
                return {"guess": eq_swapped(answer) or answer}, clock[0]
            if x < 0.75:
                return {"guess": r.choice(others)}, clock[0]
            if x < 0.8:
                return {"guess": r.choice(others).replace("*", " × ").replace("/", "÷")}, clock[0]
            off = [o for o in "+-*/" if o not in allowed]
            return r.choice([{"guess": answer[:-1]}, {"guess": answer + "1"}, {"guess": "a" * length}, {"guess": "9" * length},
                             {"guess": ("1" + off[0] + "1=2" + "0" * length)[:length] if off else "0" * length}, {"guess": 5}, {}, None,
                             {"guess": "1+1=3" + "0" * (length - 5)}, {"guess": ""}]), clock[0]

        played, final = _drive(game, content, choose, 45, drop_view=())
        greens, yellows = game.missed(content, final)
        plays.append({"puzzle": puzzle, "solved": final["solved"], "tries": len(final["guesses"]), "given": final["given"],
                      "hints": [h["key"] for h in final.get("hints", [])], "greens": greens, "yellows": yellows,
                      "reveal": game.reveal(content, final), **played})
    return {"pools": pools, "checks": checks, "scores": scores, "promos": promos, "plays": plays}


def _hive_fits(word: str, letters: set, centre: str, min_len: int) -> bool:
    return len(word) >= min_len and centre in word and set(word) <= letters


def honeycomb_play() -> dict:
    """Honeycomb: the words each hive's letters spell from the real lists (their fitting part comes along, as `content`),
    and whole games on those hives."""
    common, valid = list(hc_words.common()), sorted(hc_words.valid())
    hives, plays, fit_common, fit_valid = [], [], set(), set()
    kinds = [(k, m) for k in ("common", "all") for m in (3, 4, 5)]
    for seed in range(18):
        kind, min_len = kinds[seed % len(kinds)]
        settings = {"answer_list": kind, "min_len": min_len, "target_min": (20, 10, 30)[seed % 3], "target_max": (45, 25, 70)[seed % 3],
                    "time_limit_s": (20, 60, 300)[seed % 3], "show_count": seed % 4 != 3, "reveal": seed % 5 != 4}
        game = HcGame(HcSettings(**settings))
        content = game.generate(seed * 10_007 + 1, None, None)
        letters = {content["center"], *content["outer"]}
        fits = lambda w: _hive_fits(w, letters, content["center"], min_len)
        # the engine's `others`: words of the valid list the letters spell that aren't answers
        others = sorted(w for w in set(valid) | set(common) if fits(w) and w not in content["answers"])
        fit_common |= {w for w in common if set(w) <= letters}
        fit_valid |= {w for w in valid if set(w) <= letters}
        hives.append({"letters": "".join(sorted(letters)), "center": content["center"], "min_len": min_len, "kind": kind,
                      "answers": content["answers"], "pangrams": content["pangrams"], "max_points": content["max_points"]})
        puzzle = {**content, "others": others, "time_limit_s": settings["time_limit_s"], "show_count": settings["show_count"], "reveal": settings["reveal"]}
        r = random.Random(12_000 + seed)
        clock = [0]
        letter_list = sorted(letters)

        def choose(state, n):
            clock[0] += r.randint(300, 6000)
            if r.random() < 0.04:
                clock[0] += r.choice([settings["time_limit_s"] * 1000 - clock[0] + r.randint(-300, 1800), 40000])
            x = r.random()
            todo = [w for w in content["answers"] if w not in state["found"]]
            if x < 0.4 and todo:
                return {"word": r.choice(todo)}, clock[0]
            if x < 0.46 and state["found"]:
                return {"word": r.choice(state["found"])}, clock[0]
            if x < 0.54 and others:
                return {"word": r.choice(others)}, clock[0]
            if x < 0.62:
                return {"word": "".join(r.choice(letter_list) for _ in range(r.randint(min_len, 7))) + content["center"]}, clock[0]
            if x < 0.68 and todo:
                return {"word": "  " + r.choice(todo).upper() + " "}, clock[0]
            if x < 0.74:
                return {"word": "".join(r.choice(letter_list) for _ in range(min_len - 1))}, clock[0]
            if x < 0.8:
                return {"word": "".join(r.choice([c for c in "abcdefghijklmnop" if c not in letters and c != "s"]) for _ in range(5))}, clock[0]
            return r.choice([{"word": 5}, {}, None, {"word": "x" * 31}, {"word": "ab1de"}, {"word": ""}, {"word": "dé"}, {"word": ["a"]}]), clock[0]

        played, final = _drive(game, content, choose, 70, drop_view=("points", "max_points"))
        played = _strip(played, ("points", "total_points", "score"))
        plays.append({"puzzle": puzzle, "found": final["found"], "end": final["end"],
                      "reveal": _strip(game.reveal(content, final), ("points", "max_points")), **played})
    return {"common": sorted(fit_common), "valid": sorted(fit_valid), "hives": hives, "plays": plays}


def letter_cross_play() -> dict:
    """Letter Cross: the crossword's layout and runs on many word sets, the words a base spells, and whole games."""
    allw = list(lc_all_words())
    rng = random.Random(13_000)
    six = [w for w in allw if len(w) == 6]
    sample = sorted(set(rng.sample(allw, 400)) | set(rng.sample(six, 40)))
    bases = [w for w in sample if len(w) == 6][:40]
    spelled = [{"base": b, "words": [w for w in dict.fromkeys(sample_ordered(sample)) if len(w) >= 3 and lc_spells(w, b)]} for b in bases]
    layouts = []
    for base_word in bases[:34]:
        words = [w for w in lc_spelled_by(base_word) if w != base_word]
        for k in range(2):
            rng.shuffle(words)
            chosen = [base_word, *sorted(words, key=len, reverse=True)[: 4 + k * 3 + rng.randint(0, 3)]]
            grid = lc_layout(chosen)
            layouts.append({"words": chosen, "grid": grid, "runs_valid": lc_runs_valid(grid)})
    plays = []
    for seed in range(20):
        r = random.Random(13_500 + seed)
        settings = {"min_words": 2 + seed % 4, "max_words": 4 + seed % 4, "max_side": 8 + seed % 6, "time_limit_s": (30, 60, 180)[seed % 3]}
        game = LcGame(LcSettings(**settings))
        try:
            content = game.generate(seed * 211 + 5, None, None)
        except NoContentError:
            continue
        letters = content["base"]
        clock = [0]

        def choose(state, n):
            clock[0] += r.randint(300, 9000)
            if r.random() < 0.04:
                clock[0] += r.choice([settings["time_limit_s"] * 1000 - clock[0] + r.randint(-300, 1500)])
            x = r.random()
            todo = [s["word"] for i, s in enumerate(content["slots"]) if i not in state["found"]]
            if x < 0.45 and todo:
                return {"word": r.choice(todo)}, clock[0]
            if x < 0.52 and state["found"]:
                return {"word": content["slots"][r.choice(state["found"])]["word"]}, clock[0]
            if x < 0.62 and content["extra"]:
                return {"word": r.choice(content["extra"])}, clock[0]
            if x < 0.68 and state["bonus"]:
                return {"word": r.choice(state["bonus"])}, clock[0]
            if x < 0.76:
                return {"word": "".join(r.sample(letters, r.randint(3, 6)))}, clock[0]
            if x < 0.8:
                return {"word": "  " + r.choice(todo or [letters]).upper() + " "}, clock[0]
            if x < 0.84:
                return {"word": "".join(r.sample(letters, 2))}, clock[0]
            if x < 0.88:
                return {"word": "zzz" + letters}, clock[0]
            if x < 0.9:
                return {"type": "finish"}, clock[0]
            return r.choice([{"word": 5}, {}, None, {"word": "x" * 41}, {"word": "ab1"}, {"word": ""}, {"word": ["a"]}, {"type": "stop"}]), clock[0]

        played, final = _drive(game, content, choose, 60, drop_view=("score",))
        played = _strip(played, ("score",))
        plays.append({"puzzle": {**content, "time_limit_s": settings["time_limit_s"]}, "found": final["found"], "bonus": final["bonus"],
                      "misses": final["misses"], "end": final["end"], "reveal": _strip(game.reveal(content, final), ("score",)), **played})
    return {"sample": sample, "spelled": spelled, "layouts": layouts, "plays": plays}


def sample_ordered(words):
    """The sample's words in the lists' order: 3 letters first, then 4, 5, 6."""
    return [w for n in (3, 4, 5, 6) for w in words if len(w) == n]


def waffle_play() -> dict:
    """Waffle: the fewest swaps and a plan on many scrambles, the tiles' marks, and whole games."""
    swaps, marks = [], []
    rng = random.Random(14_000)
    for n, strength in ((5, "light"), (5, "medium"), (5, "full"), (7, "light")):
        for seed in range(6 if n == 5 else 3):
            r = random.Random(n * 100 + seed)
            puzzle = None
            while puzzle is None:
                puzzle = wf_make_puzzle(r, n, WF_SWAPS[n][strength])
            solution = puzzle["solution"]
            pairs = [(puzzle["start"], solution)]
            for need in (1, 2, 3, 5, 8):  # lighter scrambles of the same grid, by cycles of 2 to 4 tiles
                cur, free = list(solution), list(range(len(solution)))
                left, ok = need, True
                while left > 0 and ok:
                    length = min(left + 1, 2 + int(r.random() * 3))
                    cycle = []
                    for _ in range(200):
                        if len(cycle) >= length:
                            break
                        k = int(r.random() * len(free))
                        p = free[k]
                        if cycle and solution[p] == solution[cycle[-1]]:
                            continue
                        if len(cycle) == length - 1 and solution[p] == solution[cycle[0]]:
                            continue
                        cycle.append(p)
                        free.pop(k)
                    if len(cycle) < length:
                        ok = False
                    else:
                        for i in range(length):
                            cur[cycle[(i + 1) % length]] = solution[cycle[i]]
                        left -= length - 1
                if ok:
                    pairs.append((cur, solution))
            for cur, goal in pairs:
                swaps.append({"cur": cur, "goal": list(goal), "min": wf_min_swaps(cur, goal), "plan": wf_swap_plan(cur, goal)})
            lines = wf_lines_of(n)
            for _ in range(8):
                cur = list(solution)
                for _ in range(rng.randint(0, 12)):
                    i, j = rng.randrange(len(cur)), rng.randrange(len(cur))
                    cur[i], cur[j] = cur[j], cur[i]
                marks.append({"cur": cur, "solution": list(solution), "n": n, "colours": wf_colours(cur, solution, lines)})
    plays = []
    for seed in range(16):
        r = random.Random(14_500 + seed)
        settings = {"size": 5 if seed % 4 else 7, "strength": ("light", "medium", "full")[seed % 3] if seed % 4 else "light",
                    "extra_swaps": (0, 2, 8, 15)[seed % 4], "show_yellow": seed % 3 != 1, "lock_greens": seed % 2 == 0}
        game = WfGame(WfSettings(**settings))
        try:
            content = game.generate(seed * 4001 + 3, None, None)
        except NoContentError:
            continue
        plan = [list(p) for p in content["plan"]]
        clock = [0]

        def choose(state, n):
            clock[0] += r.randint(400, 7000)
            x = r.random()
            cur, goal = state["letters"], content["solution"]
            total = len(cur)
            if x < 0.55 and cur != goal:
                wrong = [i for i in range(total) if cur[i] != goal[i]]
                i = r.choice(wrong)
                js = [j for j in range(total) if cur[j] == goal[i] and cur[j] != goal[j]]
                if js:
                    return {"swap": [i, r.choice(js)]}, clock[0]
            if x < 0.7:
                return {"swap": [r.randrange(total), r.randrange(total)]}, clock[0]
            if x < 0.78:
                same = [(i, j) for i in range(total) for j in range(i + 1, total) if cur[i] == cur[j]]
                if same:
                    return {"swap": list(r.choice(same))}, clock[0]
            if x < 0.84:
                greens = [i for i in range(total) if cur[i] == goal[i]]
                if greens:
                    return {"swap": [r.choice(greens), r.randrange(total)]}, clock[0]
            if x < 0.87:
                return {"type": "give_up"}, clock[0]
            return r.choice([{"swap": [0]}, {"swap": [0, 1, 2]}, {"swap": [0, total]}, {"swap": [-1, 1]}, {"swap": "ab"}, {"swap": [True, 1]},
                             {"swap": [1.0, 2]}, {}, None, {"type": "quit"}]), clock[0]

        played, final = _drive(game, content, choose, 70, drop_view=("score",))
        plays.append({"puzzle": {**content, "extra_swaps": settings["extra_swaps"], "show_yellow": settings["show_yellow"],
                                 "lock_greens": settings["lock_greens"]},
                      "solved": final["solved"], "used": final["used"], "ended_ms": final.get("ended_ms"), "letters": final["letters"],
                      "reveal": game.reveal(content, final), **played})
    return {"swaps": swaps, "marks": marks, "cells": {str(n): wf_cells_of(n) for n in (5, 7)},
            "lines": {str(n): wf_lines_of(n) for n in (5, 7)}, "plays": plays}


def word_search_play() -> dict:
    """Word Search+: the lines between two cells, and whole games on grids made from La Promo's themes."""
    rng = random.Random(15_000)
    lines = []
    for _ in range(300):
        n = rng.randint(7, 12)
        a, b = rng.randrange(n * n), rng.randrange(n * n)
        if rng.random() < 0.4:  # often a real line
            r, c = divmod(a, n)
            dr, dc = rng.choice([(0, 1), (1, 0), (1, 1), (-1, 1), (0, -1), (-1, 0), (-1, -1), (1, -1)])
            k = rng.randint(0, n - 1)
            r2, c2 = r + dr * k, c + dc * k
            if 0 <= r2 < n and 0 <= c2 < n:
                b = r2 * n + c2
        lines.append({"n": n, "a": a, "b": b, "cells": ws_line_cells(n, a, b)})
    plays = []
    for seed in range(20):
        r = random.Random(15_500 + seed)
        settings = {"size": 7 + seed % 6, "count": 4 + seed % 9, "dirs": ("straight", "diagonal", "all")[seed % 3], "bonus_words": seed % 4,
                    "theme_fill": seed % 2 == 0, "hide_list": seed % 3 == 1, "time_limit_s": (10, 60, 240)[seed % 3]}
        game = WsGame(WsSettings(**settings))
        try:
            content = game.generate(seed * 6007 + 11, None, None)
        except NoContentError:
            continue
        placed, n = content["placed"], content["size"]
        clock = [0]

        def choose(state, k):
            clock[0] += r.randint(300, 9000)
            if r.random() < 0.04:
                clock[0] += r.choice([settings["time_limit_s"] * 1000 - clock[0] + r.randint(-300, 1800), 50000])
            x = r.random()
            todo = [p for p in placed if p["word"] not in {f["word"] for f in state["found"]}]
            if x < 0.45 and todo:
                p = r.choice(todo)
                a, b = (p["a"], p["b"]) if r.random() < 0.6 else (p["b"], p["a"])
                return {"a": a, "b": b}, clock[0]
            if x < 0.52 and state["found"]:
                f = r.choice(state["found"])
                return {"a": f["a"], "b": f["b"]}, clock[0]
            if x < 0.75:
                return {"a": r.randrange(n * n), "b": r.randrange(n * n)}, clock[0]
            if x < 0.82:
                a = r.randrange(n * n)
                return {"a": a, "b": a}, clock[0]
            return r.choice([{"a": 0}, {}, None, {"a": -1, "b": 2}, {"a": n * n, "b": 0}, {"a": "0", "b": 1}, {"a": True, "b": 1}, {"a": 0.0, "b": 1}]), clock[0]

        played, final = _drive(game, content, choose, 80, drop_view=("score",))
        played = _strip(played, ("score",))
        plays.append({"puzzle": {**content, "time_limit_s": settings["time_limit_s"]},
                      "found": [{k: f[k] for k in ("word", "bonus", "ms")} for f in final["found"]], "done_ms": final["done_ms"], "end": final["end"],
                      "reveal": game.reveal(content, final), **played})
    return {"lines": lines, "plays": plays}



# ---------------------------------------------------------------- batch 3: speed and memory games


def _clock_near(limit_ms: int, rng: random.Random, extra=()) -> int:
    """A clock at, just before or just after the end of the game's time, and its 1.5 s of grace."""
    return limit_ms + rng.choice([-1, 0, 1, 1499, 1500, 1501, 1502, *extra])


def _hints_watch(game, content, log):
    """Wraps `choose` so each step also records what `hints.kinds` says of the hints at its clock: which are
    available and why not."""
    def wrap(choose):
        def watched(state, n):
            out = choose(state, n)
            log.append([{"key": k.key, "state": k.state, "why": k.why} for k in hint_rules.kinds(game, content, state, out[1])])
            return out
        return watched
    return wrap


def _attach(played, key, values, wrap=lambda v: v):
    """Each step's own record, beside the move it came with (`_drive` keeps one step for each of `choose`'s calls)."""
    for rec, value in zip(played["steps"], values):
        rec[key] = wrap(value)


_AR_SIGS: dict = {}


def _ar_anagrams(n: int, word: str) -> list:
    """The words of La Promo's list that spell with the word's letters, besides the word."""
    if n not in _AR_SIGS:
        index: dict = {}
        for w in sorted(ar_valid(n)):
            index.setdefault("".join(sorted(w)), []).append(w)
        _AR_SIGS[n] = index
    return [w for w in _AR_SIGS[n].get("".join(sorted(word)), []) if w != word]


def anagram_rush_play() -> dict:
    """Anagram Rush: whole runs through Python's own `move` on decks made from La Promo's word lists (right, wrong and
    skipped words, hints, answers around the clock and its grace), and a small bank to make decks from."""
    cases = []
    for seed in range(20):
        rng = random.Random(21000 + seed)
        lo = 4 + seed % 4
        hi = min(8, lo + seed % 3)
        lengths = (hi, lo) if seed % 7 == 3 else (lo, hi)
        s = ArSettings(time_limit_s=(30, 60, 90, 300)[seed % 4], min_len=lengths[0], max_len=lengths[1],
                       increasing=seed % 3 == 1, skip_s=(0, 3, 10, 15)[seed % 4])
        game = ArGame(s)
        content = game.generate(seed * 77 + 5, None, None)
        puzzle = {**content, "time_limit_s": s.time_limit_s, "min_len": s.min_len, "max_len": s.max_len,
                  "increasing": s.increasing, "skip_s": s.skip_s,
                  "decks": {k: [{**e, "anagrams": _ar_anagrams(int(k), e["word"])} for e in deck]
                            for k, deck in content["decks"].items()}}
        limit, clock, watched = s.time_limit_s * 1000, [0], []

        def choose(state, n):
            clock[0] += rng.randint(300, 3000)
            if rng.random() < 0.025:
                clock[0] = max(clock[0], _clock_near(limit, rng, (-s.skip_s * 1000 - 1, -s.skip_s * 1000)))
            at = state["at"]
            size, pos = state["word"]
            word = content["decks"][str(size)][pos]["word"]
            near = _ar_anagrams(size, word)
            r = rng.random()
            if r < 0.4:
                guess = rng.choice([word, *near])
                return {"index": at, "guess": rng.choice([guess, f" {guess.upper()} ", guess.title()])}, clock[0]
            if r < 0.5:
                return {"index": at, "skip": True}, clock[0]
            if r < 0.62:  # letters that spell no word
                tiles = list(word)
                for _ in range(30):
                    rng.shuffle(tiles)
                    if "".join(tiles) not in ar_valid(size):
                        break
                return {"index": at, "guess": "".join(tiles)}, clock[0]
            if r < 0.7:
                return {"index": at, "guess": rng.choice("abcdefghijklmnopqrstuvwxyz") + word[1:]}, clock[0]
            if r < 0.76:
                return {"index": at, "guess": rng.choice(["", "abc", word + "s", word[:-1], "12345", word[:-1] + "1", None, 7, ["x"]])}, clock[0]
            if r < 0.82:
                return {"index": at + rng.choice([-1, 1, 3]), "guess": word}, clock[0]
            if r < 0.86:
                return rng.choice([{}, None, {"index": "0"}, {"index": True, "guess": word}, {"index": -1}, {"guess": word},
                                   {"index": at, "skip": 1}]), clock[0]
            return {"__hint": "first_letter", **rng.choice([{}, {"index": at}, {"index": at + 1}, {"index": None}])}, clock[0]

        played, final = _drive(game, content, _hints_watch(game, content, watched)(choose), 170, drop_view=("target_letters",))
        _attach(played, "hints_now", watched, lambda kinds: {"max": s.hints_max, "kinds": kinds})
        cases.append({"puzzle": puzzle, "solved": final["solved"], "letters": final["letters"], "log": final["log"],
                      "hints": len(final.get("hints", [])), "reveal": game.reveal(content, final), **played})
    heads = {n: list(ar_answers(n)[:150]) for n in range(4, 9)}
    bank = {"answers": {str(n): words for n, words in heads.items()},
            "valid": {str(n): sorted(set(words) | {a for w in words for a in _ar_anagrams(n, w)} | set(sorted(ar_valid(n))[::40]))
                      for n, words in heads.items()}}
    return {"plays": cases, "bank": bank}


def bac_sprint_play() -> dict:
    """Bac Sprint: whole sprints through Python's own `move` on questions made from La Promo's generators, and La Promo's
    banks for the engine's own questions."""
    cases = []
    on = [(1, 0, 0, 0), (1, 1, 1, 0), (0, 1, 0, 0), (0, 0, 1, 0), (0, 0, 0, 1), (1, 1, 1, 1), (0, 0, 0, 0)]
    for seed in range(22):
        rng = random.Random(22000 + seed)
        m, sc, g, v = on[seed % 7]
        s = BacSettings(math=bool(m), science=bool(sc), geo=bool(g), vocab=bool(v), level=("easy", "medium", "hard")[seed % 3],
                        choices=2 + seed % 4, time_limit_s=(30, 45, 60, 90)[seed % 4])
        game = BacGame(s)
        content = game.generate(seed * 61 + 4, None, None)
        count, limit, clock, bot = len(content["questions"]), s.time_limit_s * 1000, [0], seed % 5 == 4

        def choose(state, n):
            clock[0] += rng.randint(20, 250) if bot else rng.randint(300, 3000)
            if rng.random() < 0.02:
                clock[0] = max(clock[0], _clock_near(limit, rng, (5000,)))
            at = state["at"]
            q = content["questions"][min(at, count - 1)]
            r = rng.random() * (0.3 if bot else 1)
            if r < 0.5:
                return {"index": at, "choice": q["answer"]}, clock[0]
            if r < 0.78:
                return {"index": at, "choice": rng.choice([k for k in range(len(q["options"])) if k != q["answer"]])}, clock[0]
            if r < 0.85:
                return {"index": at + rng.choice([-1, 1, 4]), "choice": 0}, clock[0]
            if r < 0.92:
                return {"index": at, "choice": rng.choice([-1, len(q["options"]), "1", True, None, 1.5])}, clock[0]
            return rng.choice([{}, None, {"index": "0", "choice": 0}, {"choice": 0}, {"index": -1}]), clock[0]

        played, final = _drive(game, content, choose, 110, drop_view=("score",))
        played = _strip(played, ("points", "score"))
        cases.append({"puzzle": {**content, "time_limit_s": s.time_limit_s}, "log": final["log"],
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": game.fast_play(final)},
                      "reveal": game.reveal(content, final), **played})
    copies = []
    for seed in range(8):  # a player's own copy: the options in an order of their own, the right one following
        s = BacSettings(math=seed % 2 == 0, science=True, geo=seed % 3 == 0, choices=2 + seed % 4, time_limit_s=30)
        game = BacGame(s)
        content = game.generate(seed * 83 + 9, None, None)
        copies.append({"puzzle": {**content, "time_limit_s": 30}, "copy": {**game.play_copy(content, random.Random(seed)), "time_limit_s": 30}})
    banks = {**bac_data(), "countries": [{k: c[k] for k in ("name", "capital", "continent", "mena", "quiz")} for c in world_countries()]}
    return {"plays": cases, "banks": banks, "copies": copies}


class _Day:
    """What a day's building reads from the engine's context: its date, the Promo words and the earlier days."""

    def __init__(self, day, bank=None):
        self.game_date, self._bank = day, bank or {"words": [], "events": []}

    def promo_words(self):
        return self._bank

    def other_days(self, key, first, last):
        return {}


def _ml_puzzle(content: dict, s: MlSettings) -> dict:
    """A day's content with the numbers the engine's puzzle holds beside it."""
    return {**content, "time_limit_s": s.time_limit_s, "lives": s.lives, "after_wrong": s.after_wrong, "hide_mode": s.hide_mode,
            "levels": [{**lv, "look_ms": s.look_ms(lv["tiles"]) if s.hide_mode == "timer" else None} for lv in content["levels"]]}


def chimp_test_play() -> dict:
    """Memory Lane: whole games through Python's own `move` (batches of taps, `next`, hints) on days built with numbers,
    countdowns and Promo words, with the clock around its end and its grace; some played by a bot (taps too quick for a
    person: `timing`); what `hints.kinds` says at each step; and days checked against the words as they are now."""
    cases = []
    for seed in range(25):
        rng = random.Random(23000 + seed)
        bot = seed % 5 == 4
        settings = dict(time_limit_s=(30, 90, 180, 900)[seed % 4], start_tiles=3 + seed % 4, max_tiles=(6, 9, 12, 15)[seed % 4],
                        lives=2 + seed % 4, after_wrong=("same", "back")[seed % 2], grid_cols=4 + seed % 4, grid_rows=4 + seed % 5,
                        hide_mode=("tap", "timer")[seed // 2 % 2], look_s_per_tile=(0.2, 0.6, 1.0, 2.5)[seed % 4],
                        tile_mode=("num", "word", "down")[seed % 3], tile_mode_days=("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"),
                        end_message=("count", "word", "none")[seed % 3])
        if bot:
            settings.update(time_limit_s=180, start_tiles=5, max_tiles=9, lives=3, grid_cols=5, grid_rows=7, hide_mode="tap")
        s = MlSettings(**settings)
        words = []
        for size in range(3, 16):
            for k in range(1 + seed % 2):
                text = "".join(rng.choice("ABCDEFGHI") for _ in range(size))  # a small alphabet: letters repeat
                words.append({"word": text, "meaning": rng.choice([f"means {text}", "", None])})
        bank = {"words": words, "events": [{"name": "Derby", "day": "2026-12-19", "message": "{days} days to the derby"},
                                           {"name": "Exams", "day": "2027-01-10", "message": "Exams in {days} days {x}"}]}
        game = MlGame(s)
        content = game.generate(seed * 53 + 7, None, _Day(date(2026, 12, 14 + seed % 7), bank))
        limit, clock, watched = s.time_limit_s * 1000, [0], []
        puzzle = _ml_puzzle(content, s)

        def choose(state, n):
            clock[0] += rng.randint(200, 3000)
            if not bot and rng.random() < 0.03:
                clock[0] = max(clock[0], _clock_near(limit, rng))
            at, between = {"level": state["level"], "layout": state["layout"]}, state["between"]
            if between is not None and bot:
                clock[0] += rng.randint(50, 300)
                return {"type": "next"}, clock[0]
            if between is not None:
                r = rng.random()
                if r < 0.75:
                    clock[0] += rng.choice([0, 500, 4000, 9999, 10000, 10001, 15000, 40000])
                    return {"type": "next"}, clock[0]
                if r < 0.9:
                    return {"type": "taps", **at, "taps": [0]}, clock[0]
                return rng.choice([{"type": "next", "x": 1}, {}, None, {"type": "go"}]), clock[0]
            lv = content["levels"][state["level"]]
            cells = lv["layouts"][state["layout"] % len(lv["layouts"])]
            labels = ml_labels(content["mode"], lv["tiles"], lv.get("word"))
            taken = list(state["taken"])
            total, space = lv["tiles"], content["cols"] * content["rows"]

            def rights(count, first_empty):
                """`count` right taps from here, as cells (an empty cell first when none was tapped yet)."""
                mine, out = list(taken), []
                if first_empty and not mine:
                    out += [c for c in rng.sample(range(space), 3) if c not in cells][:2]
                for _ in range(count):
                    if len(mine) >= total:
                        break
                    options = [i for i in range(total) if i not in mine and labels[i] == labels[len(mine)]]
                    pick = rng.choice(options)
                    mine.append(pick)
                    out.append(cells[pick])
                    if mine and rng.random() < 0.1:
                        out.append(cells[mine[0]])  # a tile tapped again: ignored
                return out, mine

            if bot:  # the first tap soon after the layout was served, the rest a few at a time within milliseconds
                if not taken:
                    clock[0] = state["shown_ms"] + rng.randint(50, 250)
                    out, _ = rights(1, False)
                else:
                    clock[0] += rng.randint(100, 300)
                    out, _ = rights(total, False)
                return {"type": "taps", **at, "taps": out}, clock[0]
            r = rng.random()
            if r < 0.55:
                out, _ = rights(rng.randint(1, total), True)
                return {"type": "taps", **at, "taps": out}, clock[0]
            if r < 0.62:
                out, mine = rights(rng.randint(0, total - 1), True)
                wrong = [c for i, c in enumerate(cells) if i not in mine and labels[i] != labels[len(mine)]]
                empty = [c for c in range(space) if c not in cells]
                bad = rng.choice(wrong + (empty if mine else []) or empty)
                return {"type": "taps", **at, "taps": out + [bad, *cells[:2]]}, clock[0]
            if r < 0.66:
                out, _ = rights(total, False)
                return {"type": "taps", **at, "taps": out + [0, 1]}, clock[0]
            if r < 0.72:
                return {"type": "taps", "level": state["level"] + rng.choice([-1, 1]), "layout": state["layout"], "taps": [0]}, clock[0]
            if r < 0.78:
                return {"type": "taps", "level": state["level"], "layout": state["layout"] + rng.choice([-1, 1, 2]), "taps": [0]}, clock[0]
            if r < 0.84:
                return rng.choice([{"type": "taps", **at, "taps": "0"}, {"type": "taps", **at, "taps": [space]}, {"type": "taps", **at, "taps": [-1]},
                                   {"type": "taps", **at, "taps": [True]}, {"type": "taps", **at, "taps": [0] * 201}, {"type": "taps", **at},
                                   {"type": "taps", "level": "0", "layout": 0, "taps": []}, {"type": "taps", **at, "taps": []}]), clock[0]
            if r < 0.94:
                look = s.look_ms(lv["tiles"]) if s.hide_mode == "timer" else 0
                when = clock[0] + rng.choice([0, 0, look, -look - 1])  # before and after the look (a hint comes with the clock)
                request = rng.choice([{}, {}, at, {"level": state["level"] + 1, "layout": state["layout"]}, {"level": state["level"]}])
                return {"__hint": rng.choice(["peek", "next_tile"]), **request}, max(0, when)
            return rng.choice([{"type": "next"}, {"type": "go"}, {}, None]), clock[0]

        played, final = _drive(game, content, _hints_watch(game, content, watched)(choose), 260, drop_view=("score",))
        _attach(played, "hints_now", watched, lambda kinds: {"max": s.hints_max, "kinds": kinds})
        cases.append({"puzzle": puzzle, "end": final["end"], "cleared": final["cleared"], "lives_lost": final["lives_lost"],
                      "wrong_taps": final["wrong_taps"], "log": final["log"], "hints": len(final.get("hints", [])),
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": game.fast_play(final)},
                      "reveal": game.reveal(content, final), **played})
    issues = []
    for seed in range(30):  # a day against the words as they are now: a word gone or added, a meaning or the end changed
        rng = random.Random(23500 + seed)
        s = MlSettings(time_limit_s=90, start_tiles=3 + seed % 3, max_tiles=6 + seed % 5, tile_mode="word", tile_mode_days=("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"),
                       end_message=("count", "word", "none")[seed % 3])
        words = [{"word": "".join(rng.choice("ABCDEFGHIJ") for _ in range(size)), "meaning": rng.choice(["a meaning", "", None])}
                 for size in range(3, 12) if rng.random() < 0.7 for _ in range(1 + seed % 2)]
        events = [{"name": "Derby", "day": "2026-12-19", "message": "{days} days to the derby"}]
        day, game = date(2026, 12, 14 + seed % 5), MlGame(s)
        content = game.generate(seed * 19 + 3, None, _Day(day, {"words": words, "events": events}))
        now = [{**w, "meaning": rng.choice([w["meaning"], "changed", None])} for w in words if rng.random() < 0.85]
        now += [{"word": "".join(rng.choice("ABCDEFGHIJ") for _ in range(size)), "meaning": "new"} for size in range(3, 12) if rng.random() < 0.15]
        if rng.random() < 0.3:
            events = [{"name": "Derby", "day": "2026-12-20", "message": "{days} days to the derby"}]
        bank = {"words": now, "events": events}
        issues.append({"puzzle": _ml_puzzle(content, s), "content": {"words": now, "end": game._end(bank, day, content["mode"])},
                       "issues": [{"code": i.code, "level": i.level, "message": i.message, "field": i.field}
                                  for i in game.content_issues(content, _Day(day, bank))]})
    return {"plays": cases, "issues": issues}


def color_clash_play() -> list[dict]:
    """Color Clash: whole games through Python's own `move` (answers, time-outs, wrong answers that cost time, the
    speed-up's card times, `ready`) with the clock around each card's time, the game's end and its grace."""
    cases = []
    for seed in range(13):
        rng = random.Random(24000 + seed)
        bot = seed % 5 == 3  # answers too quick for a person to read and tap (`timing`)
        s = CcSettings(time_limit_s=(30, 45, 60)[seed % 3], colors=3 + seed % 4, rule=("ink", "word", "switch")[seed % 3],
                       buttons=("swatch", "names", "tricky")[seed // 3 % 3], congruent=(0, 25, 80)[seed % 3],
                       speed_up="off" if bot else ("off", "gentle", "steep")[seed // 2 % 3], shuffle_buttons=seed % 2 == 0,
                       penalty=("none", "time", "points", "both")[seed % 4])
        game = CcGame(s)
        content = game.generate(seed * 43 + 6, None, None)
        cards, limit, clock = content["cards"], s.time_limit_s * 1000, [0]
        puzzle = {**content, "time_limit_s": s.time_limit_s, "colors": s.colors, "rule": s.rule, "buttons": s.buttons,
                  "speed_up": s.speed_up, "penalty": s.penalty}

        def choose(state, n):
            clock[0] += rng.randint(80, 240) if bot else rng.randint(150, 900)
            at = state["at"]
            card_limit = s.card_limit_ms(at)
            if card_limit is not None and rng.random() < 0.2:
                clock[0] = state["last_ms"] + card_limit + rng.choice([-1, 0, 1, 1499, 1500, 1501, 2500])
            if not bot and rng.random() < 0.03:
                clock[0] = max(clock[0], _clock_near(limit - state["penalty_ms"], rng))
            card = cards[min(at, len(cards) - 1)]
            r = rng.random() * (0.5 if bot else 1)
            if r < 0.55:
                return {"index": at, "answer": cc_answer(card)}, clock[0]
            if r < 0.7:
                return {"index": at, "answer": rng.choice([c for c in range(s.colors) if c != cc_answer(card)])}, clock[0]
            if r < 0.78:
                return {"index": at, "answer": None}, clock[0]
            if r < 0.84:
                return {"index": at, "action": "ready"}, clock[0]
            if r < 0.89:
                return {"index": at + rng.choice([-1, 1, 7]), "answer": 0}, clock[0]
            if r < 0.95:
                return {"index": at, "answer": rng.choice([-1, s.colors, "1", True, 1.5, [0]])}, clock[0]
            return rng.choice([{}, None, {"index": "0", "answer": 0}, {"answer": 0}, {"index": -1}]), clock[0]

        played, final = _drive(game, content, choose, 100)
        cases.append({"puzzle": puzzle, "end": final["end"], "log": final["log"], "timeouts": final["timeouts"],
                      "best_streak": final["best_streak"], "penalty_ms": final["penalty_ms"],
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": game.fast_play(final)},
                      "reveal": game.reveal(content, final), **played})
    return cases


def go_no_go_play() -> list[dict]:
    """Go / No-Go: whole games through Python's own `move`: taps (on the circle, on another shape, beside them, with and
    without the phone's reaction), holds, early taps and restarts, with the clock around the wait, the shape's time
    and its grace."""
    cases = []
    for seed in range(24):
        rng = random.Random(25000 + seed)
        bot = seed % 5 == 4 and seed > 4  # taps quicker than a person reacts (`timing`)
        s = GngSettings(time_limit_s=(30, 90, 150, 300)[seed % 4], trials=(10, 20, 30, 60)[seed % 4], nogo_share=(10, 30, 60)[seed % 3],
                        min_delay=(300, 600, 2000)[seed % 3], max_delay=(800, 2000, 4000)[seed // 3 % 3],
                        display_ms=(300, 700, 1500)[seed // 2 % 3], decoys=("easy", "shapes", "tricky")[seed % 3],
                        random_pos=seed % 2 == 0, double_share=(0, 40, 80)[seed // 3 % 3])
        game = GngGame(s)
        content = game.generate(seed * 47 + 8, None, None)
        trials, limit, clock = content["trials"], s.time_limit_s * 1000, [0]
        puzzle = {**content, "time_limit_s": s.time_limit_s, "display_ms": s.display_ms, "decoys": s.decoys, "random_pos": s.random_pos}

        def choose(state, n):
            clock[0] += rng.randint(100, 900)
            if not bot and rng.random() < 0.03:
                clock[0] = max(clock[0], _clock_near(limit, rng))
            at = state["at"]
            trial = trials[min(at, len(trials) - 1)]
            served = state["served_at"]
            r = rng.random()
            if bot:
                if served is None:
                    return {"index": at, "action": "ready"}, clock[0]
                shows = served + state["lead_ms"] + trial["delay"]
                if trial["go"]:
                    clock[0] = shows + rng.randint(100, 140)
                    target = [k for k, sh in enumerate(trial["shapes"]) if sh["shape"] == "circle" and sh["color"] == "green"][0]
                    return {"index": at, "action": "tap", "target": target}, clock[0]
                clock[0] = shows + s.display_ms + rng.randint(0, 100)
                return {"index": at, "action": "hold"}, clock[0]
            if served is None:
                if r < 0.9:
                    return {"index": at, "action": "ready"}, clock[0]
                return {"index": at, "action": rng.choice(["tap", "hold", "early"])}, clock[0]
            shows = served + state["lead_ms"] + trial["delay"]
            if r < 0.5:  # a tap
                clock[0] = shows + rng.choice([-400, -1, 0, 50, 99, 100, 101, 250, 600, s.display_ms - 1, s.display_ms, s.display_ms + 1499,
                                               s.display_ms + 1500, s.display_ms + 1501, 4000])
                move = {"index": at, "action": "tap"}
                n_shapes = len(trial["shapes"])
                kind = rng.random()
                goes = [k for k, sh in enumerate(trial["shapes"]) if sh["shape"] == "circle" and sh["color"] == "green"]
                if kind < 0.5 and goes:
                    move["target"] = goes[0]
                elif kind < 0.7:
                    move["target"] = rng.choice([k for k in range(n_shapes) if k not in goes] or [None])
                elif kind < 0.8:
                    move["target"] = None
                elif kind < 0.9:
                    move["target"] = rng.choice([-1, n_shapes, "0", True, 1.5])
                if rng.random() < 0.6:
                    move["rt"] = rng.choice([150, 250, 99, 100, 5000, clock[0] - shows, clock[0] - shows + 1, True, 1.5, None, "200"])
                return move, clock[0]
            if r < 0.7:  # a hold
                clock[0] = shows + s.display_ms + rng.choice([-300, -51, -50, -49, 0, 200, 2000])
                return {"index": at, "action": "hold"}, clock[0]
            if r < 0.78:
                return {"index": at, "action": "early"}, clock[0]
            if r < 0.88:
                clock[0] = shows + rng.choice([-500, 0, 300])
                return {"index": at, "action": "ready"}, clock[0]
            if r < 0.93:
                return {"index": at + rng.choice([-1, 1]), "action": "tap"}, clock[0]
            return rng.choice([{}, None, {"index": at}, {"index": at, "action": "jump"}, {"index": "0", "action": "tap"},
                               {"index": True, "action": "ready"}, {"action": "ready"}]), clock[0]

        played, final = _drive(game, content, choose, 150, drop_view=("penalty",))
        reveal = game.reveal(content, final)
        reveal.pop("points")
        cases.append({"puzzle": puzzle, "end": final["end"], "log": final["log"], "reveal": reveal, **played,
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": game.fast_play(final)},
                      "tallies": {k: final[k] for k in ("hits", "misses", "stops", "commissions", "early")}})
    return cases


def keep_track_play() -> list[dict]:
    """Keep Track: whole games through Python's own `move` (rounds' picks right, partly wrong and refused), the round's
    wait taken off the clock and the clock around the game's end; each step also says how much of the wait had gone by."""
    cases = []
    for seed in range(24):
        rng = random.Random(26000 + seed)
        rows = tuple(KtRow(balls=b, targets=t, speed=v, seconds=sec)
                     for b, t, v, sec in [(3 + (seed + k * 3) % 9, 1 + (seed + k) % 2, 20 + 30 * ((seed + k) % 8), 2 + 0.5 * ((seed + k) % 6))
                                          for k in range(1 + seed % 5)])
        s = KtSettings(time_limit_s=(30, 60, 90, 300)[seed % 4], look_s=(1, 2, 3.5, 5)[seed % 4], rounds=rows)
        game = KtGame(s)
        content = game.generate(seed * 29 + 3, None, None)
        limit, waits = s.time_limit_s * 1000, []
        puzzle = {**content, "time_limit_s": s.time_limit_s}

        def choose(state, n):
            index = min(state["round"], len(content["rounds"]) - 1)
            rnd, wait, shown = content["rounds"][index], kt_wait(content, index), state["shown_ms"]
            balls = len(rnd["paths"])
            r = rng.random()
            if r < 0.15:  # before the round's wait is over
                ms = shown + rng.randint(0, wait)
            elif r < 0.25:
                ms = max(shown, _clock_near(limit, rng)) + wait
            else:
                ms = shown + wait + rng.choice([0, 400, 2000, 8000, 30000])
            waits.append(game.waiting_ms(content, state, ms))
            at = state["round"]
            q = rng.random()
            others = [b for b in range(balls) if b not in rnd["targets"]]
            if q < 0.5:
                picks = list(rnd["targets"])
                rng.shuffle(picks)
                return {"round": at, "picks": picks}, ms
            if q < 0.7:
                return {"round": at, "picks": rng.sample(range(balls), len(rnd["targets"]))}, ms
            if q < 0.76:
                return {"round": at + rng.choice([-1, 1]), "picks": list(rnd["targets"])}, ms
            if q < 0.84:
                return {"round": at, "picks": rng.sample(range(balls), rng.choice([0, len(rnd["targets"]) + 1]) if balls > len(rnd["targets"]) else 0)}, ms
            if q < 0.9:
                return {"round": at, "picks": [rnd["targets"][0]] * len(rnd["targets"])}, ms
            return rng.choice([{}, None, {"round": "0", "picks": []}, {"round": at, "picks": "x"}, {"round": at, "picks": [balls] * len(rnd["targets"])},
                               {"round": at, "picks": [-1] * len(rnd["targets"])}, {"round": at, "picks": [True] * len(rnd["targets"])},
                               {"round": at}]), ms

        played, final = _drive(game, content, choose, 40, drop_view=("score", "points_round"))
        played = _strip(played, ("points", "score"))
        for rec, waiting in zip(played["steps"], waits):
            rec["waits"] = waiting
        cases.append({"puzzle": puzzle, "end": final["end"],
                      "results": [{k: r[k] for k in ("picks", "hits", "ms")} for r in final["results"]],
                      "reveal": _strip(game.reveal(content, final), ("points",)), **played})
    return cases


def math_sprint_play() -> dict:
    """Math Sprint: whole rounds through Python's own `move` (right, wrong, skipped and empty answers in every form
    the server reads, retries) on rounds made from La Promo's steps, with the class tracks, and the clock around the
    end of the round."""
    cases = []
    for seed in range(20):
        rng = random.Random(27000 + seed)
        bot = seed % 5 == 4  # answers quicker than a person reads a sum (`timing`)
        count = (5, 12, 25, 40)[seed % 4]
        steps, start = [], 0
        for k in range(1 + seed % 3):
            last = count if k == seed % 3 else start + max(1, (count - start) // (seed % 3 + 1 - k))
            ops = rng.sample(["+", "−", "×", "÷"], rng.randint(1, 4))
            lo = rng.randint(0, 30)
            steps.append(MsStep(to=last, ops=tuple(ops), lo=lo, hi=lo + rng.randint(1, 80), mul=rng.randint(2, 20),
                                fast_window_s=rng.choice([1, 2.5, 3, 4, 10])))
            start = last
        s = MsSettings(time_limit_s=(30, 60, 120, 900)[seed % 4], question_count=count, after_wrong=("next", "retry")[seed % 2],
                       allow_skip=seed % 3 != 2, steps=tuple(steps), tracks_split=seed % 5 == 4)
        game = MsGame(s)
        content = game.generate(seed * 37 + 1, None, None)
        questions = content["questions"] if "questions" in content else content["tracks"]["GS"]
        limit, clock = s.time_limit_s * 1000, [0]
        puzzle = {**content, "time_limit_s": s.time_limit_s, "after_wrong": s.after_wrong, "allow_skip": s.allow_skip}

        def choose(state, n):
            clock[0] += rng.randint(50, 280) if bot else rng.randint(300, 12000 if rng.random() < 0.2 else 4000)
            if not bot and rng.random() < 0.03:
                clock[0] = max(clock[0], _clock_near(limit, rng))
            at = state["at"]
            q = questions[min(at, len(questions) - 1)]
            right = q["answer"]
            wrong = right + rng.choice([-7, -1, 1, 3, 100])
            r = rng.random() * (0.15 if bot else 1)
            if r < (0.2 if s.after_wrong == "retry" else 0.4):
                return {"index": at, "answer": rng.choice([right, str(right), f" {right} ", float(right)])}, clock[0]
            if r < 0.7:
                return {"index": at, "answer": rng.choice([wrong, str(wrong), float(wrong)])}, clock[0]
            if r < 0.78:
                return {"index": at, "skip": True}, clock[0]
            if r < 0.84:
                return {"index": at, "answer": rng.choice(["", "   ", None])}, clock[0]
            if r < 0.9:
                return {"index": at, "answer": rng.choice(["abc", "1.5", "+5", "1234567890123", "-", "--1", 10**12, 10**15, 1e15, True, [], {}, 2.5, "١٢"])}, clock[0]
            if r < 0.95:
                return {"index": at + rng.choice([-1, 1, 5]), "answer": right}, clock[0]
            return rng.choice([{}, None, {"index": "0", "answer": 1}, {"answer": 1}, {"index": -1}, {"index": at, "skip": "yes"}]), clock[0]

        played, final = _drive(game, content, choose, 170, drop_view=("score", "bonus"))
        played = _strip(played, ("points", "bonus", "score"))
        left = game.seconds_left(final["end_ms"], len(questions)) if final["at"] >= len(questions) and final.get("end_ms") is not None else None
        cases.append({"puzzle": puzzle, "track": final["track"], "end_ms": final["end_ms"], "seconds_left": left,
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": game.fast_play(final)},
                      "answers": [{k: e[k] for k in ("index", "given", "result", "ms")} for e in final["log"]],
                      "reveal": game.reveal(content, final), **played})
    issues = []
    for seed in range(14):  # a round that makes some question twice: a step too small for its questions
        count = (5, 8, 12, 20)[seed % 4]
        step = MsStep(to=count, ops=(("+",), ("+", "−"), ("×",), ("÷",))[seed % 4], lo=1 + seed % 3, hi=(1 + seed % 3) + (seed % 5) * 6, mul=2 + seed % 2 * 8,
                      fast_window_s=3)
        s = MsSettings(question_count=count, steps=(step,), tracks_split=seed % 3 == 2)
        game = MsGame(s)
        content = game.generate(seed * 23 + 5, None, None)
        issues.append({"puzzle": {**content, "time_limit_s": s.time_limit_s, "after_wrong": s.after_wrong, "allow_skip": s.allow_skip},
                       "issues": [{"code": i.code, "level": i.level, "message": i.message, "field": i.field} for i in game.content_issues(content, None)]})
    return {"plays": cases, "issues": issues}


def n_back_play() -> list[dict]:
    """N-Back: whole games through Python's own `move` (presses right and wrong on each channel, `ready`) with the clock
    around the end of each stimulus's interval and the game's end."""
    cases = []
    for seed in range(18):
        rng = random.Random(28000 + seed)
        s = NbSettings(time_limit_s=(30, 90, 300)[seed % 3], n=1 + seed % 4, trials=(10, 20, 40)[seed // 2 % 3],
                       interval=(1500, 2500, 4000)[seed % 3], show_ms=(300, 800, 1500)[seed // 3 % 3],
                       stimuli=("position", "letter", "dual")[seed % 3], match_share=(15, 30, 50)[seed // 2 % 3],
                       lures=seed % 2 == 0, feedback=seed % 3 != 1)
        game = NbGame(s)
        content = game.generate(seed * 59 + 2, None, None)
        limit, clock = s.time_limit_s * 1000, [0]
        puzzle = {**content, "n": s.n, "trials": s.trials, "interval": s.interval, "show_ms": s.shown_ms(), "stimuli": s.stimuli,
                  "feedback": s.feedback, "time_limit_s": s.time_limit_s}

        def choose(state, n):
            clock[0] += rng.randint(50, 600)
            if rng.random() < 0.03:
                clock[0] = max(clock[0], _clock_near(limit, rng))
            at, served = state["at"], state["served_at"]
            r = rng.random()
            if served is None:
                if r < 0.85:
                    return {"index": at, "action": "ready"}, clock[0]
                return {"index": at, "pos": True, "let": False}, clock[0]
            if r < 0.72:
                clock[0] = served + state["lead_ms"] + s.interval + rng.choice([-300, -51, -50, -49, 0, 200, 1500])
                return {"index": at, "pos": rng.random() < 0.4, "let": rng.random() < 0.4}, clock[0]
            if r < 0.78:
                clock[0] = served + state["lead_ms"] + s.interval
                return {"index": at, **rng.choice([{}, {"pos": True}, {"let": True}])}, clock[0]
            if r < 0.84:
                return {"index": at, "action": "ready"}, clock[0]
            if r < 0.9:
                clock[0] = served + state["lead_ms"] + s.interval
                return {"index": at, "pos": rng.choice(["yes", 1, None, 0]), "let": False}, clock[0]
            if r < 0.95:
                return {"index": at + rng.choice([-1, 1]), "pos": False, "let": False}, clock[0]
            return rng.choice([{}, None, {"index": "0"}, {"pos": True}, {"index": -1}]), clock[0]

        played, final = _drive(game, content, choose, 110)
        cases.append({"puzzle": puzzle, "end": final["end"], "tally": final["tally"], "log": final["log"],
                      "reveal": game.reveal(content, final), **played})
    return cases


def number_recall_play() -> list[dict]:
    """Number Recall: whole games through Python's own `move` (cards served with `next`, numbers typed back whole,
    partly and wrong, refused forms) with the pause between cards and the clock around the game's end."""
    cases = []
    for seed in range(20):
        rng = random.Random(29000 + seed)
        bot = seed % 5 == 4  # typed back while the card still shows (`timing`)
        s = NrSettings(time_limit_s=(30, 90, 150, 900)[seed % 4], cards=tuple(rng.randint(3, 12) for _ in range(1 + seed % 8)),
                       show_s_base=1.2 if bot else (0, 1.2, 3.0)[seed % 3], show_s_per_digit=0.45 if bot else (0, 0.45, 1.0)[seed // 3 % 3])
        game = NrGame(s)
        content = game.generate(seed * 71 + 3, None, None)
        limit, clock = s.time_limit_s * 1000, [0]
        puzzle = {"cards": [{**c, "show_ms": s.show_ms(len(c["number"]))} for c in content["cards"]], "time_limit_s": s.time_limit_s}

        def choose(state, n):
            clock[0] += rng.randint(100, 800) if bot else rng.randint(300, 20000 if rng.random() < 0.15 else 5000)
            if not bot and rng.random() < 0.03:
                clock[0] = max(clock[0], _clock_near(limit, rng))
            at = state["at"]
            if not state["showing"]:
                if rng.random() < 0.9:
                    return {"type": "next"}, clock[0]
                return {"card": at, "typed": "1"}, clock[0]
            number = content["cards"][at]["number"]
            if bot:
                return {"card": at, "typed": number}, clock[0]
            wrong = "".join(str((int(d) + rng.randint(1, 9)) % 10) if rng.random() < 0.5 else d for d in number)
            typed = rng.choice([number, number[: rng.randint(0, len(number))], wrong, number[:-1] + "x", number + "0", "", " " + number,
                                "١٢٣", None, 123, [number]])
            return rng.choice([{"card": at, "typed": typed}, {"card": at, "typed": number}, {"card": at + 1, "typed": number},
                               {"type": "next"}, {"card": "x"}, {}]), clock[0]

        played, final = _drive(game, content, choose, 120, drop_view=("score", "points_per_card"))
        played = _strip(played, ("points", "score"))
        cases.append({"puzzle": puzzle, "end": final["end"],
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": game.fast_play(final)},
                      "answers": [{k: e[k] for k in ("card", "typed", "number", "right", "ms")} for e in final["log"]],
                      "reveal": _strip(game.reveal(content, final), ("points", "score")), **played})
    return cases


def signal_play() -> list[dict]:
    """Signal: whole games through Python's own `move` on rounds made from La Promo's rules at each level (every rule,
    cues, flashes, backwards rounds), the round's wait taken off the clock and the clock around the game's end; each
    step also says how much of the wait had gone by."""
    cases = []
    rules = ["all", "colour", "flash", "except", "pick", "cue", "mix"]
    for seed in range(18):
        rng = random.Random(30000 + seed)
        level = ("easy", "medium", "hard")[seed % 3]
        rows = tuple(SgRow(rule=rules[(seed + k) % 7], screens=rng.randint(2, 8)) for k in range(2 + seed % 5))
        days = SgDays(**dict.fromkeys(("mon", "tue", "wed", "thu", "fri", "sat", "sun"), level))
        s = SgSettings(time_limit_s=(30, 120, 300)[seed % 3], rule_ms=(1000, 2200, 5000)[seed // 3 % 3], rounds=rows, days=days)
        game = SgGame(s)
        content = game.generate(seed * 41 + 2, None, _Day(date(2026, 12, 14 + seed % 7)))
        limit, waits = s.time_limit_s * 1000, []
        puzzle = {**content, "time_limit_s": s.time_limit_s}

        def choose(state, n):
            index = min(state["round"], len(content["rounds"]) - 1)
            rnd, wait, shown = content["rounds"][index], sg_wait(content, index), state["shown_ms"]
            r = rng.random()
            if r < 0.15:
                ms = shown + rng.randint(0, wait)
            elif r < 0.25:
                ms = max(shown, _clock_near(limit, rng)) + wait
            else:
                ms = shown + wait + rng.choice([0, 400, 2000, 8000, 30000])
            waits.append(game.waiting_ms(content, state, ms))
            at, answer = state["round"], rnd["answer"]
            wrong = "".join(str((int(d) + rng.randint(1, 9)) % 10) if rng.random() < 0.5 else d for d in answer)
            q = rng.random()
            typed = rng.choice([answer, answer, answer[: rng.randint(0, len(answer))], wrong, answer + "1", "x", "", None, 5, "١"])
            if q < 0.7:
                return {"round": at, "typed": typed}, ms
            if q < 0.78:
                return {"round": at + rng.choice([-1, 1]), "typed": answer}, ms
            return rng.choice([{}, None, {"round": "0", "typed": "1"}, {"round": at}, {"typed": "1"}, {"round": -1}]), ms

        played, final = _drive(game, content, choose, 40, drop_view=("score", "points_round"))
        played = _strip(played, ("points", "score"))
        for rec, waiting in zip(played["steps"], waits):
            rec["waits"] = waiting
        cases.append({"puzzle": puzzle, "end": final["end"],
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": game.fast_play(final)},
                      "results": [{k: r[k] for k in ("typed", "right", "ms", "early")} for r in final["results"]],
                      "reveal": _strip(game.reveal(content, final), ("points", "score")), **played})
    return cases


OUT.mkdir(exist_ok=True)
WRITERS = {
    "tube_sort": tube_sort,
    "light_up": light_up,
    "half_half": half_half,
    "seeds": seeds,
    "pipe_pairs": pipe_pairs,
    "trail": trail,
    "nonogram": nonogram,
    "bridges": bridges,
    "bridges_play": bridges_play,
    "one_to_25_play": one_to_25_play,
    "flip_arrows_play": flip_arrows_play,
    "lone_tile_play": lone_tile_play,
    "number_chain_play": number_chain_play,
    "triples_play": triples_play,
    "in_order": in_order,
    "liftoff": liftoff,
    "link_chain": link_chain,
    "trace_play": trace_play,
    "cage_maths": cage_maths,
    "safe_sweep": safe_sweep,
    "unjam": unjam,
    "waterworks": waterworks,
    "sprint_2048": sprint_2048,
    "make_24": make_24,
    "code_breaker": code_breaker,
    "mini_golf": mini_golf,
    "missing_piece_play": missing_piece_play,
    "odd_one_out_play": odd_one_out_play,
    "what_comes_next_play": what_comes_next_play,
    "nerdle_play": nerdle_play,
    "equation_play": equation_play,
    "honeycomb_play": honeycomb_play,
    "letter_cross_play": letter_cross_play,
    "waffle_play": waffle_play,
    "word_search_play": word_search_play,
    "anagram_rush_play": anagram_rush_play,
    "bac_sprint_play": bac_sprint_play,
    "chimp_test_play": chimp_test_play,
    "color_clash_play": color_clash_play,
    "go_no_go_play": go_no_go_play,
    "keep_track_play": keep_track_play,
    "math_sprint_play": math_sprint_play,
    "n_back_play": n_back_play,
    "number_recall_play": number_recall_play,
    "signal_play": signal_play,
}
for name, write in WRITERS.items():
    # a game can be named with or without its `_play`: `number_chain` or `number_chain_play`
    if not sys.argv[1:] or name in sys.argv[1:] or name.removesuffix("_play") in sys.argv[1:]:
        (OUT / f"{name}.json").write_text(json.dumps(write()))
