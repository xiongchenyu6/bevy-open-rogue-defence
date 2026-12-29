#!/usr/bin/env python3
"""Plays many expeditions with `balance_sim` and tells how hard the gates are.

balance.py run OUT.jsonl [--heroes all] [--chapters 0-5] [--seeds 1-3] [--shards ..] [--idle] [--coarse] [-j 10]
balance.py show FILE.jsonl ..

`run` adds one line for every expedition to OUT.jsonl. `show` prints the shares of victories, how the
battles went on, and what every skill, family of bonds and piece of equipment was good for.
"""

import argparse
import json
import re
import statistics
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
# What somebody has earned who comes to a gate for the first time, having won every one before.
EARNED = [0, 147, 309, 486, 678, 885]


def heroes():
    source = (ROOT / "src/game/content.rs").read_text()
    table = source[source.index("HEROES: ") :]
    return re.findall(r'\bid: "([a-z_]+)"', table)[:12]


def numbers(text):
    """1,4-6 -> [1, 4, 5, 6]"""
    found = []
    for part in text.split(","):
        first, _, last = part.partition("-")
        found += range(int(first), int(last or first) + 1)
    return found


def run(options):
    who = heroes() if options.heroes == "all" else options.heroes.split(",")
    earned = numbers(options.shards) if options.shards else EARNED
    battles = [
        [hero, str(chapter), str(seed), f"shards={earned[chapter % len(earned)]}"]
        + [f"{what}={value}" for what, value in (("health", options.health), ("damage", options.damage)) if value]
        + (["idle"] if options.idle else [])
        + (["coarse"] if options.coarse else [])
        for seed in numbers(options.seeds)
        for chapter in numbers(options.chapters)
        for hero in who
    ]

    def fight(words):
        done = subprocess.run([options.binary, *words], capture_output=True, text=True)
        lines = [line for line in done.stdout.splitlines() if line.startswith("{")]
        if done.returncode or not lines:
            told = re.findall(r"panicked at .*\n.*", done.stderr) or [done.stderr[-600:]]
            print(" ".join(words), "broke:", *told, file=sys.stderr)
            return None
        return lines[-1]

    with ThreadPoolExecutor(options.jobs) as pool, open(options.out, "a") as out:
        for line in pool.map(fight, battles):
            if line:
                print(line, file=out, flush=True)


def share(part, whole):
    return f"{100 * part / whole:4.0f}%" if whole else "   –"


def middle(values):
    values = list(values)
    return statistics.median(values) if values else float("nan")


def worth(runs, carried):
    """For everything `carried` names: in how many runs, and how much more often those were won than
    runs of the same gate without it."""
    names = sorted({name for run in runs for name in carried(run)})
    rows = []
    for name in names:
        have = [run for run in runs if name in carried(run)]
        better, weight = 0.0, 0
        for chapter in {run["chapter"] for run in have}:
            here = [run for run in runs if run["chapter"] == chapter]
            some = [run["victory"] for run in here if name in carried(run)]
            others = [run["victory"] for run in here if name not in carried(run)]
            if some and others:
                pairs = min(len(some), len(others))
                better += pairs * (statistics.mean(some) - statistics.mean(others))
                weight += pairs
        rows.append((name, len(have), better / weight if weight else 0.0))
    return rows


def show(options):
    runs = [json.loads(line) for file in options.files for line in open(file) if line.strip()]
    chapters = sorted({run["chapter"] for run in runs})
    print(f"{len(runs)} expeditions\n\nvictories{'':14}", *(f"gate {c + 1:<2}" for c in chapters), "  all")
    for hero in sorted({run["hero"] for run in runs}) + ["everybody"]:
        mine = [run for run in runs if hero in (run["hero"], "everybody")]
        cells = [[run["victory"] for run in mine if run["chapter"] == c] for c in chapters] + [
            [run["victory"] for run in mine]
        ]
        print(f"{hero:22}", *(f"{share(sum(cell), len(cell)):>7}" for cell in cells))

    print("\ngate  lost at (min)  lives lost  gate falls  level  minutes with pages  ms a step")
    for c in chapters:
        here = [run for run in runs if run["chapter"] == c]
        lost = sorted(run["seconds"] / 60 for run in here if not run["victory"])
        print(
            f"{c + 1:4}  {' '.join(f'{t:.0f}' for t in lost[:: max(1, len(lost) // 6)]):13}"
            f"  {statistics.mean(len(run['deaths']) for run in here):10.1f}"
            f"  {statistics.mean(len(run['gate_falls']) for run in here):10.1f}"
            f"  {middle(run['level'] for run in here):5.0f}  {middle(run['minutes'] for run in here):18.0f}"
            f"  {middle(run['step_ms'] for run in here):9.2f}"
        )

    print("\nseconds a lord lives", *(f"{5 * (n + 1):>5} min" for n in range(5)))
    for c in chapters:
        fell = [run["lords_fell"] for run in runs if run["chapter"] == c]
        lived = [middle(times[n] - 300 * (n + 1) for times in fell if len(times) > n) for n in range(5)]
        print(f"gate {c + 1:15}", *(f"{seconds:9.0f}" for seconds in lived))

    print("\nmiddle values at minute", *(f"{m:>6}" for m in range(3, 26, 3)))
    for c in chapters:
        curves = [run["curve"] for run in runs if run["chapter"] == c]
        for what in ("level", "strength", "agility", "intelligence", "attack", "attacks_a_second", "spell_power", "armor", "max_life", "dps", "thrown", "life", "gate", "foes"):
            cells = [
                middle(curve[m - 1][what] for curve in curves if len(curve) >= m)
                for m in range(3, 26, 3)
            ]
            print(f"gate {c + 1} {what:16}", *(f"{cell:6.4g}" for cell in cells))

    done = {}
    for run in runs:
        for name, (rank, part) in run["skills"].items():
            done.setdefault(name, []).append((rank, part))
    print("\nskill                carried  rank  damage  won more often")
    for name, count, better in sorted(worth(runs, lambda run: run["skills"]), key=lambda row: -row[2]):
        ranks, parts = zip(*done[name])
        print(
            f"{name:20} {count:7}  {statistics.mean(ranks):4.1f}  {share(statistics.mean(parts), 1)}  {100 * better:+6.0f}"
        )
    for what in ("bonds", "equipment", "commanders"):
        print(f"\n{what:20} carried  won more often")
        for name, count, better in sorted(worth(runs, lambda run: run[what]), key=lambda row: -row[2]):
            print(f"{name:20} {count:7}  {100 * better:+6.0f}")
    print("\ndamage of", *(f"{what} {share(statistics.mean(run['damage'][what] for run in runs), 1)}" for what in runs[0]["damage"]))


def main():
    words = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parts = words.add_subparsers(required=True)
    one = parts.add_parser("run")
    one.add_argument("out")
    one.add_argument("--heroes", default="all")
    one.add_argument("--chapters", default="0-5")
    one.add_argument("--seeds", default="1-3")
    one.add_argument("--shards", help="spent on training, one number or one for every chapter")
    one.add_argument("--health", help="times the health of all foes, to try it out")
    one.add_argument("--damage", help="times their damage")
    one.add_argument("--idle", action="store_true")
    one.add_argument("--coarse", action="store_true", help="thirty steps a second")
    one.add_argument("-j", "--jobs", type=int, default=10)
    one.add_argument("--binary", default=str(ROOT / "target/debug/balance_sim"))
    one.set_defaults(do=run)
    two = parts.add_parser("show")
    two.add_argument("files", nargs="+")
    two.set_defaults(do=show)
    options = words.parse_args()
    options.do(options)


if __name__ == "__main__":
    main()
