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
from app.games import kit
import csv
import dataclasses
import itertools
import unicodedata

from app.games.base import MoveError, Verdict
from app.games.in_order.bank import BankItem, BankSet, OrderBank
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
from app.games.mini_golf.game import outcome as mg_outcome
from app.games.sprint_2048 import game as g2048
from app.games.waterworks import game as water
from app.games.bridges.settings import Settings as BridgesSettings
from app.games.bridges.game import Bridges, _complete as bridges_complete, _legal as bridges_legal, build_edges, count_solutions as bridge_count, is_solved as bridges_solved, make_board as bridge_board
from app.games.cage_maths.game import _cut, _latin, _op, _tuples, is_solved as cages_solved, make_puzzle as cage_puzzle, solve as cage_solve
from app.games.crowns.game import breaks_rule as cedar_breaks, is_solved as cedars_solved, make_puzzle as cedars_puzzle, solutions as cedar_solutions, thinness
from app.games.crowns.settings import CedarsDay
from app.games.light_up.game import BLACK, WHITE, count_solutions, is_solved, make_board
from app.games.safe_sweep.game import logic_solve, make_board as sweep_board, neighbours as neighbours_of
from app.games.sun_moon.game import Logic, breaks_rule, is_solved as hh_solved, make_puzzle, valid_lines
from app.games.sun_moon.settings import HalfDay
from app.games.pixel_art.game import clues as pic_clues, line_solve, random_solvable, solve_line
from app.games.pipe_pairs.game import is_filled, make_board as pipe_board
from app.games.trail.game import Search as TrailSearch, is_solved as trail_solved, make_puzzle as trail_puzzle, numbers_reached, solve as trail_solve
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
                      "solve": list(bridge_count(needs, edges, crosses, max_b, 2)),
                      "timing": {"min_time_ms": game.min_time_ms(b), "fast_play": game.fast_play({})},
                      "issues": {"unique": _issues_of(game.content_issues({**b, "unique": True}, None)),
                                 "not_unique": _issues_of(game.content_issues({**b, "unique": False}, None))}})
    return cases


class _Judge:
    """The context a move gets: the AI judge's verdict (or none)."""

    def __init__(self, verdict):
        self._verdict = verdict

    def verdict(self, ask):
        return self._verdict

    def answer_words(self, level):
        return _ANSWER_WORDS


def _drive(game, content, choose, steps, drop_view=(), drop_response=("points", "score"), view_drop=("score",), watch=None):
    """Plays a step game through Python's own `move`: `choose(state, n)` gives each move and the
    clock it comes at. Each step records the move, Python's answer (or the code it refused with),
    whether the game finished, the pause taken off the clock and the view after it; two more
    moves are tried once the game is over. `watch(state, ms)` is what a step records as
    `hints_now` before it is played (`_hint_watch`)."""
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
            if watch is not None:
                rec["hints_now"] = watch(state, ms)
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
                        "view": {k: v for k, v in view.items() if k not in (*view_drop, *drop_view)}})
            continue
        rec = {"move": mv, "ms": ms}
        if watch is not None:
            rec["hints_now"] = watch(state, ms)
        if rest:  # Liftoff: the question the judge is asked, and what it says
            ask = game.judge_ask(content, state, mv)
            rec["ask"] = dataclasses.asdict(ask) if ask else None
            rec["verdict"] = dataclasses.asdict(verdict) if verdict else None
        try:
            res = game.move(content, state, mv, ms, _Judge(verdict))
        except MoveError as e:
            rec["error"] = e.code
            out.append(rec)
            if e.state is not None:  # a refusal that keeps a state (Make 24's wrong answers)
                state = e.state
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
            view={k: v for k, v in view.items() if k not in (*view_drop, *drop_view)},
        )
        out.append(rec)
        over += finished
        if over > 2:
            break
    return {"view": {k: v for k, v in first.items() if k not in view_drop}, "steps": out}, state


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
        cases.append({"puzzle": content, "view": game.public_view(content, {}), "solution": sol, "marked": marked,
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": game.fast_play({})}})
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
                      "reveal": game.reveal(content, final),
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": game.fast_play(final)}, **played})
    # answers at a steady pace (gaps in ms, repeated): the mean gap against 200 ms and the 40 answers it takes
    for seed, (answers, gaps) in enumerate([(45, [199]), (45, [200]), (41, [150]), (39, [100]), (41, [150, 151]), (41, [151, 152]), (60, [100, 301])]):
        game = FlipArrows(FlipSettings(time_limit_s=120, yellow_pct=35, points_right=1, streak_max=0, points_wrong=0))  # points that never reach 1,000
        content = game.generate(7000 + seed, None, None)
        clock = [0]

        def choose(state, n):
            clock[0] += gaps[n % len(gaps)]
            return {"index": state["at"], "answer": arrow_expected(content["arrows"][state["at"]])}, clock[0]

        played, final = _drive(game, content, choose, answers, drop_view=("arrows",))
        cases.append({"puzzle": {**content, "time_limit_s": 120}, "end": final.get("end"),
                      "reveal": game.reveal(content, final),
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": game.fast_play(final)}, **played})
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
                      "hints": final["hints"], "at_ms": final["at_ms"], "end": final["end"],
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": game.fast_play(final)}, **played})
    # triples found at a set pace (gaps in ms from the last, the first from the start): under 500 ms three times or more
    for seed, gaps in enumerate([[499] * 8, [500] * 8, [499, 500, 499, 500, 499], [499, 500, 500, 499, 500], [0, 1, 2], [300, 450, 20000, 100],
                                 [2000, 100, 100, 100, 100, 5000], [499]]):
        rng = random.Random(1850 + seed)
        s = TripleSettings(time_limit_s=300, features=3 + seed % 2, table=9, hint_button=True, show_count=False)
        game = Triples(s)
        content = game.generate(seed * 101 + 9, None, None)
        nf, clock = s.features, [0]

        def choose(state, n):
            clock[0] += gaps[n % len(gaps)]
            return {"type": "pick", "slots": list(rng.choice(find_triples(state["table"], nf)))}, clock[0]

        played, final = _drive(game, content, choose, len(gaps) + seed % 3)
        cases.append({"puzzle": {**content, "hint_button": s.hint_button, "show_count": s.show_count,
                                 "time_limit_s": s.time_limit_s},
                      "reveal": game.reveal(content, final), "found": final["found"], "wrong": final["wrong"],
                      "hints": final["hints"], "at_ms": final["at_ms"], "end": final["end"],
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": game.fast_play(final)}, **played})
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

        played, final = _drive(game, content, choose, 90, watch=_hint_watch(game, content, game.settings.hints_max))
        played = _strip(played, ("share", "points", "bonus", "score"))
        # the day against the bank as it is now: as it was, a set gone, a set's item edited, another item edited, what the build gave up
        used = [{k: v for k, v in i.items() if k in ("label", "shown", "key")} for i in content["rounds"][0]["items"]]

        def now_of(sets_now):
            return OrderBank(tuple(sets_now))

        def edited(bset, label):
            return dataclasses.replace(bset, items=tuple(dataclasses.replace(i, shown=i.shown + "!") if i.label == label else i for i in bset.items))

        spare = next((i.label for i in sets[0].items if i.label not in {u["label"] for u in used}), None)
        banks = [("as it was", list(sets), content), ("a set gone", sets[1:], content), ("an item edited", [edited(sets[0], used[0]["label"]), *sets[1:]], content),
                 ("an item added", [dataclasses.replace(sets[0], items=(*sets[0].items, BankItem("Extra", "9", 9999.0))), *sets[1:]], content),
                 ("both relaxed", list(sets), {**content, "relaxed": ["level", "repeat"]}),
                 ("every set gone", [], {**content, "relaxed": ["repeat"]})]
        if spare is not None:
            banks.append(("an unused item edited", [edited(sets[0], spare), *sets[1:]], content))
        issues = [{"what": what, "bank": [_order_dict(b) for b in bank], "relaxed": day["relaxed"],
                   "issues": _issues_of(game.content_issues(day, _Ctx(order_sets=lambda bank=bank: now_of(bank))))}
                  for what, bank, day in banks]
        plays.append({"puzzle": {**content, "clock_s": clock}, "answers": [
            {k: a[k] for k in ("index", "result", "placed", "right", "ms")} for a in final["answers"]],
            "reveal": {"rounds": [{k: v for k, v in r.items() if k not in ("share", "points", "bonus")}
                                  for r in game.reveal(content, final)["rounds"]]}, "issues": issues, **played})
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
    real = list(prompts)  # a day's prompts against the list as it is now: some no longer on it
    gone = [{"ids": ids, "issues": _issues_of(Liftoff(LiftSettings()).content_issues({"day": 1, "prompts": ids}, None))}
            for ids in (real[:3], [*real[:2], "gone_a"], ["gone_a", "gone_b", real[0]], ["gone_a"], [], real[3:10])]
    return {"prompts": list(prompts.values()), "finds": finds, "norms": norms, "plays": plays, "gone": gone}


def _chain_rows() -> tuple[Compounds, list[tuple[list[str], list[str | None]]], list[list[str]]]:
    pairs = [(r["first"], r["second"]) for r in csv.DictReader(open("scripts/data/link_compounds.csv", encoding="utf-8"))]
    chains = []
    for r in csv.DictReader(open("scripts/data/link_chains.csv", encoding="utf-8")):
        clues = [c or None for c in (r["clues"] or "").split("|")]
        chains.append((split_words(r["words"]), clues))
    return Compounds.of(pairs), chains, [list(p) for p in pairs]


def _chain_issues(game, chain, content, compounds, pairs):
    """A day's chain against the bank as it is now (`content_issues`): as it was, gone, changed, a pair out of the compound list,
    another word that fits the link (a pair in, or two), the day wanting a Prom chain."""
    words, found = list(chain.words), []

    def bank_of(chains=(chain,), drop=(), add=()):
        gone = {tuple(p) for p in drop}
        kept = [p for p in pairs if tuple(p) not in gone] + [list(p) for p in add]
        return ChainBank(tuple(chains), Compounds.of([tuple(p) for p in kept]))

    def case(what, bank, drop=(), add=(), patch=None):
        day = {**content, **(patch or {})}
        found.append({"what": what, "chains": [{"id": c.id, "words": list(c.words)} for c in bank.chains], "drop": [list(p) for p in drop],
                      "add": [list(p) for p in add], "patch": patch or {},
                      "issues": _issues_of(game.content_issues(day, _Ctx(link_chains=lambda bank=bank: bank)))})

    case("as it was", bank_of())
    case("chain gone", bank_of(chains=()))
    case("chain changed", bank_of(chains=(dataclasses.replace(chain, words=(*words[:-1], words[-1] + "S")),)))
    case("a pair out", bank_of(drop=[(words[0], words[1])]), drop=[(words[0], words[1])])
    link = next((i for i in range(1, len(words) - 1) if len(set(words[i])) > 1), None)
    if link is not None:
        other = next("".join(p) for p in itertools.permutations(words[link]) if "".join(p) != words[link])
        case("a word the tiles lay", bank_of(add=[(words[link - 1], other)]), add=[(words[link - 1], other)])
        both = [(words[link - 1], other), (other, words[link + 1])]
        case("a word that fits too", bank_of(add=both), add=both)
    case("a prom day, no prom chain", bank_of(), patch={"prom_day": True, "tag": "everyday"})
    case("a prom day, a prom chain", bank_of(), patch={"prom_day": True, "tag": "prom"})
    return found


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

        played, final = _drive(game, content, choose, 90, drop_response=("points", "score", "hints", "cost"),
                               watch=_hint_watch(game, content, game.settings.hints_max))
        facts = {"links": links, "found": sum(o == "found" for o in final["outcomes"]),
                 "passed": sum(o == "passed" for o in final["outcomes"]), "auto_passed": sum(o == "auto" for o in final["outcomes"]),
                 "wrong": sum(final["wrong"]), "passes": final["passes"], "done_ms": final["done_ms"],
                 "hints": len(final.get("hints") or [])}
        plays.append({"puzzle": {**content, **rules}, "facts": facts, "reveal": game.reveal(content, final),
                      "issues": _chain_issues(game, chain, content, compounds, pairs), **played})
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
                      "reveal": game.reveal(content, final),
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": game.fast_play(final)}, **played})
    # finds at a set pace (ms from the round's serving): under 250 ms three times or more
    for seed, gaps in enumerate([[249] * 6, [250] * 6, [249, 250, 249, 250, 249], [249, 250, 250, 249, 250], [1, 2], [100, 5000, 120, 90, 8000, 40]]):
        settings = {"kind": "mixed", "curve": "normal", "start_grid": 3, "max_grid": 7, "step_back": False, "time_limit_s": 60}
        game = OddGame(OddSettings(**settings))
        content = game.generate(seed * 977 + 5, None, None)
        clock = [0]

        def choose(state, n):
            clock[0] += gaps[n % len(gaps)]
            rnd = odd_round_of(content, state, game.settings)
            return {"serial": state["serial"], "tap": rnd["odd"], "_as": "odd"}, clock[0]

        played, final = _drive(game, content, choose, len(gaps) + 1, drop_view=("score",))
        played = _strip(played, ("score",))
        plays.append({"puzzle": {**content, **{k: v for k, v in settings.items()}}, "found": final["found"], "wrong": final["wrong"],
                      "took_ms": final["took_ms"], "level": final["max_level"] + 1, "max_grid": final["max_grid"], "end": final["end"],
                      "reveal": game.reveal(content, final),
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": game.fast_play(final)}, **played})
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
                      "log": final["log"], "end": final["end"], "reveal": _strip(game.reveal(content, final), ("score",)),
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": game.fast_play(final)}, **played})
    # answers after a set time from the puzzle's serving (ms): under 800 ms is flagged, 800 is not, a time out never is
    for seed, took in enumerate([[799], [800], [100, 5000, 700], [5000, 6000], [799, 799, None, 100]]):
        settings = {"rounds": 4, "round_s": 10, "rules": 1 + seed % 3, "options": 4, "intruder_pct": 50 * (seed % 3), "show_rule": True, "time_limit_s": 300}
        game = WcnGame(WcnSettings(**settings))
        content = game.generate(seed * 31 + 700, None, None)
        clock = [0]

        def choose(state, n):
            at = min(state["at"], len(content["puzzles"]) - 1)
            puzzle = content["puzzles"][at]
            if state["phase"] == "reveal":
                clock[0] = (state["answered_ms"] or 0) + 500
                return {"type": "next"}, clock[0]
            wait = took[at % len(took)]
            field = "choice" if puzzle["kind"] == "complete" else "cell"
            right = puzzle["answer"] if puzzle["kind"] == "complete" else puzzle["cell"]
            if wait is None:  # nothing sent until the puzzle's time is up
                clock[0] = max(clock[0], state["shown_ms"] + settings["round_s"] * 1000)
                return {"index": at, field: None}, clock[0]
            clock[0] = max(clock[0], state["shown_ms"] + wait)
            return {"index": at, field: right}, clock[0]

        played, final = _drive(game, content, choose, 12, drop_view=("score",))
        played = _strip(played, ("points", "score"))
        plays.append({"puzzle": {**content, "time_limit_s": settings["time_limit_s"]},
                      "log": final["log"], "end": final["end"], "reveal": _strip(game.reveal(content, final), ("score",)),
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": game.fast_play(final)}, **played})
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

        played, final = _drive(game, content, choose, 40, drop_view=(), watch=_hint_watch(game, content, 0))
        plays.append({"puzzle": {**content, "hard_mode": settings["hard_mode"], "commutative": settings["commutative"],
                                 "time_limit_s": settings["time_limit_s"]},
                      "solved": final["solved"], "guesses": final["guesses"], "marks": final["marks"],
                      "reveal": game.reveal(content, final),
                      "issues": _issues_of(game.content_issues(content, None)),
                      "issues_fallback": _issues_of(game.content_issues({**content, "fallback": True}, None)), **played})
    return {"checks": checks, "made": made, "plays": plays}


class _EqCtx:
    """The little the Equation's build reads from a day's context: the date and the promo year."""

    def __init__(self, day, promo_year=None):
        self.game_date = day
        if promo_year is not None:
            self.promo_year = promo_year


class _EqBank(_EqCtx):
    """The context with the team's equations (`my_equations`)."""

    def __init__(self, day, rows):
        super().__init__(day)
        self._rows = rows

    def my_equations(self):
        return self._rows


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
                               "result": eq_result_of(content["equation"]), "message": content["message"], "skipped": content["promo_skipped"]})
    plays = []
    for seed in range(28):
        r = random.Random(11_500 + seed)
        ops = (("+", "-", "*", "/"), ("+", "-", "*"), ("+", "-"), ("*", "/", "+"))[seed % 4]
        settings = {"tries": 3 + seed % 6, "ops_allowed": ops, "accept_swapped": seed % 3 != 0, "keep_green": seed % 4 != 1,
                    "show_yellow": seed % 5 != 2, "starter_mode": "none" if seed % 7 == 6 else "given", "hints_from_try": 1,
                    "promo_days": ("Fri", "Sat") if seed % 2 else (),
                    "hints": _all_hints("eq_spot", "operation", "result", "place_char"), "hints_max": 1 + seed % 4}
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

        played, final = _drive(game, content, choose, 45, drop_view=(), watch=_hint_watch(game, content, settings["hints_max"]))
        greens, yellows = game.missed(content, final)
        # the day against the team's equations as they are now: one the day plays or starts with removed, a promo no equation could make
        patches = [({}, [], []), ({"mine_id": "m7"}, ["m7"], []), ({"mine_id": "m7"}, ["x", 5], []), ({"mine_id": "m7", "picked": True}, ["x"], []),
                   ({"mine_id": 7}, [7, "y"], []), ({"mine_id": 7}, ["y"], []), ({"starter_id": "s3"}, ["s3"], []), ({"starter_id": "s3"}, [], []),
                   ({"mine_id": "m7", "starter_id": "s3"}, ["x"], []), ({"promo_skipped": 2031}, ["m7"], [])]
        issues = []
        for patch, ids, _ in patches:
            if "starter_id" in patch and content.get("starter") is None:
                continue
            day = dict(content)
            if "mine_id" in patch:
                day.update(source="mine", mine_id=patch["mine_id"], picked=patch.get("picked", False))
            if "starter_id" in patch:
                day.update(starter_source="mine", starter_id=patch["starter_id"])
            if "promo_skipped" in patch:
                day["promo_skipped"] = patch["promo_skipped"]
            ctx = _EqBank(day=date(2026, 12, 14), rows=[{"id": i, "use_as": "hidden", "text": "1+1=2"} for i in ids])
            issues.append({"patch": patch, "equations": [{"id": i} for i in ids], "issues": _issues_of(game.content_issues(day, ctx))})
        plays.append({"puzzle": puzzle, "solved": final["solved"], "tries": len(final["guesses"]), "given": final["given"],
                      "hints": [h["key"] for h in final.get("hints", [])], "greens": greens, "yellows": yellows,
                      "reveal": game.reveal(content, final), "issues": issues, **played})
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
        puzzle = {**content, "others": others, "time_limit_s": settings["time_limit_s"], "show_count": settings["show_count"], "reveal": settings["reveal"],
                  "target_min": settings["target_min"], "target_max": settings["target_max"]}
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
                      "reveal": _strip(game.reveal(content, final), ("points", "max_points")),
                      "issues": _issues_of(game.content_issues(content, None)), **played})
        n = len(content["answers"])  # the same day against other targets (the fewest and most are sorted when they are the wrong way round)
        plays[-1]["targets"] = []
        for lo, hi in ((5, 10), (max(5, n), 150), (5, max(10, n)), (min(120, n + 1), 150), (5, max(10, n - 1)), (120, 10), (n, max(10, n)), (max(5, n - 3), max(10, n - 1))):
            other = HcGame(HcSettings(**{**settings, "target_min": lo, "target_max": hi}))
            plays[-1]["targets"].append({"target_min": lo, "target_max": hi, "issues": _issues_of(other.content_issues(content, None))})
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
                      "reveal": game.reveal(content, final),
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": game.fast_play(final)}, **played})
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
        plays.append({"puzzle": {**content, "time_limit_s": settings["time_limit_s"], "bonus_words": settings["bonus_words"]},
                      "found": [{k: f[k] for k in ("word", "bonus", "ms")} for f in final["found"]], "done_ms": final["done_ms"], "end": final["end"],
                      "reveal": game.reveal(content, final),
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": game.fast_play(final)},
                      "issues": _issues_of(game.content_issues(content, None)), **played})
    # words found at a set pace (ms from the last): under 400 ms (any one is flagged), and the words wanted that did not fit
    for seed, gaps in enumerate([[399], [400], [400, 399, 5000], [100, 100, 100, 100], [3000, 200, 1, 30000]]):
        settings = {"size": 8 + seed, "count": 6 + seed, "dirs": "all", "bonus_words": 1 + seed % 3, "theme_fill": True, "hide_list": False,
                    "time_limit_s": 240}
        game = WsGame(WsSettings(**settings))
        try:
            content = game.generate(seed * 6007 + 13, None, None)
        except NoContentError:
            continue
        placed = content["placed"]
        clock = [0]

        def choose(state, k):
            clock[0] += gaps[k % len(gaps)]
            todo = [p for p in placed if p["word"] not in {f["word"] for f in state["found"]}] or placed
            return {"a": todo[0]["a"], "b": todo[0]["b"]}, clock[0]

        played, final = _drive(game, content, choose, len(placed) + 1, drop_view=("score",))
        played = _strip(played, ("score",))
        plays.append({"puzzle": {**content, "time_limit_s": settings["time_limit_s"], "bonus_words": settings["bonus_words"]},
                      "found": [{k: f[k] for k in ("word", "bonus", "ms")} for f in final["found"]], "done_ms": final["done_ms"], "end": final["end"],
                      "reveal": game.reveal(content, final),
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": game.fast_play(final)},
                      "issues": _issues_of(game.content_issues(content, None)), **played})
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


def _hint_watch(game, content, most):
    """`_drive`'s `watch` for a game with hints (or a try): what `hints.kinds` says at each step (which hints can be
    taken and why not, with the caller's most as `max`), the game's lock and the try being played."""
    def watch(state, ms):
        kinds = [{"key": k.key, "state": k.state, "why": k.why} for k in hint_rules.kinds(game, content, state, ms)]
        return {"max": most, "kinds": kinds, "try": game.current_try(state), "lock": game.hint_lock(content, state, ms)}
    return watch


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


# ---------------------------------------------------------------- batch 4: quiz and content games

import copy
from decimal import Decimal
from fractions import Fraction
from app.games.a_day_as.game import ADayAs as AdGame
from app.games.a_day_as.settings import Settings as AdSettings
from app.games.ballpark.game import Ballpark as BpGame
from app.games.ballpark.settings import Settings as BpSettings
from app.games.emoji_says.game import EmojiSays as EmGame
from app.games.emoji_says.settings import Settings as EmSettings
from app.games.guess_the_year.game import GuessTheYear as GyGame
from app.games.guess_the_year.settings import Settings as GySettings
from app.games.sound_guess.game import SOUNDS as SG_SOUNDS, SoundGuess as SgGuess
from app.games.sound_guess.settings import Settings as SgGuessSettings
from app.games.two_truths.game import TwoTruths as TtGame
from app.games.two_truths.settings import Settings as TtSettings


class _Ctx:
    """What a day's building reads from the engine's context: its date, the banks' readers and the other days."""

    pick = None
    by_student = False
    seed_salt = "salt"

    def __init__(self, day=None, **readers):
        self.game_date = day or date(2026, 12, 14)
        for name, reader in readers.items():
            setattr(self, name, reader)

    def other_days(self, key, first, last):
        return {}


def _issues_of(issues):
    return [{"code": i.code, "level": i.level, "message": i.message, "field": i.field} for i in issues]


def _log_of(final, keys=("index", "result", "choice", "ms")):
    return [{k: e.get(k) for k in keys} for e in final["answers"]]


def _picker(rng, content, key, window_ms, answer_move, hints=(), spare=()):
    """A chooser for the games that serve one item at a time and show its answer off the clock: the clock moves
    on, around the item's time and its grace; `answer_move(state, item, r)` gives an answer."""
    clock = [0]

    def choose(state, n):
        clock[0] += rng.randint(200, 3500)
        if state.get("intro"):  # A Day As…'s intro: off the clock until `begin`
            if rng.random() < 0.7:
                clock[0] += rng.choice([0, 500, 4000, 29999, 30000, 50000])
                return {"type": "begin"}, clock[0]
            return rng.choice([{"choice": 0}, {"type": "next"}, {}, {"__hint": "tip"}]), clock[0]
        at, items = state["at"], content[key]
        item = items[min(at, len(items) - 1)]
        if state["revealing"]:
            if rng.random() < 0.82:
                clock[0] += rng.choice([0, 300, 5000, 29999, 30000, 45000])
                return {"type": "next"}, clock[0]
            return rng.choice([{"choice": 0}, {"type": "go"}, {}, None]), clock[0]
        if window_ms and rng.random() < 0.25:
            near = [window_ms - 1001, window_ms - 1000, window_ms - 999, window_ms, window_ms + 1499, window_ms + 1500,
                    window_ms + 1501, window_ms + 7000]
            clock[0] = max(clock[0], state["shown_ms"] + rng.choice(near))
        r = rng.random()
        if hints and r < 0.12:  # a hint comes with the clock, never past the item's time (a clock rule: the caller's)
            ms = min(clock[0], state["shown_ms"] + window_ms + 1400) if window_ms else clock[0]
            return {"__hint": rng.choice(hints), **rng.choice([{}, {"x": 1}])}, ms
        if r < 0.2:
            return {"type": "next"}, clock[0]
        if r < 0.26:
            return rng.choice([{}, None, "x", {"type": "go"}, *spare]), clock[0]
        return answer_move(state, item, rng.random()), clock[0]

    return choose


def _picks_case(game, content, puzzle, choose, steps, settings, hinted=False, drop_view=()):
    watched = []
    wrap = _hints_watch(game, content, watched) if hinted else (lambda c: c)
    played, final = _drive(game, content, wrap(choose), steps, drop_view=drop_view)
    played = _strip(played, ("points", "score", "bonus", "first"))
    if hinted:
        _attach(played, "hints_now", watched, lambda kinds: {"max": settings.hints_max, "kinds": kinds})
    return {"puzzle": puzzle, "log": _log_of(final), "hints": len(final.get("hints", [])),
            "reveal": _strip(game.reveal(content, final), ("points", "score", "bonus", "first")), **played}, final


_EMOJI = "🍕🥙🚗🏖️🎉🌲☕🧿🔥📚🧃🚌"


def _em_bank(rng, n=36, only=None):
    return [{"id": f"em{i}", "emoji": "".join(rng.sample(_EMOJI, 3)), "answer": f"Right {i}",
             "wrong": [f"Wrong {i}.{k}" for k in range(3)], "category": rng.choice(["food", "places", "slang"]),
             "difficulty": only or ("easy", "medium", "hard")[i % 3]} for i in range(n)]


def emoji_says_play() -> dict:
    """Emoji Says: whole games through Python's own `move` on days built from a bank (right, wrong and timed-out picks,
    the 50 / 50 hint, `next`, answers around the puzzle's time and its grace), what `hints.kinds` says at each step,
    and days checked against the bank as it is now."""
    cases = []
    for seed in range(24):
        rng = random.Random(41000 + seed)
        s = EmSettings(clock_s=(5, 10, 15, 30)[seed % 4], choices=3 + seed % 2)
        game = EmGame(s)
        ctx = _Ctx(date(2026, 12, 14 + seed % 7), emoji_puzzles=lambda b=_em_bank(rng): b)
        content = game.generate(seed * 31 + 2, None, ctx)
        window = s.clock_s * 1000

        def answer(state, item, r):
            wrong = [k for k in range(len(item["choices"])) if k != item["answer"]]
            if r < 0.4:
                return {"choice": item["answer"]}
            if r < 0.7:
                return {"choice": rng.choice(wrong)}
            if r < 0.8:
                return {"choice": None}
            if r < 0.9:
                return {"choice": rng.choice([-1, len(item["choices"]), "1", True, 1.5])}
            return {"choice": rng.choice(item["fifty"])}  # maybe a removed one

        choose = _picker(rng, content, "puzzles", window, answer, hints=("fifty", "fifty", "x"))
        case, _ = _picks_case(game, content, {**content, "clock_s": s.clock_s}, choose, 80, s, hinted=True)
        cases.append(case)
    issues = []
    for seed in range(30):
        rng = random.Random(41500 + seed)
        bank = _em_bank(rng, 30 if seed % 3 else 7, only="easy" if seed % 3 == 0 else None)
        s = EmSettings(clock_s=15)
        game = EmGame(s)
        day = date(2026, 12, 14 + seed % 7)
        try:
            content = game.generate(seed * 7 + 1, None, _Ctx(day, emoji_puzzles=lambda b=bank: b))
        except Exception:
            continue
        now = [dict(p) for p in bank if rng.random() < 0.9]
        for p in now:
            r = rng.random()
            if r < 0.06:
                p["emoji"] = "🧿🧿"
            elif r < 0.12:
                p["answer"] = p["answer"] + "!"
            elif r < 0.17:
                p["category"] = "other"
            elif r < 0.22:
                p["wrong"] = [w + "?" for w in p["wrong"]]
        issues.append({"puzzle": {**content, "clock_s": 15}, "content": {"puzzles": now},
                       "issues": _issues_of(game.content_issues(content, _Ctx(day, emoji_puzzles=lambda b=now: b))),
                       "relaxed_only": _issues_of(game.content_issues(content, _Ctx(day)))})
    return {"plays": cases, "issues": issues}


_TT_WORDS = ["Beirut", "Byblos", "Tripoli", "Sidon", "Tyre", "Baalbek", "Zahle", "Jounieh"]


def _tt_bank(rng, n=36, only=None):
    return [{"id": f"tt{i}", "truth_1": f"Truth {i} one", "truth_2": f"Truth {i} two {rng.choice(_TT_WORDS)}",
             "lie": f"Lie {i}", "why": f"Because {i}", "category": rng.choice(["history", "food", "geography"]),
             "difficulty": only or ("easy", "medium", "hard")[i % 3], "source": rng.choice([None, f"http://x/{i}"])}
            for i in range(n)]


def two_truths_play() -> dict:
    """Two Truths and a Lie: whole games through Python's own `move` on days built from a bank (the lie right and wrong,
    timed out, the hint that marks a true statement), what `hints.kinds` says at each step, and days checked against the
    bank as it is now."""
    cases = []
    for seed in range(24):
        rng = random.Random(42000 + seed)
        s = TtSettings(clock_s=(10, 20, 25, 40)[seed % 4])
        game = TtGame(s)
        ctx = _Ctx(date(2026, 12, 14 + seed % 7), truth_rounds=lambda b=_tt_bank(rng): b)
        content = game.generate(seed * 29 + 3, None, ctx)

        def answer(state, item, r):
            truths = [k for k in range(3) if k != item["lie"]]
            if r < 0.4:
                return {"choice": item["lie"]}
            if r < 0.7:
                return {"choice": rng.choice(truths)}
            if r < 0.8:
                return {"choice": None}
            if r < 0.9:
                return {"choice": rng.choice([-1, 3, "1", True, 0.5])}
            return {"choice": item["truth_hint"]}  # maybe the one the hint marked

        choose = _picker(rng, content, "rounds", s.clock_s * 1000, answer, hints=("one_truth", "one_truth", "x"))
        case, _ = _picks_case(game, content, {**content, "clock_s": s.clock_s}, choose, 80, s, hinted=True)
        cases.append(case)
    issues = []
    for seed in range(30):
        rng = random.Random(42500 + seed)
        bank = _tt_bank(rng, 30 if seed % 3 else 7, only="medium" if seed % 3 == 0 else None)
        s = TtSettings(clock_s=25)
        game = TtGame(s)
        day = date(2026, 12, 14 + seed % 7)
        try:
            content = game.generate(seed * 5 + 1, None, _Ctx(day, truth_rounds=lambda b=bank: b))
        except Exception:
            continue
        now = [dict(r) for r in bank if rng.random() < 0.9]
        for r_ in now:
            r = rng.random()
            if r < 0.06:
                r_["lie"] = r_["lie"] + "!"
            elif r < 0.12:
                r_["why"] = "Because changed"
            elif r < 0.17:
                r_["category"] = "other"
            elif r < 0.22:
                r_["truth_1"], r_["truth_2"] = r_["truth_2"], r_["truth_1"]  # the same statements, other order: no change
        issues.append({"puzzle": {**content, "clock_s": 25}, "content": {"rounds": now},
                       "issues": _issues_of(game.content_issues(content, _Ctx(day, truth_rounds=lambda b=now: b))),
                       "relaxed_only": _issues_of(game.content_issues(content, _Ctx(day)))})
    return {"plays": cases, "issues": issues}


def _bp_bank(rng, n=40, only=None):
    out = []
    for i in range(n):
        answer = rng.choice(["8848.86", "1500", "0.5", "42", "299792.46", "7", "12.5", "1000000", "3.14", "2024"])
        out.append({"id": f"bp{i}", "question": f"How many {i}?", "answer": answer, "unit": rng.choice(["m", "km", "", "kg"]),
                    "fact": f"Fact {i}", "category": rng.choice(["nature", "space", "city"]),
                    "difficulty": only or ("easy", "medium", "hard")[i % 3]})
    return out


def ballpark_play() -> dict:
    """Ballpark: whole games through Python's own `move` on days built from a bank (guesses from exact to a hundred times
    off, as numbers and as texts, refused forms, timed out, around the clock and its grace) with several `zero_at`,
    and days checked against the bank as it is now."""
    cases = []
    factors = ["0.01", "0.1", "0.5", "0.66", "0.9", "0.99", "1.001", "1.01", "1.1", "1.5", "2", "2.5", "3", "4", "8", "16", "100"]
    for seed in range(24):
        rng = random.Random(43000 + seed)
        s = BpSettings(clock_s=(5, 10, 20, 60)[seed % 4], zero_at=(3, 2.5, 4, 16, 256, 10, 1.5, 100)[seed % 8])
        game = BpGame(s)
        ctx = _Ctx(date(2026, 12, 14 + seed % 7), ballpark_numbers=lambda b=_bp_bank(rng): b)
        content = game.generate(seed * 17 + 5, None, ctx)

        def answer(state, item, r):
            a = Decimal(item["answer"])
            if r < 0.1:
                g = a
            else:
                g = (a * Decimal(rng.choice(factors))).quantize(Decimal("0.01"))
            if g <= 0:
                g = Decimal("0.01")
            text = format(g, "f")
            if r < 0.7:
                return {"guess": rng.choice([text, text, f" {text} ", int(g) if g == g.to_integral_value() else text])}
            if r < 0.8:
                return {"guess": None}
            return {"guess": rng.choice(["", "abc", "1e3", "-5", "0", "0.00", "1.234", "5.", ".5", "1,000", "٣", 1.5, True, [],
                                         {}, "99999999999999.99", "100000000000000", "1" * 15, 0, -3])}

        choose = _picker(rng, content, "numbers", s.clock_s * 1000, answer)
        case, final = _picks_case(game, content, {**content, "clock_s": s.clock_s, "zero_at": s.zero_at}, choose, 80, s)
        case["log"] = _log_of(final, ("index", "result", "guess", "direction", "times", "share", "ms"))
        cases.append(case)
    issues = []
    for seed in range(30):
        rng = random.Random(43500 + seed)
        bank = _bp_bank(rng, 40 if seed % 3 else 9, only="hard" if seed % 3 == 0 else None)
        s = BpSettings()
        game = BpGame(s)
        day = date(2026, 12, 14 + seed % 7)
        try:
            content = game.generate(seed * 3 + 1, None, _Ctx(day, ballpark_numbers=lambda b=bank: b))
        except Exception:
            continue
        now = [dict(n) for n in bank if rng.random() < 0.9]
        for n in now:
            r = rng.random()
            if r < 0.06:
                n["answer"] = "99"
            elif r < 0.12:
                n["fact"] = "changed"
            elif r < 0.16:
                n["unit"] = "cm"
        issues.append({"puzzle": {**content, "clock_s": 20, "zero_at": 3.0}, "content": {"numbers": now},
                       "issues": _issues_of(game.content_issues(content, _Ctx(day, ballpark_numbers=lambda b=now: b))),
                       "relaxed_only": _issues_of(game.content_issues(content, _Ctx(day)))})
    # how close a guess is: many guesses against many answers, with the shares and rounding Python gives
    shares = []
    for seed in range(12):
        rng = random.Random(43900 + seed)
        s = BpSettings(zero_at=(3, 2.5, 4, 16, 256, 10, 1.5, 100, 1000, 1.01, 5, 2)[seed])
        game = BpGame(s)
        for _ in range(60):
            a = Decimal(rng.choice(["8848.86", "1500", "0.5", "42", "7", "12.5", "1000000", "0.01", "99999999999999.99"]))
            g = (a * Decimal(rng.choice(factors + ["1.0000001", "1.0000000001", "1.0000000000001", "2.0000001", "1.9999999", "3.0000001", "2.9999999"]))).quantize(Decimal("0.01"))
            if not 0 < g <= Decimal("99999999999999.99"):
                continue
            from app.games.ballpark.bank import times_off
            times = times_off(Fraction(g), Fraction(a))
            share = s.share(times)
            shares.append({"zero_at": s.zero_at, "answer": format(a, "f"), "guess": format(g, "f"), "times": game_rounded(times),
                           "share": round_half_up(share * 100), "spot": share == 1, "close": 0 < share < 1})
    return {"plays": cases, "issues": issues, "shares": shares}


def game_rounded(times):
    from app.games.ballpark.game import _rounded
    return _rounded(times)


def round_half_up(value):
    from app.games.base import round_half_up as rhu
    return rhu(value)


def _gy_bank(rng, n=60):
    return [{"id": f"gy{i}", "category": rng.choice(["lebanon", "arab", "history", "science", "sport", "culture"]),
             "year": rng.randint(1900, 2026), "text": f"Event {i}", "fun": f"Fun {i}",
             "difficulty": rng.choice(["easy", "medium", "hard"])} for i in range(n)]


def guess_the_year_play() -> dict:
    """Guess the Year: whole games through Python's own `move` on days built from a bank (years off by nothing, one, a few
    and many, refused forms, around the event's time and its grace, with and without a clock per event), and days checked
    against the bank as it is now."""
    cases = []
    for seed in range(24):
        rng = random.Random(44000 + seed)
        s = GySettings(clock_s=(0, 10, 20, 30)[seed % 4], full_years=(0, 1, 3)[seed % 3], rounds=(3, 5, 8)[seed % 3],
                       year_range=("modern", "c20", "wide", "all")[seed % 4])
        game = GyGame(s)
        ctx = _Ctx(date(2026, 12, 14 + seed % 7), year_events=lambda b=_gy_bank(rng, 200): b)
        content = game.generate(seed * 13 + 7, None, ctx)

        def answer(state, item, r):
            at = state["at"]
            y = item["year"] + rng.choice([0, 0, 1, -1, 2, -3, 5, -10, 30, -60])
            y = max(content["lo"], min(content["hi"], y))
            if r < 0.7:
                return {"index": at, "year": y}
            if r < 0.78:
                return {"index": at + rng.choice([-1, 1, 3]), "year": y}
            return {"index": at, "year": rng.choice([content["lo"] - 1, content["hi"] + 1, "1999", None, 1999.5, True])}

        window = s.clock_s * 1000
        choose = _picker(rng, content, "events", window, answer)
        case, final = _picks_case(game, content, {**content, "clock_s": s.clock_s, "full_years": s.full_years}, choose, 80, s)
        case["log"] = _log_of(final, ("index", "result", "year", "off", "ms"))
        cases.append(case)
    issues = []
    for seed in range(30):
        rng = random.Random(44500 + seed)
        bank = _gy_bank(rng, 40)
        s = GySettings(rounds=5)
        game = GyGame(s)
        day = date(2026, 12, 14 + seed % 7)
        try:
            content = game.generate(seed * 3 + 1, None, _Ctx(day, year_events=lambda b=bank: b))
        except Exception:
            continue
        if seed % 4 == 0:
            content = {**content, "relaxed": ["repeat"]}
        now = [dict(e) for e in bank if rng.random() < 0.93]
        for e in now:
            r = rng.random()
            if r < 0.05:
                e["year"] += 1
            elif r < 0.1:
                e["fun"] = "changed"
            elif r < 0.14:
                e["difficulty"] = "hard" if e["difficulty"] != "hard" else "easy"
            elif r < 0.17:
                e["text"] = "Rewritten"
        issues.append({"puzzle": {**content, "clock_s": 20, "full_years": 1}, "content": {"events": now},
                       "issues": _issues_of(game.content_issues(content, _Ctx(day, year_events=lambda b=now: b))),
                       "relaxed_only": _issues_of(game.content_issues(content, _Ctx(day)))})
    return {"plays": cases, "issues": issues}


def sound_guess_play() -> dict:
    """Sound Guess: whole games through Python's own `move` on days made from the game's sounds (listens, replays past the
    limit, right and wrong picks, `next`), and the sounds to make days from."""
    cases = []
    for seed in range(24):
        rng = random.Random(45000 + seed)
        s = SgGuessSettings(sounds=(3, 5, 7, 10)[seed % 4], choices=3 + seed % 2, replays=seed % 4)
        game = SgGuess(s)
        content = game.generate(seed * 19 + 1, None, None)
        listens = s.listens()

        def answer(state, item, r):
            at = state["at"]
            if r < 0.4 and state["plays"] < listens + 1:
                return {"type": "play", "index": at}
            if r < 0.7:
                return {"index": at, "choice": item["answer"]}
            if r < 0.8:
                return {"index": at, "choice": rng.choice([k for k in range(len(item["choices"])) if k != item["answer"]])}
            if r < 0.88:
                return {"index": at + rng.choice([-1, 1]), "choice": 0}
            return rng.choice([{"index": at, "choice": rng.choice([-1, 9, "1", True, None])}, {"index": "0", "type": "play"},
                               {"type": "play"}, {"index": at}])

        choose = _picker(rng, content, "sounds", 0, answer)
        case, final = _picks_case(game, content, {**content, "listens": listens}, choose, 100, s)
        case["log"] = _log_of(final, ("index", "result", "choice", "plays", "ms"))
        cases.append(case)
    bank = [{"key": x.key, "answer": x.answer, "clip": x.clip, "url": x.url} for x in SG_SOUNDS]
    issues = []
    for seed in range(8):
        game = SgGuess(SgGuessSettings(sounds=5))
        content = game.generate(seed, None, None)
        if seed % 2:
            content = {**content, "sounds": [{**x, "url": None} if k % 2 else x for k, x in enumerate(content["sounds"])]}
        issues.append({"puzzle": {**content, "listens": 3}, "issues": _issues_of(game.content_issues(content, None))})
    return {"plays": cases, "bank": bank, "issues": issues}


# -- A Day As…

_AD_FIELDS = ["health", "engineering", "business", "law", "arts_design", "computing", "education", "hospitality", "science", "media"]


def _ad_story(rng, i):
    sits = []
    for k in range(5):
        tiers = ["best", "ok", "not_quite"]
        rng.shuffle(tiers)
        sits.append({"time": f"{8 + k * 2:02d}:{rng.choice(['00', '15', '30'])}", "text": f"Situation {i}.{k}",
                     "tip": rng.choice([None, f"Tip {i}.{k}"]),
                     "options": [{"text": f"Option {i}.{k}.{o}", "tier": tiers[o], "why": f"Why {i}.{k}.{o}"} for o in range(3)]})
    return {"slug": f"job-{i}", "job": f"Job {i}", "emoji": "💼", "field": rng.choice(_AD_FIELDS),
            "level": rng.choice(["well_known", "less_known"]), "difficulty": rng.choice(["easy", "medium", "hard"]),
            "interests": ["R", "I"], "majors": [f"major-{rng.randint(0, 5)}", f"major-{rng.randint(0, 5)}"],
            "intro": f"Intro {i}", "years": rng.choice([None, "4 years"]), "where": rng.choice([None, "A hospital"]),
            "skill": "Patience", "teaser": rng.choice([None, f"Teaser {i}"]), "universities": ["LU", "AUB"], "situations": sits}


def _ad_names():
    return {f"major-{k}": f"Major {k}" for k in range(5)}


def _ad_settings(s):
    return {"seconds": s.seconds, "show_real_life": s.show_real_life, "intro_screen": s.intro_screen, "end_numbers": s.end_numbers,
            "end_majors": s.end_majors, "end_teaser": s.end_teaser, "situations": s.situations, "options": s.options,
            "ready_explanations": s.ready_explanations, "link_major": s.link_major}


def a_day_as_play() -> dict:
    """A Day As…: whole days through Python's own `move` on stories made into days (the intro, each situation's answer, a
    time out, `next`, both hints, the colleague's ruled-out option), what `hints.kinds` says at each step, and days
    checked against the stories bank as it is now."""
    cases = []
    for seed in range(16):
        rng = random.Random(46000 + seed)
        s = AdSettings(seconds=(8, 12, 20, 45)[seed % 4], situations=3 + seed % 3, options=(3, 3, 2)[seed % 3],
                       show_real_life=seed % 5 != 3, intro_screen=seed % 4 != 1, end_numbers=seed % 3 != 1, end_majors=seed % 6 != 2,
                       end_teaser=seed % 5 != 4)
        game = AdGame(s)
        stories = [_ad_story(rng, i) for i in range(14)]
        mystery = rng.choice([None, {"slug": "major-1", "name": "Major 1", "faculty": "health"}])
        reader = {"stories": stories, "majors": _ad_names(), "mystery": mystery}
        ctx = _Ctx(date(2026, 12, 14 + seed % 7), job_stories=lambda r=reader: r)
        content = game.generate(seed * 23 + 4, None, ctx)
        if seed % 2:
            content = {**content, "tomorrow": {"teaser": "Tomorrow: a pilot"}}

        def answer(state, item, r):
            at = state["at"]
            options = item["options"]
            best = [k for k, o in enumerate(options) if o["tier"] == "best"][0]
            removed = [h["hint"]["removed"] for h in state.get("hints", []) if h["key"] == "colleague" and h["hint"]["situation"] == at]
            if r < 0.35:
                return {"choice": best}
            if r < 0.6:
                return {"choice": rng.choice([k for k in range(len(options)) if k != best])}
            if r < 0.68:
                return {"choice": None}
            if r < 0.78 and removed:
                return {"choice": removed[0]}
            return {"choice": rng.choice([-1, len(options), "1", True, 1.5])}

        choose = _picker(rng, content, "situations", s.seconds * 1000, answer, hints=("colleague", "tip", "x"))
        case, final = _picks_case(game, content, content, choose, 90, s, hinted=True)
        case["content"], case["settings"] = content, _ad_settings(s)
        del case["puzzle"]
        case["reveal"] = _strip(case["reveal"], ("parts",))
        case["perfect"] = game._perfect(content, final)
        cases.append(case)
    issues = []
    for seed in range(30):
        rng = random.Random(46500 + seed)
        s = AdSettings(situations=5, options=3 if seed % 5 else 2, link_major=seed % 4 != 0, ready_explanations=seed % 3 != 0)
        game = AdGame(s)
        stories = [_ad_story(rng, i) for i in range(10)]
        mystery = rng.choice([None, {"slug": "major-1", "name": "Major 1", "faculty": "health"}])
        day = date(2026, 12, 14 + seed % 7)
        reader = {"stories": stories, "majors": _ad_names(), "mystery": mystery}
        ctx = _Ctx(day, job_stories=lambda r=reader: r)
        if seed % 4 == 0:  # a story the CRM picked for the day though an option still has no explanation
            stories[3]["situations"][seed % 5]["options"][seed % 3]["why"] = ""
            ctx.pick = {"slug": stories[3]["slug"]}
        try:
            content = game.generate(seed * 5 + 2, None, ctx)
        except Exception:
            continue
        now = copy.deepcopy(stories)
        names = _ad_names()
        r = rng.random()
        mine = next(x for x in now if x["slug"] == content["story"]["slug"])
        if r < 0.1:
            now.remove(mine)
        elif r < 0.2:
            mine["intro"] = "Changed intro"
        elif r < 0.3:
            mine["situations"][1]["text"] = "Changed"
        elif r < 0.4:
            mine["situations"][0]["options"][0]["why"] = ""
        elif r < 0.5:
            mine["intro"] = ""
        elif r < 0.58:
            mine["majors"] = ["gone-major"]
        elif r < 0.66:
            mine["level"] = "less_known" if mine["level"] == "well_known" else "well_known"
        elif r < 0.74:
            mine["situations"][2]["options"][1]["tier"] = "best"
        elif r < 0.8:
            mine["interests"] = []
        elif r < 0.86:
            mine["teaser"] = "Changed teaser"
        if seed % 6 == 5:
            mystery = {"slug": "major-2", "name": "Major 2", "faculty": "business"}
        if seed % 7 == 6:
            mystery = None
        issues.append({"content": content, "settings": _ad_settings(s),
                       "bank": {"stories": now, "majors": names, "mystery": mystery},
                       "issues": _issues_of(game.content_issues(content, _Ctx(day, job_stories=lambda b={"stories": now, "majors": names, "mystery": mystery}: b)))})
    return {"plays": cases, "issues": issues}


# -- the places' games (Guess the Place, Lebanon Guessr, Pin It)

from app.games.guess_place.bank import BankPhoto, BankPlace, KINDS as GP_KINDS, PlaceBank
from app.games.guess_place.game import GuessPlace as GpGame
from app.games.guess_place.settings import Settings as GpSettings
from app.games.lebanon_guessr.game import LebanonGuessr as LgGame
from app.games.lebanon_guessr.settings import Settings as LgSettings
from app.games.pin_it.game import PinIt as PiGame
from app.games.pin_it.settings import Settings as PiSettings

_GOVS = ["beirut", "mount_lebanon", "north", "akkar", "bekaa", "baalbek_hermel", "south", "nabatieh"]


def _place_bank(rng, n=28):
    places = []
    for i in range(n):
        geo = (round(rng.uniform(33.1, 34.6), 4), round(rng.uniform(35.2, 36.5), 4)) if i % 9 != 8 else (None, None)
        photos = tuple(BankPhoto(id=f"ph{i}-{k}", path=f"/places/p{i}{k}.jpg", host=rng.choice(["web", "api"]), credit="Credit",
                                 licence="CC0", source_url=rng.choice([None, f"http://x/{i}"]), width=800, height=600) for k in range(1 + i % 2))
        places.append(BankPlace(id=f"pl{i}", slug=f"place-{i}", name=f"Place {i}", governorate=_GOVS[i % 8], kind=GP_KINDS[i % 7],
                                level=("easy", "medium", "hard")[i % 3], lat=geo[0], lng=geo[1], look_alikes=(f"pl{(i + 1) % n}",),
                                fact=rng.choice([None, f"Fact {i}"]), photos=photos, geo_checked=i % 4 != 0))
    return PlaceBank(tuple(places))


def _tap_near(rng, item):
    """A tap near a place: a few metres to a hundred km, or a bad one."""
    r = rng.random()
    if r < 0.08:
        return rng.choice([{"lat": 91, "lng": 0}, {"lat": 0, "lng": 181}, "x", {"lat": True, "lng": 1}, {"lat": 1}, {}, [1, 2]])
    d = rng.choice([0, 0.001, 0.005, 0.02, 0.04, 0.08, 0.2, 0.4, 0.55, 0.8, 1.2])
    lat, lng = item["lat"] + d * rng.choice([-1, 1]), item["lng"] + d * rng.choice([-1, 0, 1]) * 1.2
    if r < 0.15:
        return {"lat": int(round(lat)), "lng": int(round(lng))}
    return {"lat": lat, "lng": lng}


def guess_place_play() -> dict:
    """Guess the Place: whole games through Python's own `move` on days built from a bank of places (choice days and map
    days, `shown`, the three hints, taps from the very spot to a hundred km off, the photo's clock or the game's), what
    `hints.kinds` says at each step, and days checked against the bank as it is now."""
    cases = []
    for seed in range(30):
        rng = random.Random(47000 + seed)
        clock = ("per", "per", "all")[seed % 3]
        s = GpSettings(clock=clock, clock_s=(8, 15, 30)[seed % 3] if clock == "per" else (60, 120, 300)[seed % 3],
                       show_fact=seed % 4 != 1, reveal=("zoom", "full", "blur")[seed % 3], choices=2 + seed % 4,
                       points_right=(120, 0, 1, 300)[seed % 4], speed_bonus_max=(80, 0, 10, 0)[seed % 4], speed_full_s=(3, 0, 5, 2)[seed % 4],
                       map_full_km=(5, 0, 2, 10)[seed % 4], map_zero_km=(60, 20, 8, 100)[seed % 4])
        game = GpGame(s)
        bank = _place_bank(rng)
        day = date(2026, 12, 14 + (seed % 7))
        if seed % 3 == 2:
            day = date(2026, 12, 20)  # a map day
        content = game.generate(seed * 37 + 1, None, _Ctx(day, places=lambda b=bank: b))
        window = s.clock_s * 1000 if clock == "per" else 0

        def answer(state, item, r):
            at = state["at"]
            if r < 0.14:
                return {"type": "shown", "index": rng.choice([at, at, at + 1, None])} if rng.random() < 0.8 else {"type": "shown"}
            if content["answer"] == "map":
                if r < 0.2:
                    return {"tap": None}
                return {"tap": _tap_near(rng, item)}
            wrong = [k for k in range(len(item["choices"])) if k != item["answer"]]
            if r < 0.4:
                return {"choice": item["answer"]}
            if r < 0.65:
                return {"choice": rng.choice(wrong)}
            if r < 0.72:
                return {"choice": None}
            if r < 0.8:
                return {"choice": rng.choice([-1, len(item["choices"]), "1", True, 1.5])}
            return {"choice": rng.choice(item["fifty"] or [0])}

        choose = _picker(rng, content, "photos", window, answer, hints=("region", "fifty", "reveal", "x"))
        case, final = _picks_case(game, content, content, choose, 110, s, hinted=True)
        case["content"], case["settings"] = content, {"clock": s.clock, "clock_s": s.clock_s, "show_fact": s.show_fact, "reveal": s.reveal,
                                                       "photos": s.photos, "points_right": s.points_right, "speed_bonus_max": s.speed_bonus_max,
                                                       "speed_full_s": s.speed_full_s, "map_full_km": s.map_full_km, "map_zero_km": s.map_zero_km}
        del case["puzzle"]
        case["log"] = _log_of(final, ("index", "result", "choice", "tap", "km", "ms"))
        cases.append(case)
    issues = []
    for seed in range(30):
        rng = random.Random(47500 + seed)
        bank = _place_bank(rng)
        game = GpGame(GpSettings())
        day = date(2026, 12, 14 + seed % 7)
        content = game.generate(seed * 3 + 1, None, _Ctx(day, places=lambda b=bank: b))
        now = [p for p in bank.places if rng.random() < 0.92]
        if seed % 3 == 0:
            now = [dataclasses.replace(p, lat=None, lng=None) if rng.random() < 0.3 else p for p in now]
        nb = PlaceBank(tuple(now))
        photos = [{"photo_id": ph.id, "place": p.name, "map_point": p.geo is not None} for p in now for ph in p.photos]
        issues.append({"content": content, "settings": {}, "bank": {"photos": photos},
                       "issues": _issues_of(game.content_issues(content, _Ctx(day, places=lambda b=nb: b))),
                       "relaxed_only": [i for i in _issues_of(game.content_issues(content, _Ctx(day, places=lambda b=PlaceBank(tuple(bank.places)): b))) if i["code"].startswith("relaxed")]})
    return {"plays": cases, "issues": issues}


def lebanon_guessr_play() -> dict:
    """Lebanon Guessr: whole games through Python's own `move` on days built from a bank of places (`shown`, pins from the very
    spot to a hundred km off, the photo's clock and its grace, `next`), and days checked against the bank as it is now."""
    cases = []
    for seed in range(24):
        rng = random.Random(48000 + seed)
        s = LgSettings(clock_s=(10, 20, 30, 60)[seed % 4], points_photo=(200, 0, 1, 500)[seed % 4], full_km=(1, 0, 3, 20)[seed % 4],
                       zero_km=(50, 5, 20, 150)[seed % 4], photos=(3, 5, 8)[seed % 3])
        game = LgGame(s)
        bank = _place_bank(rng)
        content = game.generate(seed * 41 + 3, None, _Ctx(date(2026, 12, 14 + seed % 7), places=lambda b=bank: b))

        def answer(state, item, r):
            at = state["at"]
            if r < 0.14:
                return {"type": "shown", "index": rng.choice([at, at, at + 1, None])}
            if r < 0.22:
                return {"tap": None}
            return {"tap": _tap_near(rng, item)}

        choose = _picker(rng, content, "photos", s.clock_s * 1000, answer)
        case, final = _picks_case(game, content, content, choose, 90, s)
        case["content"], case["settings"] = content, {"clock_s": s.clock_s, "points_photo": s.points_photo, "full_km": s.full_km, "zero_km": s.zero_km}
        del case["puzzle"]
        case["log"] = _log_of(final, ("index", "result", "tap", "km", "ms"))
        cases.append(case)
    issues = []
    for seed in range(24):
        rng = random.Random(48500 + seed)
        bank = _place_bank(rng)
        game = LgGame(LgSettings())
        day = date(2026, 12, 14 + seed % 7)
        content = game.generate(seed * 3 + 1, None, _Ctx(day, places=lambda b=bank: b))
        now = [p for p in bank.places if rng.random() < 0.92]
        if seed % 3 == 0:
            now = [dataclasses.replace(p, lat=None, lng=None) if rng.random() < 0.3 else p for p in now]
        nb = PlaceBank(tuple(now))
        photos = [{"photo_id": ph.id, "place": p.name, "map_point": p.geo is not None} for p in now for ph in p.photos]
        issues.append({"content": content, "settings": {}, "bank": {"photos": photos},
                       "issues": _issues_of(game.content_issues(content, _Ctx(day, places=lambda b=nb: b)))})
    return {"plays": cases, "issues": issues}


def pin_it_play() -> dict:
    """Pin It: whole games through Python's own `move` on days built from a bank of places (taps from the very spot to a hundred
    km off, the place's clock and its grace, the region hint, `next`), what `hints.kinds` says at each step, and days checked
    against the bank as it is now."""
    cases = []
    for seed in range(24):
        rng = random.Random(49000 + seed)
        s = PiSettings(clock_s=(5, 15, 30, 60)[seed % 4], distance_points=(160, 0, 1, 500)[seed % 4], full_km=(3, 0, 1, 20)[seed % 4],
                       zero_km=(40, 5, 20, 150)[seed % 4], speed_bonus_max=(40, 0, 7, 500)[seed % 4], speed_full_s=(3, 0, 10, 60)[seed % 4])
        game = PiGame(s)
        bank = _place_bank(rng)
        content = game.generate(seed * 43 + 1, None, _Ctx(date(2026, 12, 14 + seed % 7), places=lambda b=bank: b))

        def answer(state, item, r):
            if r < 0.12:
                return {"tap": None}
            return {"tap": _tap_near(rng, item)}

        choose = _picker(rng, content, "places", s.clock_s * 1000, answer, hints=("region", "region", "x"))
        case, final = _picks_case(game, content, content, choose, 90, s, hinted=True)
        case["content"], case["settings"] = content, {"clock_s": s.clock_s, "distance_points": s.distance_points, "full_km": s.full_km,
                                                       "zero_km": s.zero_km, "speed_bonus_max": s.speed_bonus_max, "speed_full_s": s.speed_full_s}
        del case["puzzle"]
        case["log"] = _log_of(final, ("index", "result", "tap", "km", "ms"))
        cases.append(case)
    issues = []
    for seed in range(24):
        rng = random.Random(49500 + seed)
        bank = _place_bank(rng)
        game = PiGame(PiSettings())
        day = date(2026, 12, 14 + seed % 7)
        content = game.generate(seed * 3 + 1, None, _Ctx(day, places=lambda b=bank: b))
        now = [p for p in bank.places if rng.random() < 0.92]
        if seed % 3 == 0:
            now = [dataclasses.replace(p, lat=None, lng=None) if rng.random() < 0.3 else p for p in now]
        nb = PlaceBank(tuple(now))
        places = [{"place_id": p.id, "place": p.name, "map_point": p.geo is not None} for p in now]
        issues.append({"content": content, "settings": {}, "bank": {"places": places},
                       "issues": _issues_of(game.content_issues(content, _Ctx(day, places=lambda b=nb: b)))})
    return {"plays": cases, "issues": issues}


# -- Quick-Fire

from app.games.daily_quiz.game import QuickFire as QfGame
from app.games.daily_quiz.settings import DifficultyMix, Settings as QfSettings


def _qf_bank(rng, n=70):
    out = []
    for i in range(n):
        correct = rng.randint(0, 3)
        out.append({"id": f"qf{i}", "category": f"cat{i % 6}", "prompt": f"Question {i}?", "choices": [f"Q{i} option {k}" for k in range(4)],
                    "correct_index": correct, "difficulty": ("easy", "medium", "hard")[i % 3], "keep_order": i % 11 == 0})
    return out


class _Student(_Ctx):
    seed_salt = "salt"


def _qf_engine_settings(s):
    mix = s.difficulty_mix
    return {"clock_mode": s.clock_mode, "time_s": s.time_s, "question_count": s.question_count, "max_per_category": s.max_per_category,
            "difficulty_mix": {"easy": mix.easy, "medium": mix.medium, "hard": mix.hard}}


def daily_quiz_play() -> dict:
    """Quick-Fire: whole games through Python's own `move` on a student's own copy of a day (their questions and choices in
    the order Python's state gave them), right, wrong and timed-out answers around each question's time or the game's,
    `next`, some answered quicker than anyone reads (`timing`); and days checked against the bank as it is now."""
    cases = []
    for seed in range(30):
        rng = random.Random(50000 + seed)
        bot = seed % 5 == 4
        total = seed % 3 == 2
        count = (4, 6, 8)[seed % 3]
        mix = {4: (2, 1, 1), 6: (2, 2, 2), 8: (3, 3, 2)}[count]
        s = QfSettings(question_count=count, clock_mode="total" if total else "per", time_s=(120, 60, 300)[seed % 3] if total else (10, 15, 30)[seed % 3],
                       assignment="own" if seed % 4 == 1 else "same", difficulty_mix=DifficultyMix(easy=mix[0], medium=mix[1], hard=mix[2]),
                       max_per_category=(2, 3, 1)[seed % 3])
        game = QfGame(s)
        bank = _qf_bank(rng)
        ctx = _Student(date(2026, 12, 14 + seed % 7), quiz_questions=lambda b=bank: b)
        content = game.generate(seed * 47 + 2, None, ctx)
        state0 = game.new_state(content, f"student-{seed}", ctx)
        questions = []
        for orig in state0["order"]:
            q, perm = content["questions"][orig], state0["choice_orders"][orig]
            questions.append({**q, "choices": [q["choices"][c] for c in perm], "correct_index": perm.index(q["correct_index"]),
                              "orig": orig, "perm": perm})
        day = {**content, "clock_mode": s.clock_mode, "time_s": s.time_s, "max_per_category": s.max_per_category,
               "difficulty_mix": _qf_engine_settings(s)["difficulty_mix"]}
        window, clock = s.time_s * 1000, [0]

        def choose(state, n):
            clock[0] += rng.randint(40, 300) if bot else rng.randint(200, 3000)
            count_, pos = len(state["order"]), min(state["current"], len(state["order"]) - 1)
            if state["revealing"]:
                if rng.random() < 0.85:
                    clock[0] += rng.choice([0, 300, 5000, 29999, 30000, 45000]) if not bot else 0
                    return {"type": "next"}, clock[0]
                return rng.choice([{"choice": 0}, {"type": "go"}, {}, None]), clock[0]
            if not bot and rng.random() < 0.25:
                near = [window - 1001, window - 1000, window - 999, window, window + 1499, window + 1500, window + 1501, window + 7000]
                clock[0] = max(clock[0], (0 if total else state["shown_at"]) + rng.choice(near))
            orig = state["order"][pos]
            right = state0["choice_orders"][orig].index(content["questions"][orig]["correct_index"])
            r = rng.random() * (0.5 if bot else 1)
            if r < 0.45:
                return {"choice": right}, clock[0]
            if r < 0.7:
                return {"choice": rng.choice([k for k in range(4) if k != right])}, clock[0]
            if r < 0.78:
                return {"choice": None}, clock[0]
            if r < 0.86:
                return {"choice": rng.choice([-1, 4, "1", True, 1.5])}, clock[0]
            if r < 0.93:
                return {"type": "next"}, clock[0]
            return rng.choice([{}, None, "x"]), clock[0]

        class _Fixed(QfGame):  # the student's own state: the order and the choices' orders Python gave them
            def new_state(self, content, profile_id, ctx):
                return copy.deepcopy(state0)

        played, final = _drive(_Fixed(s), content, choose, 70)
        played = _strip(played, ("points", "score"))
        log = []
        for pos in range(len(final["order"])):
            if final["results"][pos] is None:
                continue
            orig, chosen = final["order"][pos], final["answers"][pos]
            log.append({"index": pos, "result": final["results"][pos],
                        "choice": None if chosen is None else state0["choice_orders"][orig].index(chosen), "ms": final["ms"][pos]})
        cases.append({"day": day, "puzzle": {**day, "questions": questions}, "settings": _qf_engine_settings(s), "content": content, "log": log,
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": game.fast_play(final)},
                      "reveal": _strip(game.reveal(content, final), ("points",)), **played})
    issues = []
    for seed in range(30):
        rng = random.Random(50500 + seed)
        bank = _qf_bank(rng, 70 if seed % 3 else 12)
        s = QfSettings(question_count=6, difficulty_mix=DifficultyMix(easy=2, medium=2, hard=2), assignment="own" if seed % 4 == 1 else "same")
        game = QfGame(s)
        day = date(2026, 12, 14 + seed % 7)
        try:
            content = game.generate(seed * 5 + 1, None, _Student(day, quiz_questions=lambda b=bank: b))
        except Exception:
            continue
        now = [dict(q) for q in bank if rng.random() < 0.93]
        for q in now:
            r = rng.random()
            if r < 0.05:
                q["prompt"] += "?"
            elif r < 0.1:
                q["correct_index"] = (q["correct_index"] + 1) % 4
            elif r < 0.14:
                q["difficulty"] = None
            elif r < 0.18:
                q["keep_order"] = not q["keep_order"]
            elif r < 0.22:
                q["choices"] = q["choices"][:3]
        issues.append({"day": {**content, "clock_mode": s.clock_mode, "time_s": s.time_s, "max_per_category": s.max_per_category,
                               "difficulty_mix": _qf_engine_settings(s)["difficulty_mix"]},
                       "content": {"questions": now},
                       "issues": _issues_of(game.content_issues(content, _Student(day, quiz_questions=lambda b=now: b)))})
    return {"plays": cases, "issues": issues}


# -- This or That

from app.games.this_or_that import bank as tt_bank
from app.games.this_or_that.game import ThisOrThat as TotGame
from app.games.this_or_that.settings import Settings as TotSettings


def _tot_cards(rng, per_type=6):
    cards = []
    for t, key in enumerate(tt_bank.TYPE_KEYS):
        for k in range(per_type):
            cards.append({"id": f"c{t}{k}", "emoji": "🔧", "activity": f"Activity {key}{k}", "type": key, "major": f"Major {key}{k}",
                          "themes": rng.sample(list(tt_bank.THEMES), rng.randint(0, 3)), "fact": f"Fact {key}{k}",
                          "answer": rng.random() < 0.5, "explanation": f"Because {key}{k}", "checked": rng.random() < 0.95})
    return cards


def this_or_that_play() -> dict:
    """This or That: whole games through Python's own `move` on days built from a bank of cards (picks, time outs, the fact
    answered right, wrong and late, the beats and banners off the clock, `next`), with the quiz on and off; and days
    checked against the cards as they are now."""
    cases = []
    for seed in range(20):
        rng = random.Random(51000 + seed)
        s = TotSettings(pairs=(3, 5, 12)[seed % 3], choose_s=(3, 8, 20)[seed % 3], quiz_on=seed % 4 != 3, quiz_s=(2, 6, 15)[seed % 3],
                        show_explanation=seed % 5 != 2, no_same_type=seed % 3 != 1, shuffle_sides=seed % 2 == 0)
        game = TotGame(s)
        cards = _tot_cards(rng, 6 if seed % 4 else 2)
        ctx = _Ctx(date(2026, 12, 14 + seed % 7), activity_cards=lambda c=cards: {"cards": c})
        content = game.generate(seed * 53 + 3, None, ctx)
        clock = [0]

        def choose(state, n):
            clock[0] += rng.randint(100, 2500)
            phase, at = state["phase"], state["at"]
            pairs = content["pairs"]
            pair = pairs[min(at, len(pairs) - 1)]
            near = lambda w: [w - 1001, w - 1000, w - 999, w, w + 1499, w + 1500, w + 1501, w + 8000]
            if phase == "choose":
                if rng.random() < 0.25:
                    clock[0] = max(clock[0], state["shown_ms"] + rng.choice(near(s.choose_s * 1000)))
                r = rng.random()
                if r < 0.6:
                    return {"type": "pick", "side": rng.choice([0, 1])}, clock[0]
                if r < 0.72:
                    return {"type": "pick", "side": None}, clock[0]
                if r < 0.82:
                    return {"type": "pick", "side": rng.choice([2, -1, "0", True, 0.5])}, clock[0]
                if r < 0.9:
                    return rng.choice([{"type": "answer", "answer": True}, {"type": "next"}, {"type": "pick"}]), clock[0]
                return rng.choice([{}, None, {"type": "go"}]), clock[0]
            if phase == "quiz":
                entry = state["answers"][-1]
                card = pair["left" if entry["side"] == 0 else "right"]
                if rng.random() < 0.25:
                    clock[0] = max(clock[0], state["quiz_ms"] + rng.choice(near(s.quiz_s * 1000)))
                r = rng.random()
                if r < 0.4:
                    return {"type": "answer", "answer": card["answer"]}, clock[0]
                if r < 0.7:
                    return {"type": "answer", "answer": not card["answer"]}, clock[0]
                if r < 0.8:
                    return {"type": "answer", "answer": None}, clock[0]
                if r < 0.9:
                    return {"type": "answer", "answer": rng.choice(["True", 1, 0, [], "x"])}, clock[0]
                return rng.choice([{"type": "pick", "side": 0}, {"type": "next"}, {"type": "answer"}]), clock[0]
            if phase == "reveal":
                if rng.random() < 0.85:
                    clock[0] += rng.choice([0, 300, 5000, 29999, 30000, 45000])
                    return {"type": "next"}, clock[0]
                return rng.choice([{"type": "pick", "side": 0}, {"type": "answer", "answer": True}, {}]), clock[0]
            return rng.choice([{"type": "next"}, {"type": "pick", "side": 0}, {}]), clock[0]

        played, final = _drive(game, content, choose, 120)
        played = _strip(played, ("points", "score", "bonus"))
        right, wrong, skipped = game._tally(final)
        log = [{"pos": e["pos"], "left": e["left"], "right": e["right"], "side": e["side"], "card": e["card"], "type": e["type"],
                "choose_ms": e["choose_ms"], "result": e["result"], "answer": e.get("answer"), "quiz_ms": e.get("quiz_ms")} for e in final["answers"]]
        cases.append({"puzzle": {**content, "choose_s": s.choose_s, "quiz_on": s.quiz_on, "quiz_s": s.quiz_s, "show_explanation": s.show_explanation,
                                 "no_same_type": s.no_same_type},
                      "log": log, "tally": {"right_ms": right, "wrong": wrong, "skipped": skipped,
                                            "unplayed": max(0, len(content["pairs"]) - len(final["answers"])),
                                            "chosen": sum(1 for e in final["answers"] if e.get("card"))},
                      "reveal": _strip(game.reveal(content, final), ("points", "parts")), **played})
    issues = []
    for seed in range(40):
        rng = random.Random(51500 + seed)
        cards = _tot_cards(rng, 6 if seed % 3 else 1)
        s = TotSettings(pairs=(3, 6, 12)[seed % 3], no_same_type=seed % 4 != 0)
        game = TotGame(s)
        day = date(2026, 12, 14 + seed % 7)
        try:
            content = game.generate(seed * 5 + 1, None, _Ctx(day, activity_cards=lambda c=cards: {"cards": c}))
        except Exception:
            continue
        now = [dict(c) for c in cards if rng.random() < 0.95]
        for c in now:
            r = rng.random()
            if r < 0.04:
                c["fact"] += "!"
            elif r < 0.08:
                c["answer"] = not c["answer"]
            elif r < 0.11:
                c["checked"] = False
        types = tt_bank.word_types()
        if seed % 5 == 4:
            types = [{**t, "name": t["name"] + "s"} for t in types]
        issues.append({"puzzle": {**content, "choose_s": s.choose_s, "quiz_on": s.quiz_on, "quiz_s": s.quiz_s,
                                  "show_explanation": s.show_explanation, "no_same_type": s.no_same_type},
                       "content": {"cards": now, "types": types},
                       "issues": _issues_of(game.content_issues(content, _Ctx(day, activity_cards=lambda c=now, t=types: {"cards": c, "types": t}))),
                       "no_bank": _issues_of(game.content_issues(content, _Ctx(day, activity_cards=lambda c=cards: {"cards": c})))})
    return {"plays": cases, "issues": issues}


# -- Higher or Lower

from app.games.higher_lower import items as hl_items
from app.games.higher_lower.game import HigherLower as HlGame, make_pairs as hl_pairs, gap as hl_gap
from app.games.higher_lower.settings import Settings as HlSettings


def _hl_bank():
    return {"categories": hl_items.categories(),
            "items": {k: [[n, v] for n, v in rows] for k, rows in hl_items.items().items()}}


def higher_lower_play() -> dict:
    """Higher or Lower: whole games through Python's own `move` on pairs Python makes from its themes (right, wrong and timed
    out, the lives, around the pair's time and its grace, with and without a clock), the themes' things to make pairs from,
    and how Python reads each number (`shown`)."""
    cases = []
    cats = ["all", "lebanon", "towers", "mountains", "area", "population", "distance", "elements", "space", "years", "lb_heights", "lb_roads", "lb_years"]
    for seed in range(26):
        rng = random.Random(52000 + seed)
        s = HlSettings(category=cats[seed % len(cats)], rounds=(5, 8, 15, 40)[seed % 4], lives=(1, 3, 5)[seed % 3], time_per=(0, 4, 8, 20)[seed % 4],
                       show_numbers=seed % 3 != 1, closeness=("mixed", "easy", "hard")[seed % 3])
        game = HlGame(s)
        content = game.generate(seed * 59 + 1, None, None)
        used = {p["cat"] for p in content["pairs"]}
        categories = {k: v for k, v in hl_items.categories().items() if k in used}
        window, clock = s.time_per * 1000, [0]

        def choose(state, n):
            clock[0] += rng.randint(200, 3000)
            pairs, at = content["pairs"], state["at"]
            pair = pairs[min(at, len(pairs) - 1)]
            if window and rng.random() < 0.25:
                near = [window - 1001, window - 1000, window - 999, window, window + 1499, window + 1500, window + 1501, window + 7000]
                clock[0] = max(clock[0], state["shown_ms"] + rng.choice(near))
            up = pair["b"][1] > pair["a"][1]
            r = rng.random()
            if r < 0.45:
                return {"index": at, "up": up}, clock[0]
            if r < 0.7:
                return {"index": at, "up": not up}, clock[0]
            if r < 0.8:
                return {"index": at, "up": None}, clock[0]
            if r < 0.86:
                return {"index": at}, clock[0]
            if r < 0.93:
                return {"index": at + rng.choice([-1, 1]), "up": up}, clock[0]
            return rng.choice([{"index": at, "up": "x"}, {"index": "0", "up": True}, {"up": True}, {}, None, {"index": at, "up": 1}]), clock[0]

        played, final = _drive(game, content, choose, 60)
        played = _strip(played, ("points", "score"))
        cases.append({"content": {"categories": categories, "pairs": content["pairs"]},
                      "settings": {"category": s.category, "rounds": s.rounds, "lives": s.lives, "time_per": s.time_per, "show_numbers": s.show_numbers,
                                   "closeness": s.closeness},
                      "log": [{k: e[k] for k in ("index", "up", "result", "ms")} for e in final["answers"]], "lives": final["lives"],
                      "reveal": game.reveal(content, final), **played})
    shown = []
    for key, cat in hl_items.categories().items():
        for name, value in hl_items.items()[key]:
            shown.append({"cat": key, "value": value, "text": hl_items.shown(key, value)})
    for key in ("area", "population", "towers", "years"):  # numbers the data doesn't have: both sides of each rule
        for value in (0.4, 1, 5.5, 33.4, 999.99, 1000, 1001, 1440, 1234567, 999999.5, 1e6, 2.5e6, 17100000, 2007.5, 2008.5, 0.5, 1.5, 2.5, 1125):
            shown.append({"cat": key, "value": value, "text": hl_items.shown(key, value)})
    return {"plays": cases, "bank": _hl_bank(), "shown": shown}


# -- Globle

from app.games.globle.game import Globle as GlGame
from app.games.globle.settings import Settings as GlSettings


def globle_play() -> dict:
    """Globle: whole games through Python's own `move` on days made from its countries (guesses by name, other names and
    typed in other ways, give-ups, refused guesses, `next`, around the game's clock and its grace), with the answer's
    reading `waits` before each step; and the countries to make days from."""
    countries = [{k: c[k] for k in ("name", "capital", "lat", "lon", "continent", "mena", "familiar", "aka")} for c in world_countries()]
    cases = []
    by_name = {c["name"]: c for c in world_countries()}
    regions = ("world", "mena", "europe", "africa", "asia", "americas")
    for seed in range(30):
        rng = random.Random(53000 + seed)
        s = GlSettings(region=regions[seed % 6], rounds=1 + seed % 5, max_guesses=(3, 5, 10, 20)[seed % 4], arrow=seed % 3 != 1, distance=seed % 4 != 2,
                       hint_after=(0, 2, 3, 1)[seed % 4], hint_type=("both", "continent", "letter")[seed % 3], time_limit_s=(60, 120, 300, 900)[seed % 4],
                       familiar_only=seed % 5 != 3)
        game = GlGame(s)
        content = game.generate(seed * 61 + 5, None, None)
        pool = [c for c in world_countries() if c["name"] in {x["name"] for x in countries} and game_in_region(c, content["region"])]
        limit, clock, waits = s.time_limit_s * 1000, [0], []

        def choose(state, n):
            clock[0] += rng.randint(100, 4000)
            if rng.random() < 0.03:
                clock[0] = max(clock[0], limit + rng.choice([-2001, -1, 0, 1499, 1500, 1501, 5000]))
            r_, over = state["round"], state["over_ms"]
            target = content["targets"][min(r_, len(content["targets"]) - 1)]
            r = rng.random()
            if over is not None:
                if r < 0.8:
                    clock[0] += rng.choice([0, 400, 6000, 29999, 30000, 45000])
                    return {"type": "next"}, clock[0]
                return rng.choice([{"round": r_, "guess": target}, {"round": r_, "give_up": True}, {}]), clock[0]
            if r < 0.04:
                return {"type": "next"}, clock[0]
            if r < 0.1:
                return {"round": r_, "give_up": True}, clock[0]
            if r < 0.16:
                return {"round": r_ + rng.choice([-1, 1]), "guess": target}, clock[0]
            if r < 0.24:
                return {"round": r_, "guess": rng.choice(["Atlantis", "", "x" * 81, None, 5, "Kingdom of Nowhere"])}, clock[0]
            if r < 0.3 and state["guesses"]:
                return {"round": r_, "guess": rng.choice(state["guesses"])}, clock[0]
            c = by_name[target] if r < 0.5 else rng.choice(pool)
            name = rng.choice([c["name"], c["name"].upper(), c["name"].lower(), " " + c["name"] + " ", *c["aka"], c["name"].replace("é", "e").replace("ô", "o")])
            return {"round": r_, "guess": name}, clock[0]

        def watched(state, n):
            out = choose(state, n)
            waits.append(game.waiting_ms(content, state, out[1]))
            return out

        played, final = _drive(game, content, watched, 150)
        played = _strip(played, ("points", "score"))
        _attach(played, "waits", waits)
        cases.append({"content": content, "settings": {"region": s.region, "familiar_only": s.familiar_only, "rounds": s.rounds, "max_guesses": s.max_guesses,
                                                       "arrow": s.arrow, "distance": s.distance, "hint_after": s.hint_after, "hint_type": s.hint_type,
                                                       "time_limit_s": s.time_limit_s},
                      "rounds": final["rounds"], "reveal": _strip(game.reveal(content, final), ("points",)), **played})
    return {"plays": cases, "countries": countries}


def game_in_region(country, region):
    from app.games.globle.game import in_region
    return in_region(country, region)


# -- Spot the Difference

from app.games.spot_difference.game import SpotDifference as SdGame
from app.games.spot_difference.settings import Settings as SdSettings


def spot_difference_play() -> dict:
    """Spot the Difference: whole games through Python's own `move` on grids Python makes (changes found and missed, taps
    already found, refused cells, the clock and its grace), some played too fast for a person (`timing`); and grids
    checked for a change that doesn't show."""
    cases = []
    for seed in range(20):
        rng = random.Random(54000 + seed)
        bot = seed % 5 == 4
        s = SdSettings(time_limit_s=(20, 60, 120)[seed % 3], size=4 + seed % 5, diffs=(3, 5, 12)[seed % 3], missing=seed % 4 != 1, rotated=seed % 3 != 1,
                       recoloured=seed % 5 != 2, hard=seed % 4 == 3)
        game = SdGame(s)
        content = game.generate(seed * 67 + 9, None, None)
        diffs = [d["at"] for d in content["diffs"]]
        limit, clock = s.time_limit_s * 1000, [0]

        def choose(state, n):
            clock[0] += rng.randint(20, 140) if bot else rng.randint(300, 4000)
            if not bot and rng.random() < 0.04:
                clock[0] = max(clock[0], limit + rng.choice([-1, 0, 1499, 1500, 1501, 4000]))
            cells = content["size"] ** 2
            left = [d for d in diffs if d not in state["found"]]
            r = rng.random() * (0.3 if bot else 1)
            if r < 0.45 and left:
                return {"tap": rng.choice(left)}, clock[0]
            if r < 0.6:
                return {"tap": rng.randrange(cells)}, clock[0]
            if r < 0.7 and state["found"]:
                return {"tap": rng.choice(state["found"])}, clock[0]
            if r < 0.8:
                return {"tap": rng.choice([-1, cells, "1", True, None, 1.5])}, clock[0]
            return rng.choice([{}, None, {"tap": 0, "x": 1}]), clock[0]

        played, final = _drive(game, content, choose, 90)
        played = _strip(played, ("points", "score"))
        cases.append({"puzzle": {**content, "time_limit_s": s.time_limit_s},
                      "settings": {"time_limit_s": s.time_limit_s, "size": s.size, "diffs": s.diffs, "missing": s.missing, "rotated": s.rotated,
                                   "recoloured": s.recoloured, "hard": s.hard},
                      "result": {k: final[k] for k in ("found", "wrong", "end", "end_ms", "at_ms")},
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": game.fast_play(final)},
                      "reveal": game.reveal(content, final), **played})
    issues = []
    for seed in range(12):
        s = SdSettings()
        game = SdGame(s)
        content = game.generate(seed, None, None)
        if seed % 2:
            top, bottom = content["top"], [dict(i) for i in content["bottom"]]
            bottom[content["diffs"][0]["at"]] = dict(top[content["diffs"][0]["at"]])
            content = {**content, "bottom": bottom}
        issues.append({"puzzle": {**content, "time_limit_s": 60}, "issues": _issues_of(game.content_issues(content, None))})
    return {"plays": cases, "issues": issues}


# -- Study Groups

from app.games.groups.game import StudyGroups as GrGame
from app.games.groups.puzzles import BankPuzzle, Group as GrGroup, Herring as GrHerring, PuzzleBank
from app.games.groups.settings import Settings as GrSettings


def _gr_puzzle(rng, i):
    groups = tuple(GrGroup(f"Group {i}.{g}", g + 1, tuple(f"{chr(65 + g)}{chr(65 + k)}{i:02d}" for k in range(4)),
                           rng.choice([None, f"Fact {i}.{g}"]), "hidden" if g == 3 else None) for g in range(4))
    herrings = tuple(GrHerring(groups[g].words[0], rng.choice([l for l in (1, 2, 3, 4) if l != g + 1])) for g in rng.sample(range(4), rng.randint(0, 3)))
    return BankPuzzle(id=f"gp{i}", groups=groups, tag=rng.choice(["school", "lebanon", "prom", "everyday", "sport"]), herrings=herrings,
                      theme=rng.choice([None, "school", "sport"]), theme2=rng.choice([None, "food"]), last_used=None)


def _gr_bank_json(p):
    return {"id": p.id, "groups": [{"name": g.name, "level": g.level, "words": list(g.words), "fact": g.fact, "kind": g.kind} for g in p.groups],
            "herrings": [{"word": h.word, "looks_like": h.looks_like} for h in p.herrings], "theme": p.theme, "theme2": p.theme2}


def groups_play() -> dict:
    """Study Groups: whole games through Python's own `move` on days built from a bank of puzzles (right fours, wrong ones, one
    away, repeats, refused picks, the three hints with the tiles picked), what `hints.kinds` says at each step, and days
    checked against the puzzle as it is now."""
    cases = []
    for seed in range(30):
        rng = random.Random(55000 + seed)
        s = GrSettings(mistakes_allowed=(1, 3, 4, 8)[seed % 4], one_away=seed % 2 == 0, repeat_free=seed % 3 != 1, level_colours=seed % 5 != 3,
                       show_facts=seed % 4 != 2, hints_after_s=0, hints_max=(1, 2, 3)[seed % 3],
                       hints=hint_rows(("topic", 40, True), ("word", 60, True), ("herring", 80, True)))
        game = GrGame(s)
        bank = PuzzleBank(tuple(_gr_puzzle(rng, i) for i in range(10)))
        extra = {"theme_mix": lambda: {"school": 50, "sport": 50}} if seed % 3 == 2 else {}
        day = date(2026, 12, 14 + seed % 7)
        content = game.generate(seed * 71 + 3, None, _Ctx(day, group_puzzles=lambda b=bank: b, **extra))
        clock = [0]

        def choose(state, n):
            clock[0] += rng.randint(200, 4000)
            groups, tiles = content["groups"], content["tiles"]
            left = [g for g in range(len(groups)) if g not in state["found"]]
            r = rng.random()
            if r < 0.14:
                return {"__hint": rng.choice(["topic", "word", "herring"]),
                        **rng.choice([{}, {"selected": rng.sample(range(len(tiles)), rng.randint(0, 5))}, {"selected": "x"}])}, clock[0]
            if r < 0.5 and left:
                return {"tiles": rng.sample(groups[rng.choice(left)]["tiles"], 4)}, clock[0]
            if r < 0.62 and left:
                g = rng.choice(left)
                other = rng.choice([t for t in range(len(tiles)) if t not in groups[g]["tiles"]])
                return {"tiles": rng.sample(groups[g]["tiles"], 3) + [other]}, clock[0]
            if r < 0.72 and state["guesses"]:
                return {"tiles": rng.sample(rng.choice(state["guesses"]), 4)}, clock[0]
            if r < 0.86:
                return {"tiles": rng.sample(range(len(tiles)), 4)}, clock[0]
            return rng.choice([{"tiles": [0, 1, 2]}, {"tiles": [0, 0, 1, 2]}, {"tiles": [0, 1, 2, 3, 4]}, {"tiles": [-1, 1, 2, 3]},
                               {"tiles": [0, 1, 2, len(tiles)]}, {"tiles": "0123"}, {"tiles": [True, 1, 2, 3]}, {}, None]), clock[0]

        watched = []
        played, final = _drive(game, content, _hints_watch(game, content, watched)(choose), 80)
        _attach(played, "hints_now", watched, lambda kinds: {"max": s.hints_max, "kinds": kinds})
        cases.append({"content": content, "settings": {"mistakes_allowed": s.mistakes_allowed, "one_away": s.one_away, "repeat_free": s.repeat_free,
                                                       "level_colours": s.level_colours, "show_facts": s.show_facts},
                      "result": {"found": [content["groups"][g]["level"] for g in final["found"]], "mistakes": final["mistakes"],
                                 "done_ms": final["done_ms"], "hints": len(final.get("hints", []))},
                      "reveal": game.reveal(content, final), **played})
    issues = []
    ported = {"puzzle_gone", "puzzle_changed", "no_theme", "other_theme"}
    for seed in range(40):
        rng = random.Random(55500 + seed)
        puzzles = [_gr_puzzle(rng, i) for i in range(8)]
        bank = PuzzleBank(tuple(puzzles))
        s = GrSettings(hints_after_s=0)
        game = GrGame(s)
        day = date(2026, 12, 14 + seed % 7)
        extra = {"theme_mix": lambda: {"school": 50, "sport": 50}} if seed % 2 else {}
        content = game.generate(seed * 7 + 1, None, _Ctx(day, group_puzzles=lambda b=bank: b, **extra))
        mine = next(p for p in puzzles if p.id == content["puzzle_id"])
        now = mine
        r = rng.random()
        if r < 0.12:
            now = None
        elif r < 0.3:
            g = list(mine.groups)
            g[0] = GrGroup(g[0].name + "!", g[0].level, g[0].words, g[0].fact, g[0].kind)
            now = dataclasses.replace(mine, groups=tuple(g))
        elif r < 0.4:
            now = dataclasses.replace(mine, herrings=mine.herrings[:-1] if mine.herrings else (GrHerring(mine.groups[0].words[0], 2),))
        elif r < 0.55:
            now = dataclasses.replace(mine, theme=rng.choice([None, "other"]))
        elif r < 0.6:
            g = list(mine.groups)
            g[1] = GrGroup(g[1].name, g[1].level, g[1].words, "A new fact", g[1].kind)
            now = dataclasses.replace(mine, groups=tuple(g))
        new_bank = PuzzleBank(tuple(p for p in puzzles if p.id != mine.id) + ((now,) if now else ()))
        found = [i for i in _issues_of(game.content_issues(content, _Ctx(day, group_puzzles=lambda b=new_bank: b, **extra))) if i["code"] in ported]
        issues.append({"content": content, "settings": {}, "bank": {"puzzle": _gr_bank_json(now) if now else None}, "issues": found})
    return {"plays": cases, "issues": issues}


# -- Guess the Major

from app.games.guess_major.game import GuessMajor as GmGame
from app.games.guess_major.settings import FacultyClue, NumberClue, PlaceClue, Settings as GmSettings
from app.games.settings_kit import hint_rows

_GM_FACULTIES = ["engineering", "health", "business", "arts_design", "sciences", "computing", "social_law", "education", "hospitality", "agriculture"]
_GM_PLACES = ["office", "lab", "hospital", "site", "studio", "school", "court", "hotel", "pharmacy"]


def _gm_major(rng, i, twin_of=None):
    major = {"slug": f"major-{i}", "name": f"Major {i}", "faculty": rng.choice(_GM_FACULTIES), "level": rng.choice(["popular", "less_known"]),
             "years": rng.randint(2, 6), "math": rng.randint(1, 5), "main_place": rng.choice(_GM_PLACES),
             "other_places": rng.sample(_GM_PLACES, rng.randint(0, 2)), "creativity": rng.randint(1, 5), "people": rng.randint(1, 5),
             "interests": ["R", "I"], "subjects": ["S1", "S2", "S3"], "typical_day": f"A day in {i}", "jobs": rng.choice([[], [f"Job {i}", "Other"]]),
             "famous_graduate": rng.choice([None, f"Famous {i}"]), "universities": ["LU"]}
    if twin_of:
        major.update({k: twin_of[k] for k in ("faculty", "years", "math", "main_place", "other_places", "creativity", "people")})
    if rng.random() < 0.08:
        major["math"] = None
    if rng.random() < 0.08:
        major["typical_day"] = ""
    return major


def _gm_bank(rng, n=24):
    majors = [_gm_major(rng, i) for i in range(n)]
    majors[n - 1] = _gm_major(rng, n - 1, twin_of=majors[0])
    return majors


def guess_major_play() -> dict:
    """Guess the Major: whole games through Python's own `move` on days built from a bank of majors (guesses by name, slug
    and in other ways, repeats, unknown majors, the boxes against the mystery with the clue settings), the four hints,
    what `hints.kinds` says at each step, and days checked against the bank as it is now."""
    cases = []
    for seed in range(20):
        rng = random.Random(56000 + seed)
        s = GmSettings(tries=(3, 5, 8)[seed % 3], clue_faculty=FacultyClue(on=seed % 7 != 3, orange=("related", "never")[seed % 2]),
                       clue_years=NumberClue(on=seed % 5 != 1, close_within=1 + seed % 3), clue_math=NumberClue(on=True, close_within=1 + seed % 2),
                       clue_place=PlaceClue(on=seed % 6 != 2, orange=("shares", "never")[seed % 3 == 1]), clue_creativity=NumberClue(on=seed % 4 != 2, close_within=1),
                       clue_people=NumberClue(on=True, close_within=1 + seed % 3), disc_subjects=seed % 3 != 1, disc_jobs=seed % 4 != 3,
                       hints=hint_rows(("day", 60, True), ("famous", 80, True), ("job", 100, True), ("letter", 50, True)), hints_from_try=1,
                       hints_max=(1, 2, 4)[seed % 3])
        game = GmGame(s)
        bank = _gm_bank(rng)
        day = date(2026, 12, 14 + seed % 7)
        content = game.generate(seed * 73 + 2, None, _Ctx(day, majors=lambda b=bank: b))
        names = [m["name"] for m in content["majors"]]
        clock = [0]

        def choose(state, n):
            clock[0] += rng.randint(500, 9000)
            r = rng.random()
            if r < 0.14:
                return {"__hint": rng.choice(["day", "famous", "job", "letter", "x"]), **rng.choice([{}, {"x": 1}])}, clock[0]
            if r < 0.3:
                pick = content["mystery"]
            else:
                pick = rng.choice(content["majors"])
            if r < 0.5:
                return {"guess": pick["name"]}, clock[0]
            if r < 0.62:
                return {"guess": pick["name"].upper()}, clock[0]
            if r < 0.7:
                return {"guess": pick["slug"]}, clock[0]
            if r < 0.78 and state["guesses"]:
                return {"guess": state["guesses"][0]}, clock[0]
            if r < 0.86:
                return {"guess": "  " + pick["name"].lower() + " "}, clock[0]
            return rng.choice([{"guess": "Nothing"}, {"guess": ""}, {"guess": None}, {"guess": 5}, {"guess": "x" * 201}, {}, None]), clock[0]

        watched = []
        played, final = _drive(game, content, _hints_watch(game, content, watched)(choose), 70)
        _attach(played, "hints_now", watched, lambda kinds: {"max": s.hints_max, "kinds": kinds})
        rows = game._rows(content, final)
        cases.append({"content": content, "settings": json.loads(s.model_dump_json(include={"tries", "clue_faculty", "clue_years", "clue_math", "clue_place",
                                                                                        "clue_creativity", "clue_people", "disc_subjects", "disc_jobs", "hints"})),
                      "result": {"found": final["found"], "tries": len(final["guesses"]), "found_ms": final.get("found_ms"),
                                 "rows": [{"greens": sum(b["mark"] == "same" for b in r["boxes"]), "oranges": sum(b["mark"] == "close" for b in r["boxes"])} for r in rows],
                                 "hints": len(final.get("hints", []))},
                      "reveal": _strip(game.reveal(content, final), ("parts",)), **played})
    issues = []
    for seed in range(40):
        rng = random.Random(56500 + seed)
        bank = _gm_bank(rng)
        s = GmSettings(hints=hint_rows(("day", 60, True), ("famous", 80, seed % 3 != 0), ("job", 100, seed % 4 != 0), ("letter", 50, False)))
        game = GmGame(s)
        day = date(2026, 12, 14 + seed % 7)
        content = game.generate(seed * 7 + 1, None, _Ctx(day, majors=lambda b=bank: b))
        now = [dict(m) for m in bank]
        mine = next(m for m in now if m["slug"] == content["mystery"]["slug"])
        r = rng.random()
        if r < 0.1:
            now.remove(mine)
        elif r < 0.2:
            mine["typical_day"] = "A changed day"
        elif r < 0.28:
            mine["famous_graduate"] = None
        elif r < 0.36:
            now.append(_gm_major(rng, 99))
        elif r < 0.44:
            mine["subjects"] = ["S1"]
        elif r < 0.5:
            mine["jobs"] = []
        elif r < 0.58:
            other = rng.choice([m for m in now if m is not mine])
            other.update({k: mine[k] for k in ("faculty", "years", "math", "main_place", "other_places", "creativity", "people")})
        elif r < 0.64:
            mine["level"] = "less_known" if mine["level"] == "popular" else "popular"
        issues.append({"content": content, "settings": json.loads(s.model_dump_json(include={"tries", "clue_faculty", "clue_years", "clue_math", "clue_place",
                                                                                        "clue_creativity", "clue_people", "hints"})),
                       "bank": {"majors": now},
                       "issues": _issues_of(game.content_issues(content, _Ctx(day, majors=lambda b=now: b)))})
    return {"plays": cases, "issues": issues}


# -- Mystery Word (La Promo's word_of_the_day)

from app.games.word_of_the_day import game as wd_game
from app.games.word_of_the_day.game import MysteryWord as MwGame, greens as wd_greens, load_dictionary as wd_dictionary, yellow_letters as wd_yellows
from app.games.word_of_the_day.settings import Settings as MwSettings
from app.models.enums import DEFAULT_LEVEL

_ANSWER_WORDS: list = []


def _mw_bank(rng, length, n=20):
    words = sorted(wd_dictionary(length))
    chosen = rng.sample(words, n)
    while len(chosen) < n + 2:  # words of the bank that are in no dictionary
        made = "".join(rng.choice("abcdefghijklmnopqrstuvwxyz") for _ in range(length))
        if made not in wd_dictionary(length) and made not in chosen:
            chosen.append(made)
    return [{"word": w, "topic": rng.choice([None, "Food", "Places"]), "emoji": rng.choice([None, "🍕"]), "riddle": rng.choice([None, f"Riddle {w}"])}
            for w in chosen]


class _WordsCtx(_Ctx):
    def __init__(self, day, bank, used=None, **kw):
        super().__init__(day, **kw)
        self._bank, self._used = bank, used or {}

    def answer_bank(self, level):
        return self._bank

    def answer_words(self, level):
        return [e["word"] for e in self._bank]

    def other_days(self, key, first, last):
        return {d: {"word": w} for w, d in self._used.items()}


def word_of_the_day_play() -> dict:
    """Mystery Word: whole games through Python's own `move` on days built from a bank of words (the word, dictionary words
    near it, the bank's words, refused guesses, the five hints in order), what `hints.kinds` says at each step; and days
    checked against the bank as it is now. The dictionaries are Python's, once for the whole file."""
    dictionary = {str(n): sorted(wd_dictionary(n)) for n in (5, 6)}
    cases = []
    for seed in range(40):
        rng = random.Random(57000 + seed)
        length = 5 + seed % 2
        s = MwSettings(word_length=length, tries=(3, 6, 8)[seed % 3], keep_green=seed % 3 != 1, show_yellow=seed % 4 != 2,
                       hints=hint_rows(("topic", 50, True), ("emoji", 75, True), ("riddle", 100, True), ("place_letter", 150, True), ("clear_keyboard", 75, True)),
                       hints_from_try=1, hints_max=(2, 3, 5)[seed % 3])
        game = MwGame(s)
        bank = _mw_bank(rng, length)
        # the bank's words that are in no dictionary, as far as a guess goes
        extra_words = [e["word"] for e in bank if e["word"] not in wd_dictionary(length)]
        day = date(2026, 12, 14 + seed % 7)
        ctx = _WordsCtx(day, bank)
        content = game.generate(seed * 79 + 1, None, ctx)
        word = content["word"]
        dic = sorted(wd_dictionary(length))
        near = [w for w in dic if sum(a == b for a, b in zip(w, word)) >= 2 or len(set(w) & set(word)) >= 3][:300]
        clock = [0]

        def choose(state, n):
            clock[0] += rng.randint(500, 9000)
            r = rng.random()
            if r < 0.22:
                return {"__hint": rng.choice(["topic", "emoji", "riddle", "place_letter", "clear_keyboard", "x"])}, clock[0]
            if r < 0.34:
                return {"guess": word}, clock[0]
            if r < 0.7:
                return {"guess": rng.choice(near or dic)}, clock[0]
            if r < 0.8:
                return {"guess": rng.choice(dic)}, clock[0]
            if r < 0.86:
                return {"guess": rng.choice(extra_words)}, clock[0]
            made_up = "".join(rng.choice("abcdefghijklmnopqrstuvwxyz") for _ in range(length))
            return {"guess": rng.choice(["abc", made_up, made_up, made_up, "x" * length, word.upper(), " " + word + " ", "a1b2c"[:length], "é" * length, "", None, 12345, word + "s",
                                          word[:-1]])}, clock[0]

        watched = []
        _ANSWER_WORDS[:] = [e["word"] for e in bank]
        played, final = _drive(game, content, _hints_watch(game, content, watched)(choose), 90)
        _attach(played, "hints_now", watched, lambda kinds: {"max": s.hints_max, "kinds": kinds})
        cases.append({"content": {**content, "extra": extra_words, "length_key": str(length)},
                      "settings": {"keep_green": s.keep_green, "show_yellow": s.show_yellow},
                      "result": {"solved": final["solved"], "tries": len(final["guesses"]), "found_ms": final.get("found_ms"),
                                 "greens": len(wd_greens(final)), "yellows": len(wd_yellows(final)), "hints": len(final.get("hints", []))},
                      "reveal": _strip(game.reveal(content, final), ("parts",)), **played})
    issues = []
    for seed in range(40):
        rng = random.Random(57500 + seed)
        length = 5 + seed % 2
        bank = _mw_bank(rng, length, 14)
        s = MwSettings(word_length=length)
        game = MwGame(s)
        day = date(2026, 12, 14 + seed % 7)
        picked = seed % 5 == 4
        ctx = _WordsCtx(day, bank)
        if picked:
            ctx.pick = {"word": rng.choice(bank)["word"]}
        content = game.generate(seed * 5 + 1, None, ctx)
        now = [dict(e) for e in bank if rng.random() < 0.93]
        r = rng.random()
        mine = next((e for e in now if e["word"] == content["word"]), None)
        if mine is not None:
            if r < 0.15:
                mine["topic"] = "Changed"
            elif r < 0.25:
                mine["riddle"] = None
        used = {}
        if rng.random() < 0.4:
            used[content["word"]] = date(2026, 12, 1 + rng.randint(0, 9))
        for e in rng.sample(now, min(3, len(now))):
            if e["word"] != content["word"] and rng.random() < 0.5:
                used[e["word"]] = date(2026, 11, 20)
        ctx2 = _WordsCtx(day, now, used)
        issues.append({"content": {**content, "length_key": str(length)}, "settings": {},
                       "bank": {"words": now, "used": {w: f"{d.day} {d:%b %Y}" for w, d in used.items()}},
                       "issues": _issues_of(game.content_issues(content, ctx2))})
    return {"plays": cases, "issues": issues, "dictionary": dictionary}


# ---------------------------------------------------------------- La Promo's own games, in the engine's shape (batch 5a)
from app.games.tube_sort.game import TubeSort, solve as tube_solve
from app.games.tube_sort.settings import Settings as TubeSettings, TubeLevel
from app.games.light_up.game import LightUp, MS_PER_CELL as LU_MS
from app.games.light_up.settings import Settings as LuSettings
from app.games.trail.game import Trail, _common_start as trail_common
from app.games.trail.settings import Settings as TrailSettings, DEFAULT_WEEK as TRAIL_WEEK
from app.games.safe_sweep.game import SafeSweep
from app.games.safe_sweep.settings import Settings as SweepSettings
from app.games.mini_golf.game import MiniGolf
from app.games.mini_golf.settings import Settings as GolfSettings
from app.games.mini_golf.course import find_ace as golf_ace
from app.games.settings_kit import hint_rows


def _few(rng: random.Random, rows: list, keep: int) -> list:
    """At most `keep` of the rows, in their order, drawn by the seed (a fixture that stays small)."""
    if len(rows) <= keep:
        return rows
    chosen = set(rng.sample(range(len(rows)), keep))
    return [row for i, row in enumerate(rows) if i in chosen]


def _all_hints(*keys, cost=5):
    return hint_rows(*((k, cost, True) for k in keys))


def _tools(value):
    """JSON as the wire has it (tuples are lists, keys are texts)."""
    return json.loads(json.dumps(value))


def _jump(rng: random.Random, clock: list, lo: int, hi: int) -> int:
    clock[0] += rng.randint(lo, hi)
    return clock[0]


def tube_sort_play() -> dict:
    """Tube Sort: whole days played through Python's own `move` (a level's pours at a time), and the solver."""
    cases = []
    for seed in range(18):
        rng = random.Random(7000 + seed)
        rows = tuple(TubeLevel(colors=rng.randint(2, 7), fast_s=rng.randint(5, 40)) for _ in range(1 + seed % 5))
        game = TubeSort(TubeSettings(levels=rows))
        content = game.generate(seed * 13 + 1, None, None)
        clock = [0]

        def choose(state, n):
            index = min(state["level"], len(content["levels"]) - 1)
            level = content["levels"][index]
            at = _jump(rng, clock, 500, 9000)
            r = rng.random()
            tubes = len(level["tubes"])
            if r < 0.55:
                return {"level": index, "pours": level["solution"]}, at
            if r < 0.63:
                return {"level": index, "pours": []}, at
            if r < 0.7:
                return {"level": index, "pours": [[tubes - 1, 0]]}, at
            if r < 0.76:
                return {"level": index + rng.choice([-1, 1, 5]), "pours": level["solution"]}, at
            if r < 0.86:
                return {"level": index, "pours": rng.choice([[[0]], [[0, tubes]], [[0, 1, 2]], "x", [[0, True]], [[-1, 0]],
                                                              [[0, 1]] * 1001, None])}, at
            return rng.choice([{}, None, {"level": "0"}, {"level": True, "pours": []}, {"pours": level["solution"]}]), at

        played, final = _drive(game, content, choose, 40)
        played = _strip(played, ("points", "total"))
        solved = [tube_solve(lv["tubes"], 200000) for lv in content["levels"]]
        cases.append({"puzzle": content, "settings": _tools({"levels": [r.model_dump() for r in rows]}),
                      "done": final["done"], "reveal": game.reveal(content, final),
                      "solved": [{"solution": s, "positions": used} for s, used in solved], **played})
    return {"plays": cases}


def _light_row(game, content, answers):
    n, cells = content["size"], content["cells"]
    valid = isinstance(answers, list) and game._bulbs(content, answers) is not None
    bulbs = game._bulbs(content, answers) or set()
    solved = bool(bulbs) and is_solved(n, cells, bulbs)
    solution = set(content["solution"])
    placed = {k for k in bulbs if cells[k] == WHITE}
    right = len(placed & solution)
    return {"answers": answers, "expect": {"valid": valid, "solved": solved, "right": right, "wrong": len(placed) - right,
                                           "need": len(solution), "bulbs": len(bulbs)}}


def light_up_play() -> dict:
    cases = []
    for seed in range(24):
        rng = random.Random(7100 + seed)
        settings = LuSettings(size=5 + seed % 6, density_pct=rng.choice([10, 20, 30]), numbered_pct=rng.choice([0, 50, 100]),
                              symmetric=seed % 2 == 0)
        game = LightUp(settings)
        content = game.generate(seed * 31 + 3, None, None)
        n, cells = content["size"], content["cells"]
        sol = content["solution"]
        whites = [k for k, v in enumerate(cells) if v == WHITE]
        blacks = [k for k, v in enumerate(cells) if v != WHITE]
        answers = [sol, sol[:-1], [], list(reversed(sol)), [*sol, sol[0]], sol[1:] + [rng.choice(whites)], whites,
                   [rng.choice(whites)], rng.sample(whites, min(len(whites), 3)), [-1], [n * n], [0.5], [True],
                   ["1"], None, "abc", {"a": 1}, [*sol, None]]
        if blacks:
            answers.append([*sol, rng.choice(blacks)])
        for _ in range(6):
            answers.append(rng.sample(whites, rng.randint(1, len(whites))))
        puzzle = {**content}
        cases.append({"puzzle": puzzle, "settings": {"size": settings.size, "density_pct": settings.density_pct,
                                                     "numbered_pct": settings.numbered_pct, "symmetric": settings.symmetric},
                      "view": game.public_view(content, {}), "reveal": game.reveal(content, {}),
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": {}},
                      "issues": _issues_of(game.content_issues(content, None)),
                      "marked": [_light_row(game, content, a) for a in answers],
                      "solve": list(count_solutions(n, cells))})
    # a day that fell back to a plain board
    fallback = {"size": 5, "cells": [-1] * 25, "solution": [0], "fallback": True}
    game = LightUp(LuSettings())
    cases.append({"puzzle": fallback, "settings": None, "view": game.public_view(fallback, {}),
                  "reveal": game.reveal(fallback, {}), "timing": {"min_time_ms": game.min_time_ms(fallback), "fast_play": {}},
                  "issues": _issues_of(game.content_issues(fallback, None)), "marked": [], "solve": None})
    return {"plays": cases}


def _trail_row(game, content, answers):
    line = game._line(content, kit.answers_list(answers))
    is_line = isinstance(answers, list) and line is not None
    line = line or []
    solved = trail_solved(content, line)
    reached = None if solved or not line else numbers_reached(content, line)
    return {"answers": answers, "expect": {"valid": is_line, "solved": solved, "reached": reached,
                                           "numbers": len(content["numbers"]), "cells": len(line)}}


def _hint_runs(game, content, runs, settings_hints_max=2):
    """Hints asked in turn on a submit game (each `(key, request, clock)`), through Python's own `ask` rules: the hint
    given (or that it was refused), and what `hints.kinds` says before each."""
    state, out = {}, []
    for key, request, ms in runs:
        kinds = [{"key": k.key, "state": k.state, "why": k.why} for k in hint_rules.kinds(game, content, state, ms)]
        rec = {"key": key, "request": request, "ms": ms,
               "hints_now": {"max": settings_hints_max, "kinds": kinds}, "state": _tools(state)}
        try:
            if game.hint_unavailable(content, state, key) is not None or game.hint_lock(content, state, ms) is not None:
                raise MoveError("unavailable")
            hint = game.give_hint(content, state, key, request, None)
        except MoveError:
            rec["error"] = True
            out.append(rec)
            continue
        state = hint_rules.recorded(state, {"key": key, "cost": 7, "at_ms": ms, "hint": hint})
        rec["given"] = hint
        rec["state_after"] = _tools(state)
        out.append(rec)
    return out


def trail_play() -> dict:
    cases = []
    for seed in range(20):
        rng = random.Random(7200 + seed)
        game = Trail(TrailSettings(hints=_all_hints("next_step", "show_turn", "check_line"), hints_after_s=0, hints_max=3))
        content = game.generate(seed * 7 + 2, None, _Ctx(date(2026, 12, 14 + seed % 7)))
        sol, n = content["solution"], content["size"]
        cells = n * n
        answers = [sol, sol[:-1], sol[:3], [sol[0]], [], list(reversed(sol)), sol[:4] + sol[5:], [*sol, sol[0]],
                   sol[:-2] + [sol[-1], sol[-2]], rng.sample(range(cells), cells), [-1], [cells], [0.5], [True], None,
                   "abc", {"a": 1}, [*sol[: len(sol) // 2], sol[-1]]]
        tries = [(s, {"answer": a}) for s in ("next_step", "show_turn", "check_line")
                 for a in (sol[:1], sol[:2], sol[:5], sol[:3] + [sol[-1]], [], sol, [sol[1]], sol[::-1], "x", None)]
        runs = [(k, req, 40_000 + 100 * i) for i, (k, req) in enumerate(tries)]
        for k in ("next_step", "show_turn", "check_line"):
            runs.append((k, {"answer": sol[:2]}, 90_000))
        rng.shuffle(runs)
        runs = runs[:22]
        cases.append({"puzzle": content, "view": game.public_view(content, {}), "reveal": game.reveal(content, {}),
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": {}},
                      "issues": _issues_of(game.content_issues(content, None)),
                      "marked": [_trail_row(game, content, a) for a in answers],
                      "hint_runs": _hint_runs(game, content, runs, 3),
                      "solve": [trail_solve(content["size"], content["numbers"], content["walls"], 2)]})
    odd = {"size": 4, "numbers": [0, 15], "walls": [], "fast_s": 10, "solution": list(range(16)), "unique": False}
    game = Trail(TrailSettings())
    cases.append({"puzzle": odd, "view": game.public_view(odd, {}), "reveal": game.reveal(odd, {}),
                  "timing": {"min_time_ms": game.min_time_ms(odd), "fast_play": {}},
                  "issues": _issues_of(game.content_issues(odd, None)), "marked": [], "hint_runs": [], "solve": []})
    return {"plays": cases}


def safe_sweep_play() -> dict:
    cases = []
    for seed in range(20):
        rng = random.Random(7300 + seed)
        s = SweepSettings(rows=8 + seed % 6, cols=6 + seed % 5, mines=5 + (seed * 3) % 30, lives=seed % 4,
                          chording=seed % 3 != 2, time_limit_s=rng.choice([30, 60, 480]))
        game = SafeSweep(s)
        content = game.generate(seed * 11 + 5, None, None)
        rows, cols = content["rows"], content["cols"]
        mines, n = set(content["mines"]), rows * cols
        clock, limit = [0], s.time_limit_s * 1000

        def choose(state, i):
            at = _jump(rng, clock, 100, 1500)
            if rng.random() < 0.03:
                clock[0] = limit + rng.choice([-5, 0, 3, 1500, 1700])
                at = clock[0]
            opened = set(state["opened"]) | set(state["booms"])
            r = rng.random()
            hidden = [k for k in range(n) if k not in opened]
            safe = [k for k in hidden if k not in mines]
            if r < 0.5 and safe:
                return {"open": rng.choice(safe if rng.random() < 0.85 else hidden)}, at
            if r < 0.72:
                nums = [k for k in opened if k not in mines]
                if nums:
                    k = rng.choice(nums)
                    around = [m for m in neighbours_of(rows, cols, k)]
                    flags = [m for m in around if m in mines]
                    if rng.random() < 0.3:
                        flags = flags[:-1] + [rng.choice(around)]
                    return {"chord": k, "flags": flags}, at
            if r < 0.8:
                return {"open": rng.choice([-1, n, rows * cols + 3, True, "1", 1.5, None])}, at
            return rng.choice([{}, None, {"chord": 0}, {"chord": 0, "flags": "x"}, {"open": 0, "chord": 1}, {"type": "open"},
                               {"chord": n - 1, "flags": [0] * 9}]), at

        played, final = _drive(game, content, choose, 120)
        puzzle = {**content, "time_limit_s": s.time_limit_s, "lives": s.lives, "chording": s.chording}
        cases.append({"puzzle": puzzle, "settings": {"rows": s.rows, "cols": s.cols, "mines": s.mines, "lives": s.lives,
                                                     "chording": s.chording, "time_limit_s": s.time_limit_s},
                      "result": {"won": final["won"], "won_ms": final.get("won_ms"), "opened": len(final["opened"]),
                                 "safe": n - len(mines), "booms": len(final["booms"]), "lives": s.lives,
                                 "lives_used": min(len(final["booms"]), s.lives), "finished": final["finished"]},
                      "reveal": game.reveal(content, final), "issues": _issues_of(game.content_issues(content, None)), **played})
    return {"plays": cases}


def golf_play_args(rng, state, hole, ace):
    r = rng.random()
    if r < 0.3:
        return {"angle": ace["angle"], "power": ace["power"]}
    if r < 0.8:
        return {"angle": rng.choice([0, 90, 180, 270, 359.95, -45, 725.2, rng.uniform(0, 360)]),
                "power": rng.choice([0, 0.02, 0.5, 1, 1.4, -1, rng.random()])}
    return rng.choice([{}, None, {"angle": 10}, {"power": 0.5}, {"angle": True, "power": 0.5}, {"angle": "9", "power": 0.5},
                       {"angle": "nan", "power": 0.5}, {"angle": 1, "power": None}])


def mini_golf_play() -> dict:
    cases = []
    for seed in range(14):
        rng = random.Random(7400 + seed)
        s = GolfSettings(par=2 + seed % 4, max_shots=5 + seed % 8, obstacles="many" if seed % 2 else "few")
        game = MiniGolf(s)
        try:
            content = game.generate(seed * 5 + 1, None, None)
        except Exception:
            continue
        clock = [0]

        def choose(state, i):
            return golf_play_args(rng, state, content["hole"], content["ace"]), _jump(rng, clock, 2000, 9000)

        played, final = _drive(game, content, choose, 14)
        played = _strip(played, ("score",))
        cases.append({"puzzle": content, "settings": {"par": s.par, "max_shots": s.max_shots, "obstacles": s.obstacles},
                      "result": {"sunk": final["sunk"], "shots": len(final["shots"]), "par": s.par, "max_shots": s.max_shots,
                                 "finished": final["finished"],
                                 "outcome": mg_outcome(len(final["shots"]), s.par, final["sunk"])},
                      "reveal": game.reveal(content, final), "ace": golf_ace(content["hole"]), **played})
    return {"plays": cases}


from app.games.cage_maths.game import CageMaths, hinted as cage_hinted
from app.games.cage_maths.settings import Settings as CageSettings
from app.games.code_breaker.game import CodeBreaker
from app.games.code_breaker.settings import Settings as CodeSettings
from app.games.make_24.game import Make24
from app.games.make_24.settings import Settings as M24Settings
from app.games.pipe_pairs.game import PipePairs
from app.games.pipe_pairs.settings import PipeBoard, Settings as PipeSettings
from app.games.sprint_2048.game import Sprint2048
from app.games.sprint_2048.settings import Settings as S2048Settings
from app.games.waterworks.game import Waterworks
from app.games.waterworks.settings import Settings as WaterSettings


def _cage_row(game, content, state, answers):
    n = content["size"]
    found = kit.int_list(kit.answers_list(answers), lo=0, hi=n, max_len=n * n)
    valid = isinstance(answers, list) and found is not None and len(found) == n * n
    grid = game._grid(content, state, answers)
    locked = cage_hinted(state)
    right = wrong = 0
    for cell, (value, answer) in enumerate(zip(grid, content["solution"], strict=True)):
        if cell in locked or not value:
            continue
        right += value == answer
        wrong += value != answer
    return {"answers": answers, "state": _tools(state),
            "expect": {"valid": valid, "solved": cages_solved(content, grid), "right": right, "wrong": wrong,
                       "open_cells": len(grid) - len(locked), "hinted": len(locked)}}


def _cage_solved(n, cages):
    found, complete = cage_solve(n, cages, 2, 20_000)
    return {"solution": found[0] if found else None, "unique": complete and len(found) == 1}


def cage_maths_play() -> dict:
    cases = []
    for seed in range(20):
        rng = random.Random(7500 + seed)
        s = CageSettings(size=3 + seed % 5, ops=("add", "addsub", "all")[seed % 3], max_cage=2 + seed % 4,
                         hints=_all_hints("fill_cell"), hints_max=3)
        game = CageMaths(s)
        content = game.generate(seed * 17 + 4, None, None)
        n, sol = content["size"], content["solution"]
        cells = n * n
        part = [v if rng.random() < 0.6 else 0 for v in sol]
        bent = list(sol)
        bent[rng.randrange(cells)] = rng.randint(1, n)
        runs = []
        hinted_state = {}
        for i in range(6):
            runs.append(("fill_cell", {"answer": rng.choice([part, [0] * cells, bent, sol, [1] * cells, "x", None, part[:-1]]),
                                      "cell": rng.choice([None, rng.randrange(cells), -1, cells, "2", True])}, 1000 * (i + 1)))
        state = {}
        marked_states = [{}]
        for key, req, ms in runs:
            try:
                hint = game.give_hint(content, state, key, req, None)
            except MoveError:
                continue
            state = hint_rules.recorded(state, {"key": key, "cost": 7, "at_ms": ms, "hint": hint})
            marked_states.append(state)
        answers = [sol, part, bent, [0] * cells, [], [*sol, 0], sol[:-1], [n + 1] + sol[1:], [-1] + sol[1:], [True] + sol[1:],
                   [float(v) for v in sol], None, "abc", {"a": 1}, [str(v) for v in sol]]
        marked = _few(rng, [_cage_row(game, content, st, a) for st in marked_states[:4] for a in answers], 45)
        cases.append({"puzzle": content, "settings": {"size": s.size, "ops": s.ops, "max_cage": s.max_cage},
                      "view": game.public_view(content, {}), "reveal": game.reveal(content, {}),
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": {}},
                      "issues": _issues_of(game.content_issues(content, None)), "marked": marked,
                      "hint_runs": _hint_runs(game, content, runs, 3),
                      "solve": _cage_solved(n, content["cages"])})
    return {"plays": cases}


def code_breaker_play() -> dict:
    cases = []
    for seed in range(20):
        rng = random.Random(7600 + seed)
        s = CodeSettings(length=3 + seed % 4, symbols=6 + seed % 5, repeats=seed % 2 == 1, max_guesses=6 + seed % 10,
                         time_limit_s=rng.choice([20, 60, 360]))
        game = CodeBreaker(s)
        content = game.generate(seed * 19 + 6, None, None)
        L, k = content["length"], content["symbols"]
        clock = [0]

        def choose(state, i):
            at = _jump(rng, clock, 500, 4000)
            if rng.random() < 0.03:
                clock[0] = s.time_limit_s * 1000 + rng.choice([-1, 0, 1500])
                at = clock[0]
            r = rng.random()
            if r < 0.08:
                return {"guess": list(content["secret"])}, at
            if r < 0.7:
                return {"guess": [rng.randrange(k) for _ in range(L)] if s.repeats else rng.sample(range(k), L)}, at
            if r < 0.78:
                return {"guess": [0] * L}, at
            return rng.choice([{}, None, {"guess": [0]}, {"guess": [k] * L}, {"guess": [True] * L}, {"guess": "ab"},
                               {"guess": [0.5] * L}, {"guess": [-1] * L}, {"guess": rng.sample(range(k), L) + [0]}]), at

        played, final = _drive(game, content, choose, 30)
        puzzle = {**content, "time_limit_s": s.time_limit_s}
        best = max((c[0] for c in final["clues"]), default=0)
        cases.append({"puzzle": puzzle, "settings": {"length": s.length, "symbols": s.symbols, "repeats": s.repeats,
                                                     "max_guesses": s.max_guesses, "time_limit_s": s.time_limit_s},
                      "result": {"won": final["won"], "won_ms": final.get("won_ms"), "guesses": len(final["guesses"]),
                                 "max_guesses": content["max_guesses"], "length": L, "best_exact": best,
                                 "finished": final["finished"]},
                      "try": game.current_try(final), "try_start": game.current_try(game.new_state(content, None, None)),
                      "reveal": {"secret": game.reveal(content, final)["secret"]}, **played})
    return {"plays": cases}


def make_24_play() -> dict:
    cases = []
    for seed in range(20):
        rng = random.Random(7700 + seed)
        s = M24Settings(set_size=5 + seed % 6, num_min=1 + seed % 3, num_max=9 + seed % 5, allow_fractions=seed % 4 == 3,
                        ops_allowed=("+", "-", "*", "/") if seed % 5 else ("+", "-", "*"), skips_max=seed % 4,
                        target_mode="fixed" if seed % 3 else "24", fixed_target=27 + seed % 5,
                        hints=_all_hints("first_step", "last_number", "show_answer"), hints_max=4)
        game = Make24(s)
        content = game.generate(seed * 23 + 7, None, _Ctx(date(2026, 12, 14 + seed % 7)))
        puzzles = content["puzzles"]
        clock, watched = [0], []

        def choose(state, i):
            at = _jump(rng, clock, 800, 9000)
            index = min(state["position"], len(puzzles)) - 1
            puzzle = puzzles[index]
            r = rng.random()
            if r < 0.3:
                return {"type": "answer", "expression": puzzle["answer"]}, at
            if r < 0.5:
                nums = puzzle["numbers"]
                return {"type": "answer", "expression": rng.choice([
                    "+".join(map(str, nums)), "*".join(map(str, nums)), "(" + "-".join(map(str, nums)), "", "  ", "x",
                    f"{nums[0]}/0", "9" * 30, "-".join(map(str, nums)) + "-1", f"{nums[0]}"])}, at
            if r < 0.58:
                return {"type": "skip"}, at
            if r < 0.66:
                return {"type": "next"}, at
            if r < 0.88:
                key = rng.choice(["first_step", "last_number", "show_answer", "last_number"])
                req = rng.choice([{}, {"position": state["position"]}, {"position": state["position"] + 1}, {"position": None}])
                return {"__hint": key, **req}, at
            return rng.choice([{}, None, {"type": "go"}, {"type": "answer"}, {"type": "answer", "expression": 5}]), at

        played, final = _drive(game, content, _hints_watch(game, content, watched)(choose), 90)
        _attach(played, "hints_now", watched, lambda kinds: {"max": s.hints_max, "kinds": kinds})
        played = _strip(played, ("points", "quick"))
        puzzle = {**content, "ops": list(s.ops_allowed), "fractions": s.allow_fractions, "skips_max": s.skips_max}
        solver = m24.Rules.of(content["target"], s.ops_allowed, s.allow_fractions)
        solved_set = []
        for p in puzzles:
            found = m24.solve(tuple(p["numbers"]), solver)
            solved_set.append(None if found is None else {"ways": found.ways, "answer": found.answer, "last": found.last})
        count = lambda what: sum(d["outcome"] == what for d in final["done"])
        cases.append({"puzzle": puzzle, "settings": {
            "target": content["target"], "promo_year": content["promo_year"], "set_size": s.set_size, "num_min": s.num_min,
            "num_max": s.num_max, "ops_allowed": list(s.ops_allowed), "allow_fractions": s.allow_fractions,
            "skips_max": s.skips_max}, "solved": solved_set,
                      "result": {"solved": count("solved"), "skipped": count("skipped"), "shown": count("shown"),
                                 "served": len(final["done"]) + (game._puzzle(content, final) is not None),
                                 "skips": final["skips"], "hints": len(final.get("hints", [])),
                                 "done": [{k: d[k] for k in ("position", "outcome", "ms")} for d in final["done"]]},
                      "issues": [_issues_of(game.content_issues(content, None)),
                                 {"set_size": s.set_size, "ramp": [r.model_dump() for r in s.ramp]}], **played})
    return {"plays": cases}


def pipe_pairs_play() -> dict:
    cases = []
    for seed in range(18):
        rng = random.Random(7800 + seed)
        rows = tuple(PipeBoard(size=rng.randint(4, 9), fast_s=rng.randint(5, 40)) for _ in range(1 + seed % 5))
        game = PipePairs(PipeSettings(boards=rows))
        content = game.generate(seed * 29 + 3, None, None)
        clock = [0]

        def choose(state, n):
            index = min(state["board"], len(content["boards"]) - 1)
            board = content["boards"][index]
            at = _jump(rng, clock, 500, 9000)
            r = rng.random()
            cells = board["size"] ** 2
            if r < 0.5:
                return {"board": index, "paths": board["solution"]}, at
            if r < 0.6:
                return {"board": index, "paths": [p[::-1] for p in board["solution"]]}, at
            if r < 0.68:
                return {"board": index, "paths": board["solution"][:-1]}, at
            if r < 0.74:
                swapped = [list(p) for p in board["solution"]]
                swapped[0], swapped[-1] = swapped[-1], swapped[0]
                return {"board": index, "paths": swapped}, at
            if r < 0.8:
                return {"board": index + rng.choice([-1, 1, 4]), "paths": board["solution"]}, at
            if r < 0.9:
                return {"board": index, "paths": rng.choice([[[0]] * len(board["dots"]), "x", [[cells]] * len(board["dots"]),
                                                              [[0, True]] * len(board["dots"]), None, [[]] * len(board["dots"])])}, at
            return rng.choice([{}, None, {"board": "0"}, {"board": True, "paths": []}]), at

        played, final = _drive(game, content, choose, 40)
        played = _strip(played, ("points", "total"))
        cases.append({"puzzle": content, "settings": {"boards": [r.model_dump() for r in rows]}, "done": final["done"],
                      "reveal": game.reveal(content, final), **played})
    return {"plays": cases}


def sprint_2048_play() -> dict:
    cases = []
    for seed in range(16):
        rng = random.Random(7900 + seed)
        s = S2048Settings(time_limit_s=rng.choice([10, 30, 180]), moves=30 + (seed * 37) % 120, undos=seed % 4,
                          size=3 + seed % 4, four_chance_pct=rng.choice([0, 10, 50]), target=(64, 128, 256)[seed % 3],
                          par_pct=rng.choice([20, 70, 150]))
        game = Sprint2048(s)
        big = rng.getrandbits(64) if seed % 2 else seed * 97 + 1
        content = game.generate(big, None, None)
        clock = [0]
        limit = s.time_limit_s * 1000

        def choose(state, i):
            at = _jump(rng, clock, 50, 700)
            if rng.random() < 0.02:
                clock[0] = limit + rng.choice([-3, 0, 1499, 1500, 1501, 4000])
                at = clock[0]
            r = rng.random()
            if r < 0.78:
                return {"dir": rng.choice(["up", "down", "left", "right"])}, at
            if r < 0.88:
                return {"type": "undo"}, at
            if r < 0.9:
                return {"type": "stop"}, at
            return rng.choice([{}, None, {"dir": "sideways"}, {"dir": 3}, {"type": "redo"}, {"dir": None}]), at

        played, final = _drive(game, content, choose, 140, drop_response=("points",), view_drop=())
        puzzle = {**content, "time_limit_s": s.time_limit_s}
        cases.append({"puzzle": puzzle, "seed": str(big),
                      "settings": {"time_limit_s": s.time_limit_s, "moves": s.moves, "undos": s.undos, "size": s.size,
                                   "four_chance_pct": s.four_chance_pct, "target": s.target, "par_pct": s.par_pct},
                      "result": {"best": max(final["board"]), "target": s.target, "reached": max(final["board"]) >= s.target,
                                 "merge": final["score"], "par_score": content["par"]["score"], "used": final["used"],
                                 "moves": s.moves, "end": final["end"], "finished": final["finished"]},
                      "reveal": game.reveal(content, final), **played})
    return {"plays": cases}


def _water_row(game, content, hints_state, taps, since_ms):
    state = {"turns": [0] * len(content["tiles"]), **hints_state}
    if taps is not None:
        state = dict(game.take_moves(content, state, taps))
    state = dict(game.check_moves(content, state, taps, None, since_ms))
    masks = water.masks_of(content, water.turns_of(content, state))
    wet = water.wet_tiles(content["size"], masks)
    row = {"answers": [0] * len(content["tiles"]), "since_ms": since_ms,
           "state": _tools(hints_state) | {"turns": [0] * len(content["tiles"])},
           "expect": {"solved": water.is_solved(content["size"], masks),
                      "reached": sum(c in wet for c in content["route"]), "route": len(content["route"]),
                      "wet": sorted(wet), "bad_log": state.get("bad_log"), "hints": len(hint_rules.given(state))}}
    if taps is not None:
        row["taps"] = taps
    return row


def waterworks_play() -> dict:
    cases = []
    for seed in range(18):
        rng = random.Random(8000 + seed)
        game = Waterworks(WaterSettings(hints=_all_hints("turn_tile"), hints_max=5))
        content = game.generate(seed * 41 + 2, None, _Ctx(date(2026, 12, 14 + seed % 7)))
        n, cells = content["size"], len(content["tiles"])
        right = [water.right_turns(t, b) for t, b in zip(content["tiles"], content["built"], strict=True)]
        good, at = [], 0
        for cell in range(cells):
            for _ in range(right[cell]):
                at += rng.randint(150, 900)
                good.append({"t_ms": at, "cell": cell, "value": 1})
        some = good[: len(good) // 2]
        noisy = [*good]
        rng.shuffle(noisy)
        noisy = [{**t, "t_ms": i * 300} for i, t in enumerate(noisy)]
        extra = [*good, {"t_ms": at + 100, "cell": 0, "value": 1}] if cells else good
        backward = [{"t_ms": 5000, "cell": 1, "value": 1}, {"t_ms": 1000, "cell": 2, "value": 1}]
        far = [{"t_ms": at + 90_000, "cell": 1, "value": 1}]
        junk = [{"t_ms": "x", "cell": 1}, {"t_ms": 10, "cell": cells}, {"t_ms": 20}, {"t_ms": 30, "cell": True}, {"t_ms": -1, "cell": 0}]
        logs = [good, some, [], noisy, extra, backward, far, junk, None]
        runs = []
        hints_state = {}
        for i in range(5):
            ans = rng.choice([[0] * cells, [rng.randrange(4) for _ in range(cells)], [right[c] for c in range(cells)],
                              [3] * (cells - 1), "x", None, [4] * cells])
            runs.append(("turn_tile", {"answer": ans}, 1000 * (i + 1)))
        state = {"turns": [0] * cells}
        states = [{}]
        for key, req, ms in runs:
            try:
                hint = game.give_hint(content, state, key, req, None)
            except MoveError:
                continue
            state = hint_rules.recorded(state, {"key": key, "cost": 7, "at_ms": ms, "hint": hint})
            states.append({"hints": state["hints"]})
        marked = []
        for st in states[:3]:
            for taps in logs:
                for since in (at + 500, 100, at + 100_000):
                    marked.append(_water_row(game, content, st, taps, since))
        marked = _few(rng, marked, 30)
        cases.append({"puzzle": content, "settings": {"size": n, "fast_s": content["fast_s"]},
                      "view": game.public_view(content, {}), "reveal": game.reveal(content, {}),
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": {}},
                      "marked": marked, "hint_runs": _hint_runs(game, content, runs, 5), "solve": right})
    return {"plays": cases}


from app.games.beirut_traffic.game import BeirutTraffic
from app.games.beirut_traffic.settings import Settings as TrafficSettings
from app.games.pixel_art.game import PixelArt, tally as pic_tally, icons as pic_icons
from app.games.pixel_art.settings import Settings as PicSettings
from app.games.crowns.game import Cedars
from app.games.crowns.settings import Settings as CedarSettings
from app.games.sun_moon.game import HalfAndHalf, cell_counts as hh_counts, _parse as hh_parse
from app.games.sun_moon.settings import Settings as HalfSettings, HalfDay
from app.games.sun_moon import themes as hh_themes


def _traffic_row(game, content, state, answers):
    after = game.check_moves(content, state, None, answers, 0)
    played = traffic.replay(content, answers, game.settings.undo)
    carried = int(after.get("carried", 0))
    return {"answers": answers, "state": _tools(state),
            "expect": {"valid": played is not None, "solved": bool(played and played[0]),
                       "moves": (played[1] + carried) if played else 0, "carried": carried,
                       "optimal": content["optimal"],
                       "state": {"log": after.get("log", ""), "carried": carried}}}


def beirut_traffic_play() -> dict:
    cases = []
    tries = [("easy", 6, 12, 25, 0), ("medium", 6, 12, 25, 0), ("easy", 5, 8, 30, 1), ("medium", 6, 14, 40, 2),
             ("hard", 6, 12, 25, 0), ("easy", 6, 10, 0, 0), ("medium", 5, 9, 20, 0), ("easy", 6, 6, 60, 4)]
    for seed in range(14):
        rng = random.Random(8100 + seed)
        diff, size, vehicles, trucks, blocks = tries[seed % len(tries)]
        s = TrafficSettings(difficulty=diff, size=size, vehicles=vehicles, trucks_pct=trucks, roadblocks=blocks,
                            undo=seed % 3 != 2, show_optimal=seed % 2 == 0)
        game = BeirutTraffic(s)
        content = game.generate(seed * 53 + 9, None, None)
        sol = "".join(content["solution"])
        chunk = lambda text: [text[k: k + 100] for k in range(0, len(text), 100)]
        n = content["size"]
        half = sol[: len(sol) // 2 // 2 * 2]
        junk = "".join(rng.choice("abcdefgh") + str(rng.randrange(n)) for _ in range(12))
        logs = [chunk(sol), chunk(half), chunk(sol[:2]), chunk(sol + "-"), chunk("a1-"), chunk("*" + sol), chunk(sol + "*" + sol),
                chunk(half + "*"), chunk(junk), chunk("zz"), chunk("a"), chunk("a1b"), [], [sol[:1]], [sol, 5], None, "a1", 7,
                {"a": 1}, ["a1"] * 3, chunk("a9"), chunk("-"), chunk("*"), chunk(sol[:2] + sol[:2]), chunk("a1" * 11000)]
        states = [{}, {"log": sol[:2]}, {"log": half, "carried": 2}, {"log": junk, "carried": 1}, {"log": sol, "carried": 5}]
        marked = _few(rng, [_traffic_row(game, content, st, a) for st in states for a in logs], 40)
        puzzle = {**content, "undo": s.undo, "show_optimal": s.show_optimal, "difficulty": s.difficulty}
        cases.append({"puzzle": puzzle, "settings": {"difficulty": diff, "size": size, "vehicles": vehicles, "trucks_pct": trucks,
                                                     "roadblocks": blocks, "undo": s.undo, "show_optimal": s.show_optimal},
                      "view": game.public_view(content, {}), "reveal": game.reveal(content, {}),
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": {}},
                      "issues": _issues_of(game.content_issues(content, None)), "marked": marked})
    return {"plays": cases}


def pixel_art_play() -> dict:
    cases = []
    for seed in range(18):
        rng = random.Random(8200 + seed)
        s = PicSettings(size=(5, 10, 15)[seed % 3], source="icons" if seed % 6 == 5 else "random", show_mistakes=seed % 4 != 3,
                        lives=seed % 5, auto_cross=seed % 2 == 0)
        game = PixelArt(s)
        content = game.generate(seed * 61 + 8, None, _Ctx(date(2026, 12, 14)))
        n, picture = content["size"], content["picture"]
        clock = [0]

        def choose(state, i):
            at = _jump(rng, clock, 200, 3000)
            grid = state["cells"]
            r = rng.random()
            cells = [[a, b] for a in range(n) for b in range(n)]
            if r < 0.55:
                right = [[a, b] for a, b in cells if picture[a][b] and grid[a][b] == 0]
                rng.shuffle(right)
                return {"from": 0, "to": 1, "cells": right[: rng.randint(1, max(1, min(len(right), 2 * n)))] or [[0, 0]]}, at
            if r < 0.68:
                wrong = [[a, b] for a, b in cells if not picture[a][b]]
                return {"from": 0, "to": 1, "cells": rng.sample(wrong, min(len(wrong), rng.randint(1, 3)))}, at
            if r < 0.8:
                return {"from": rng.choice([0, 1, 2]), "to": rng.choice([0, 1, 2]), "cells": rng.sample(cells, rng.randint(1, 6))}, at
            if r < 0.84:
                return {"type": "give_up"}, at
            return rng.choice([{}, None, {"from": 0, "to": 0, "cells": [[0, 0]]}, {"from": 0, "to": 1, "cells": "x"},
                               {"from": 0, "to": 1, "cells": [[0]]}, {"from": 0, "to": 1, "cells": [[n, 0]]},
                               {"from": 3, "to": 1, "cells": [[0, 0]]}, {"from": True, "to": 1, "cells": [[0, 0]]},
                               {"from": 0, "to": 1, "cells": cells + [[0, 0]]}]), at

        played, final = _drive(game, content, choose, 80)
        right, wrong, need = pic_tally(content, final["cells"])
        puzzle = {**content, "show_mistakes": s.show_mistakes, "lives": s.lives, "auto_cross": s.auto_cross}
        cells_solved, line_done = line_solve(content["rows"], content["cols"])
        cases.append({"puzzle": puzzle, "settings": {"size": s.size, "source": s.source, "show_mistakes": s.show_mistakes,
                                                     "lives": s.lives, "auto_cross": s.auto_cross},
                      "result": {"solved": bool(final.get("solved")), "ended_ms": final.get("ended_ms"),
                                 "mistakes": final["mistakes"], "right": right, "wrong": wrong, "need": need,
                                 "finished": final["finished"]},
                      "reveal": game.reveal(content, final), "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": {}},
                      "solve": {"cells": cells_solved, "solved": line_done}, **played})
    data = pic_icons()
    return {"plays": cases, "icons": {"icons": data["icons"], "palette": data["palette"]}}


def _taps_since(taps):
    return (taps[-1]["t_ms"] if taps else 0) + 500


def _cedar_row(game, content, state, answers, taps, since_ms):
    st = dict(state)
    if taps is not None:
        st = dict(game.take_moves(content, st, taps))
    st = dict(game.check_moves(content, st, taps, answers, since_ms))
    mine = game._board(content, kit.answers_list(answers))
    valid = isinstance(answers, list) and game._board(content, answers) is not None
    fixed = game._fixed(content, st)
    own = (mine or set()) - fixed
    right = len(own & set(content["solution"]))
    row = {"answers": answers, "since_ms": since_ms, "state": _tools(state),
           "expect": {"valid": valid, "solved": cedars_solved(content, (mine or set()) | fixed), "right": right,
                      "wrong": len(own) - right, "clashes": int(st.get("clashes") or 0),
                      "auto_used": content["auto_mark"] == "choice" and bool(st.get("auto_used")),
                      "bad_log": st.get("bad_log"), "hints": len(hint_rules.given(st))}}
    if taps is not None:
        row["taps"] = taps
    return row


def _player_taps(rng, content, answer_cells, switch=True, bad=False):
    """A tap log of a game that ends with `answer_cells` planted: noise, marks, a wrong cedar taken back."""
    n = content["size"]
    cells = n * n
    taps, at = [], 0

    def tap(cell, value):
        nonlocal at
        at += rng.randint(150, 1400)
        taps.append({"t_ms": at, "cell": cell, "value": value})

    if switch and rng.random() < 0.5:
        tap(cells, 1)
    for cell in rng.sample(range(cells), min(cells, rng.randint(0, 5))):
        tap(cell, rng.choice([1, 2, 0]))
        if rng.random() < 0.5:
            tap(cell, 0)
    for cell in answer_cells:
        tap(cell, 2)
    if bad and taps:
        taps[rng.randrange(len(taps))]["t_ms"] = 0
    return taps


def crowns_play() -> dict:
    cases = []
    for seed in range(16):
        rng = random.Random(8300 + seed)
        s = CedarSettings(auto_mode=("off", "on", "choice")[seed % 3], clash_cost=rng.choice([0, 20, 70]),
                          clash_max=rng.choice([100, 200]), hints=_all_hints("plant_cedar", "check_cedars", "show_colour"),
                          hints_after_s=0, hints_max=3)
        game = Cedars(s)
        content = game.generate(seed * 67 + 11, None, _Ctx(date(2026, 12, 14 + seed % 7)))
        n, sol, regions = content["size"], content["solution"], content["regions"]
        cells = n * n
        wrongs = [k for k in range(cells) if k not in sol]
        own = [c for c in sol if c not in content["given"]]
        boards = [own, own[:-1], [], own + [rng.choice(wrongs)], [rng.choice(wrongs)], sol, own[::-1],
                  [-1], [cells], [True], "x", None, [0.5], rng.sample(range(cells), min(cells, n + 2))]
        logs = [(lambda a: _player_taps(rng, content, a))(own), _player_taps(rng, content, own, bad=True),
                _player_taps(rng, content, own[:-1]), _player_taps(rng, content, own + wrongs[:2]), [], None,
                [{"t_ms": 10, "cell": 0, "value": 2}, {"t_ms": "x", "cell": 1, "value": 2}, {"t_ms": 20, "cell": cells + 1, "value": 2},
                 {"t_ms": 30, "cell": 2, "value": 7}, {"t_ms": 40, "cell": 3, "value": True}, {"t_ms": 50, "cell": cells, "value": 1}]]
        runs = []
        for i in range(8):
            key = ("plant_cedar", "check_cedars", "show_colour")[i % 3]
            ans = rng.choice([own[:1], own[:-1], [], own + [rng.choice(wrongs)], [rng.choice(wrongs)], sol, "x", None,
                              rng.sample(range(cells), min(cells, n + 1)), [cells]])
            runs.append((key, {"answer": ans}, 2000 * (i + 1)))
        state, states = {"clashes": 0, "auto_used": False}, [{"clashes": 0, "auto_used": False}]
        for key, req, ms in runs:
            try:
                hint = game.give_hint(content, state, key, req, None)
            except MoveError:
                continue
            state = hint_rules.recorded(state, {"key": key, "cost": 7, "at_ms": ms, "hint": hint})
            states.append(state)
        marked = []
        for st in (states[0], states[min(2, len(states) - 1)], {"clashes": 1, "auto_used": True}):
            for taps in logs:
                for answers in boards[:7] + [rng.choice(boards)]:
                    for since in ((_taps_since(taps) if taps else 500), 100):
                        marked.append(_cedar_row(game, content, st, answers, taps, since))
        marked = _few(rng, marked, 45)
        puzzle = {**content, "clash_cap": s.clash_cap()}
        cases.append({"puzzle": puzzle, "settings": {"size": content["size"], "shape": content["shape"], "given": len(content["given"]),
                                                     "fast_s": content["fast_s"], "auto_mark": content["auto_mark"],
                                                     "clash_cost": s.clash_cost, "clash_max": s.clash_max},
                      "view": game.public_view(content, {"clashes": 0, "auto_used": False}),
                      "reveal": game.reveal(content, {}), "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": {}},
                      "issues": _issues_of(game.content_issues(content, None)), "marked": marked,
                      "hint_runs": _hint_runs(game, content, runs, 3),
                      "solve": {"solution": cedar_solutions(n, regions, 2)}})
    return {"plays": cases}


_HALF_BANK = {"themes": [{"key": "moon-star", "name": "Moon & Star", "icon_a": "🌙", "icon_b": "⭐", "name_a": "moon",
                           "name_b": "star", "grid_colour": "#141a2b"},
                          {"key": "sun", "name": "Sun & Moon", "icon_a": "☀️", "icon_b": "🌙", "name_a": "sun",
                           "name_b": "moon", "grid_colour": "#16171b"}],
              "calendar": [{"from": "2026-12-20", "to": "2026-12-24", "theme": "moon-star", "why": "winter"}],
              "weekdays": [None, "moon-star", None, None, None, None, None]}


def _half_row(game, content, state, answers, taps, since_ms):
    st = dict(state)
    if taps is not None:
        st = dict(game.take_moves(content, st, taps))
    st = dict(game.check_moves(content, st, taps, answers, since_ms))
    board = game._board(content, st, kit.answers_list(answers))
    right, wrong = hh_counts(content, st, board)
    row = {"answers": answers, "since_ms": since_ms, "state": _tools(state),
           "expect": {"valid": isinstance(answers, list) and hh_parse(content, answers) is not None,
                      "solved": hh_solved(content, board), "breaks": int(st.get("breaks") or 0), "right": right, "wrong": wrong,
                      "bad_log": st.get("bad_log"), "hints": len(hint_rules.given(st))}}
    if taps is not None:
        row["taps"] = taps
    return row


def _half_taps(rng, content, board, hint_cells=(), bad=False):
    """A tap log that ends with `board` filled in: some wrong icons, passed over fast, some that stayed."""
    taps, at = [], 0
    size = content["size"]
    cells = size * size

    def tap(cell, value, gap=None):
        nonlocal at
        at += gap if gap is not None else rng.randint(100, 900)
        taps.append({"t_ms": at, "cell": cell, "value": value})

    for cell, value in enumerate(board):
        if value is None or content["givens"][cell] is not None or cell in hint_cells:
            continue
        if rng.random() < 0.3:
            tap(cell, 1 - value, rng.choice([100, 500, 900]))
            tap(cell, value, rng.choice([100, 500, 900]))
        else:
            tap(cell, value)
        if rng.random() < 0.1:
            tap(cell, -1)
            tap(cell, value)
    if rng.random() < 0.3:
        tap(rng.randrange(cells), rng.choice([-1, 0, 1]))
    if bad and taps:
        taps.pop(rng.randrange(len(taps)))
    return taps


def sun_moon_play() -> dict:
    cases = []
    for seed in range(14):
        rng = random.Random(8400 + seed)
        size = (4, 6, 6, 8)[seed % 4]
        row = HalfDay(size=size, given=rng.randint(0, 6 + size), eq=rng.randint(0, 4), x=rng.randint(0, 4), fast_s=rng.randint(20, 90))
        s = HalfSettings(week=tuple(row for _ in range(7)), break_cost=rng.choice([0, 15, 40]), break_max=rng.choice([60, 150]),
                         hints=_all_hints("fill_cell", "show_mistake", "next_step"), hints_after_s=0, hints_max=4,
                         default_theme_id="moon-star" if seed % 2 else "sun")
        game = HalfAndHalf(s)
        bank = _HALF_BANK if seed % 2 else None
        ctx = _Ctx(date(2026, 12, 14 + seed % 7), **({"half_themes": lambda: _HALF_BANK} if bank else {}))
        content = game.generate(seed * 71 + 13, None, ctx)
        cells = size * size
        sol, givens = content["solution"], content["givens"]
        own_cells = [c for c in range(cells) if givens[c] is None]
        full = list(sol)
        part = [sol[c] if (givens[c] is not None or rng.random() < 0.6) else None for c in range(cells)]
        wrongish = list(full)
        if own_cells:
            c = rng.choice(own_cells)
            wrongish[c] = 1 - wrongish[c]
        gridgiven = [g for g in givens]
        boards = [full, part, wrongish, gridgiven, [None] * cells, full[:-1], [2] * cells, [True] * cells, None, "x", [], {"a": 1},
                  [str(v) for v in full]]
        runs = []
        for i in range(7):
            key = ("fill_cell", "show_mistake", "next_step")[i % 3]
            ans = rng.choice([part, wrongish, [None] * cells, gridgiven, full, "x", None, part[:-1], [None] * (cells - 1) + [2]])
            runs.append((key, {"answer": ans}, 3000 * (i + 1)))
        state, states = {}, [{}]
        for key, req, ms in runs:
            try:
                hint = game.give_hint(content, state, key, req, None)
            except MoveError:
                continue
            state = hint_rules.recorded(state, {"key": key, "cost": 7, "at_ms": ms, "hint": hint})
            states.append(state)
        logs = [_half_taps(rng, content, full), _half_taps(rng, content, part), _half_taps(rng, content, wrongish),
                _half_taps(rng, content, full, bad=True), [], None,
                [{"t_ms": "x", "cell": 0, "value": 1}, {"t_ms": 5, "cell": cells, "value": 1}, {"t_ms": 10, "cell": 0, "value": 3},
                 {"t_ms": 20, "cell": 1, "value": None}, {"t_ms": 30, "cell": True, "value": 1}]]
        marked = []
        for st in (states[0], states[min(2, len(states) - 1)], {"breaks": 2}):
            hinted_cells = {h["hint"]["cell"] for h in st.get("hints", []) if h["key"] == "fill_cell"}
            for taps in logs:
                for answers in boards[:6] + [rng.choice(boards)]:
                    for since in ((_taps_since(taps) if taps else 500), 100):
                        marked.append(_half_row(game, content, st, answers, taps, since))
        marked = _few(rng, marked, 45)
        puzzle = {**content, "break_cap": s.break_cap()}
        issue_cases = []
        base_issues = _issues_of(game.content_issues(content, ctx))
        issue_cases.append({"puzzle": puzzle, "content": {"default_theme_id": s.default_theme_id}, "expect": base_issues})
        odd = {**content, "extra_given": 2, "signs_short": 1 + seed % 2,
               "theme": {**content["theme"], "source": "fallback", "name": "Plain"}}
        now = hh_themes.day_theme(_HALF_BANK, ctx.game_date, "moon-star", s.theme_plan)
        odd_ctx = _Ctx(ctx.game_date, half_themes=lambda: _HALF_BANK)
        odd_s = HalfSettings(week=s.week, default_theme_id="moon-star")
        issue_cases.append({"puzzle": {**odd, "break_cap": s.break_cap()}, "content": {"default_theme_id": "moon-star", "theme": now},
                            "expect": _issues_of(HalfAndHalf(odd_s).content_issues(odd, odd_ctx))})
        cases.append({"puzzle": puzzle, "settings": {"size": size, "given": row.given, "eq": row.eq, "x": row.x, "fast_s": row.fast_s,
                                                     "break_cost": s.break_cost, "break_max": s.break_max},
                      "theme": content["theme"] if seed % 2 else None,
                      "view": game.public_view(content, {}), "reveal": {"breaks": 0, "solution": list(sol)},
                      "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": {}},
                      "marked": marked, "hint_runs": _hint_runs(game, content, runs, 4), "issue_cases": issue_cases})
    return {"plays": cases}


from app.games.brick_jam.game import BrickJam, exit_way as jam_exit, reachable as jam_reach
from app.games.brick_jam.settings import Settings as JamSettings
from app.games.arrow_escape.game import ArrowEscape, can_leave as arrow_leave, clear_order as arrow_order
from app.games.arrow_escape.settings import Settings as ArrowSettings
from app.games.light_toggle.game import LightToggle, fewest_taps as toggle_fewest
from app.games.light_toggle.settings import Settings as ToggleSettings
from app.games.mirrors.game import Mirrors
from app.games.mirrors.settings import Settings as MirrorSettings
from app.games.shape_fit.game import ShapeFit
from app.games.shape_fit.settings import Settings as FitSettings


def brick_jam_play() -> dict:
    cases = []
    tries = [(5, 5, 4, 3, 3, 0, 0, 0, 0, 1), (6, 6, 8, 4, 5, 1, 0, 0, 0, 1), (7, 7, 10, 5, 7, 2, 2, 0, 0, 2),
             (6, 7, 9, 4, 6, 1, 1, 2, 0, 1), (7, 6, 10, 5, 8, 2, 2, 1, 2, 2), (5, 6, 6, 3, 4, 0, 0, 0, 1, 0),
             (8, 7, 12, 5, 8, 2, 2, 2, 2, 1), (6, 6, 7, 6, 9, 1, 1, 0, 2, 3)]
    for seed in range(16):
        rng = random.Random(8500 + seed)
        rows, cols, bricks, colours, gates, arrows, frozen, ice, stacks, extra = tries[seed % len(tries)]
        s = JamSettings(rows=rows, cols=cols, bricks=bricks, colours=colours, gates=gates, arrows=arrows, frozen_gates=frozen,
                        ice_blocks=ice, stacks=stacks, extra_moves=extra, time_limit_s=rng.choice([20, 60, 180]))
        game = BrickJam(s)
        content = game.generate(seed * 73 + 5, None, None)
        n = len(content["bricks"])
        clock, limit = [0], s.time_limit_s * 1000

        def choose(state, i):
            at = _jump(rng, clock, 300, 3000)
            if rng.random() < 0.02:
                clock[0] = limit + rng.choice([-1, 0, 2000])
                at = clock[0]
            r = rng.random()
            if r < 0.5 and state["moves"] < len(content["solution"]):
                b, k, leaves = content["solution"][state["moves"]]
                return {"brick": b, "out" if leaves else "to": k}, at
            live = [b for b in range(n) if state["layers"][b]]
            if r < 0.85 and live:
                b = rng.choice(live)
                places = jam_reach(content, state["at"], state["layers"], b)
                outs = [k for k in places if jam_exit(content, state["layers"], b, k) >= 0]
                if outs and rng.random() < 0.5:
                    return {"brick": b, "out": rng.choice(outs)}, at
                return {"brick": b, "to": rng.choice(places)}, at
            return rng.choice([{}, None, {"brick": 0}, {"brick": 0, "to": 0, "out": 0}, {"brick": n, "to": 0},
                               {"brick": -1, "to": 0}, {"brick": 0, "to": rows * cols}, {"brick": True, "to": 0},
                               {"brick": 0, "to": None, "out": None}, {"brick": 0, "to": "1"}, {"to": 1}]), at

        played, final = _drive(game, content, choose, 70)
        puzzle = {**content, "time_limit_s": s.time_limit_s, "bricks_asked": s.bricks, "extra_moves": s.extra_moves}
        cases.append({"puzzle": puzzle, "settings": {"rows": rows, "cols": cols, "bricks": bricks, "colours": colours,
                                                     "arrows": arrows, "frozen_gates": frozen, "ice_blocks": ice, "stacks": stacks,
                                                     "extra_moves": extra, "time_limit_s": s.time_limit_s},
                      "result": {"solved": final["solved"], "solved_ms": final.get("solved_ms"), "moves": final["moves"],
                                 "par": content["moves"], "out": content["layers"] - sum(final["layers"]),
                                 "layers": content["layers"], "finished": final["finished"]},
                      "reveal": game.reveal(content, final), "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": {}},
                      "issues": _issues_of(game.content_issues(content, None)), "fewest": len(content["solution"]), **played})
    return {"plays": cases}


def arrow_escape_play() -> dict:
    cases = []
    for seed in range(20):
        rng = random.Random(8600 + seed)
        s = ArrowSettings(size=5 + seed % 8, fill=rng.choice([0.4, 0.5, 0.65, 0.7, 0.75, 0.9]), max_free_start=1 + seed % 10,
                          time_limit_s=rng.choice([15, 60, 180]))
        game = ArrowEscape(s)
        content = game.generate(seed * 79 + 1, None, None)
        n = content["size"]
        clock, limit = [0], s.time_limit_s * 1000

        def choose(state, i):
            at = _jump(rng, clock, 100, 1200)
            if rng.random() < 0.02:
                clock[0] = limit + rng.choice([-1, 0, 900])
                at = clock[0]
            arrows = state["arrows"]
            there = [k for k, d in enumerate(arrows) if d != -1]
            r = rng.random()
            free = [k for k in there if arrow_leave(n, arrows, k)]
            if r < 0.6 and free:
                return {"tap": rng.choice(free)}, at
            if r < 0.8 and there:
                return {"tap": rng.choice(there)}, at
            if r < 0.88:
                return {"tap": rng.choice([k for k, d in enumerate(arrows) if d == -1] or [0])}, at
            return rng.choice([{}, None, {"tap": -1}, {"tap": n * n}, {"tap": True}, {"tap": "1"}, {"tap": 1.5}, {"tap": None}]), at

        played, final = _drive(game, content, choose, 80)
        puzzle = {**content, "time_limit_s": s.time_limit_s}
        cases.append({"puzzle": puzzle, "settings": {"size": s.size, "fill": s.fill, "max_free_start": s.max_free_start,
                                                     "time_limit_s": s.time_limit_s},
                      "arrows_made": s.arrows(),
                      "result": {"solved": final["solved"], "solved_ms": final.get("solved_ms"), "mistakes": final["mistakes"],
                                 "left": sum(d != -1 for d in final["arrows"]), "count": content["count"],
                                 "finished": final["finished"]},
                      "reveal": game.reveal(content, final), "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": {}},
                      "issues": _issues_of(game.content_issues(content, None)),
                      "solve": {"order": arrow_order(n, content["arrows"])}, **played})
    return {"plays": cases}


def light_toggle_play() -> dict:
    cases = []
    for seed in range(20):
        rng = random.Random(8700 + seed)
        s = ToggleSettings(size=3 + seed % 5, taps=3 + (seed * 3) % 18, time_limit_s=rng.choice([15, 60, 180]))
        game = LightToggle(s)
        content = game.generate(seed * 83 + 1, None, None)
        n = content["size"]
        clock, limit = [0], s.time_limit_s * 1000

        def choose(state, i):
            at = _jump(rng, clock, 100, 1500)
            if rng.random() < 0.02:
                clock[0] = limit + rng.choice([-1, 0, 900])
                at = clock[0]
            r = rng.random()
            if r < 0.45:
                left = [k for k in content["solution"] if True]
                return {"tap": rng.choice(content["solution"] if rng.random() < 0.7 else range(n * n))}, at
            if r < 0.6:
                return {"type": "undo"}, at
            if r < 0.68:
                return {"type": "restart"}, at
            if r < 0.85:
                return {"tap": rng.randrange(n * n)}, at
            return rng.choice([{}, None, {"tap": -1}, {"tap": n * n}, {"tap": True}, {"tap": "1"}, {"type": "redo"},
                               {"type": "undo", "tap": 0}, {"tap": None}]), at

        played, final = _drive(game, content, choose, 120)
        puzzle = {**content, "time_limit_s": s.time_limit_s}
        lit = sum(content["lights"])
        cases.append({"puzzle": puzzle, "settings": {"size": s.size, "taps": s.taps, "time_limit_s": s.time_limit_s},
                      "result": {"solved": final["solved"], "taps": final["taps"], "par": content["par"], "lit": lit,
                                 "lit_now": sum(final["lights"]), "finished": final["finished"]},
                      "reveal": game.reveal(content, final), "issues": _issues_of(game.content_issues(content, None)),
                      "solve": {"solution": toggle_fewest(n, content["lights"]), "par": content["par"]}, **played})
    return {"plays": cases}


def mirrors_play() -> dict:
    cases = []
    for seed in range(20):
        rng = random.Random(8800 + seed)
        s = MirrorSettings(size=5 + seed % 5, targets=1 + seed % 3, turns=2 + seed % 9, decoys=seed % 7, walls=seed % 6,
                           time_limit_s=rng.choice([15, 60, 180]))
        game = Mirrors(s)
        try:
            content = game.generate(seed * 89 + 3, None, None)
        except Exception:
            continue
        n = content["size"]
        clock, limit = [0], s.time_limit_s * 1000

        def choose(state, i):
            at = _jump(rng, clock, 100, 1500)
            if rng.random() < 0.02:
                clock[0] = limit + rng.choice([-1, 0, 900])
                at = clock[0]
            r = rng.random()
            wrong = [m for m, t, want in zip(content["mirrors"], state["tilts"], content["solution"]) if t != want]
            if r < 0.5 and wrong:
                return {"turn": rng.choice(wrong)}, at
            if r < 0.85:
                return {"turn": rng.choice(content["mirrors"])}, at
            non = [k for k in range(n * n) if k not in content["mirrors"]]
            return rng.choice([{"turn": rng.choice(non)}, {}, None, {"turn": -1}, {"turn": n * n}, {"turn": True},
                               {"turn": "1"}, {"turn": None}]), at

        played, final = _drive(game, content, choose, 60)
        from app.games.mirrors.game import lit_targets as mirror_lit
        puzzle = {**content, "time_limit_s": s.time_limit_s}
        cases.append({"puzzle": puzzle, "settings": {"size": s.size, "targets": s.targets, "turns": s.turns, "decoys": s.decoys,
                                                     "walls": s.walls, "time_limit_s": s.time_limit_s},
                      "result": {"solved": final["solved"], "solved_ms": final.get("solved_ms"), "taps": final["taps"],
                                 "lit": len(mirror_lit(content, final["tilts"])), "targets": len(content["targets"]),
                                 "finished": final["finished"]},
                      "reveal": game.reveal(content, final), "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": {}},
                      "issues": _issues_of(game.content_issues(content, None)), **played})
    return {"plays": cases}


def shape_fit_play() -> dict:
    cases = []
    for seed in range(20):
        rng = random.Random(8900 + seed)
        s = FitSettings(pieces=2 + seed % 9, time_limit_s=rng.choice([15, 60, 180]))
        game = ShapeFit(s)
        try:
            content = game.generate(seed * 97 + 1, None, None)
        except Exception:
            continue
        count, area = len(content["pieces"]), content["rows"] * content["cols"]
        clock, limit = [0], s.time_limit_s * 1000

        def choose(state, i):
            at = _jump(rng, clock, 200, 2500)
            if rng.random() < 0.02:
                clock[0] = limit + rng.choice([-1, 0, 900])
                at = clock[0]
            r = rng.random()
            if r < 0.5:
                p = rng.randrange(count)
                sol = content["solution"][p]
                return {"place": p, "turns": sol["turns"], "at": sol["at"]}, at
            if r < 0.65:
                return {"place": rng.randrange(count), "turns": rng.randrange(4), "at": rng.randrange(area)}, at
            if r < 0.75:
                return {"lift": rng.randrange(count)}, at
            return rng.choice([{}, None, {"place": 0}, {"place": count, "turns": 0, "at": 0}, {"place": 0, "turns": 4, "at": 0},
                               {"place": 0, "turns": 0, "at": area}, {"place": True, "turns": 0, "at": 0}, {"lift": count},
                               {"place": "0", "turns": 0, "at": 0}, {"lift": -1}]), at

        played, final = _drive(game, content, choose, 90)
        puzzle = {**content, "time_limit_s": s.time_limit_s}
        placed = [p for p in final["placed"] if p]
        cases.append({"puzzle": puzzle, "settings": {"pieces": s.pieces, "time_limit_s": s.time_limit_s},
                      "result": {"solved": final["solved"], "solved_ms": final.get("solved_ms"),
                                 "covered": sum(len(content["pieces"][i]) for i, p in enumerate(final["placed"]) if p),
                                 "area": sum(content["shape"]), "placed": len(placed), "pieces": count,
                                 "finished": final["finished"]},
                      "reveal": game.reveal(content, final), "timing": {"min_time_ms": game.min_time_ms(content), "fast_play": {}},
                      **played})
    return {"plays": cases}


def hooks() -> dict:
    """What each of La Promo's games overrides of `DailyGame`'s hooks (its registry's order): the hooks beyond play, the keys of
    its hints, whether it has waits and how it is played. `tests/contract/hooks.rs` lists them against the calls the engine offers."""
    from app.games.base import DailyGame
    from app.games.registry import GAMES

    names = ["min_time_ms", "fast_play", "play_copy", "content_issues", "hint_lock", "hint_unavailable", "current_try", "waiting_ms",
             "take_moves", "check_moves", "give_hint", "judge_ask", "addressed", "lock_content"]
    return {"games": {key: {"mode": game.mode.value, "hooks": [n for n in names if getattr(type(game), n) is not getattr(DailyGame, n)],
                            "hint_keys": list(game.hint_keys), "has_waits": bool(game.has_waits)}
                      for key, game in GAMES.items()}}


OUT.mkdir(exist_ok=True)
WRITERS = {
    "hooks": hooks,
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
    "a_day_as_play": a_day_as_play,
    "ballpark_play": ballpark_play,
    "daily_quiz_play": daily_quiz_play,
    "emoji_says_play": emoji_says_play,
    "globle_play": globle_play,
    "groups_play": groups_play,
    "guess_major_play": guess_major_play,
    "guess_place_play": guess_place_play,
    "guess_the_year_play": guess_the_year_play,
    "higher_lower_play": higher_lower_play,
    "lebanon_guessr_play": lebanon_guessr_play,
    "pin_it_play": pin_it_play,
    "sound_guess_play": sound_guess_play,
    "spot_difference_play": spot_difference_play,
    "this_or_that_play": this_or_that_play,
    "two_truths_play": two_truths_play,
    "word_of_the_day_play": word_of_the_day_play,
    "tube_sort_play": tube_sort_play,
    "light_up_play": light_up_play,
    "trail_play": trail_play,
    "safe_sweep_play": safe_sweep_play,
    "mini_golf_play": mini_golf_play,
    "cage_maths_play": cage_maths_play,
    "code_breaker_play": code_breaker_play,
    "make_24_play": make_24_play,
    "pipe_pairs_play": pipe_pairs_play,
    "sprint_2048_play": sprint_2048_play,
    "waterworks_play": waterworks_play,
    "beirut_traffic_play": beirut_traffic_play,
    "pixel_art_play": pixel_art_play,
    "crowns_play": crowns_play,
    "sun_moon_play": sun_moon_play,
    "brick_jam_play": brick_jam_play,
    "arrow_escape_play": arrow_escape_play,
    "light_toggle_play": light_toggle_play,
    "mirrors_play": mirrors_play,
    "shape_fit_play": shape_fit_play,
}
for name, write in WRITERS.items():
    # a game can be named with or without its `_play`: `number_chain` or `number_chain_play`
    if not sys.argv[1:] or name in sys.argv[1:] or name.removesuffix("_play") in sys.argv[1:]:
        (OUT / f"{name}.json").write_text(json.dumps(write()))
