"""pics.py <jobs.json> [--turn 6] [--sheet out.jpg] [--cols 6] [--cell 420x520]
Runs on gz-pc inside `far.sh gpu`, so it already owns the card: paints the next --turn missing pictures of the list, then makes a contact sheet of what is there.
jobs: [{"out": "rogue/cast/sheets/x.0.png", "size": "1024x1280", "seed": 1, "prompt": "...", "refs": ["rogue/..png"], "model": "klein", "steps": 4, "label": "x 0"}]; paths relative to $GAMES_ART"""
import argparse, json, os, subprocess, time
G = os.environ.get("GAMES_ART", os.path.expanduser("~/games-art"))
ap = argparse.ArgumentParser(); ap.add_argument("jobs"); ap.add_argument("--turn", type=int, default=6); ap.add_argument("--sheet"); ap.add_argument("--cols", type=int, default=6); ap.add_argument("--cell", default="420x520"); a = ap.parse_args()
jobs = json.load(open(a.jobs)); full = lambda p: p if p.startswith("/") else f"{G}/{p}"; missing = [j for j in jobs if not os.path.exists(full(j["out"]))]
for j in missing[:a.turn]:
    out = full(j["out"]); os.makedirs(os.path.dirname(out), exist_ok=True); refs = [x for r in j.get("refs", []) for x in ("-r", full(r))]; t = time.time()
    r = subprocess.run([f"{G}/tools/sd.sh", j.get("model", "klein"), out, j["size"], str(j["seed"]), j["prompt"], *refs, *j.get("args", [])], capture_output=True, text=True, env={**os.environ, "STEPS": str(j.get("steps", ""))})
    print("ok  " if os.path.exists(out) else "FAIL " + r.stderr[-300:], os.path.basename(out), round(time.time() - t), "s", flush=True)
print("LEFT", max(len(missing) - a.turn, 0), flush=True)
if a.sheet:
    from PIL import Image, ImageDraw
    w, h = map(int, a.cell.split("x")); have = [j for j in jobs if os.path.exists(full(j["out"]))]; rows = (len(have) + a.cols - 1) // a.cols
    sheet = Image.new("RGB", (w * a.cols, h * max(rows, 1)), (30, 30, 34)); d = ImageDraw.Draw(sheet)
    for k, j in enumerate(have):
        im = Image.open(full(j["out"])).convert("RGB"); im.thumbnail((w - 6, h - 6)); x, y = k % a.cols * w, k // a.cols * h
        sheet.paste(im, (x + (w - im.width) // 2, y + (h - im.height) // 2)); d.text((x + 8, y + 6), j.get("label", os.path.basename(j["out"])), fill=(255, 230, 120))
    os.makedirs(os.path.dirname(os.path.abspath(a.sheet)), exist_ok=True); sheet.save(a.sheet, quality=84)
