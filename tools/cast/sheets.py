"""sheets.py <first seed> <count> [names...] > jobs.json   concept sheets of the cast as a job list for tools/art/pics.py"""
import json
import os
import sys
import zlib

d = json.load(open(f"{os.path.dirname(os.path.abspath(__file__))}/cast.json")); first, n, names = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3:]; out = []
for name, c in d["cast"].items():
    if names and name not in names: continue
    for k in range(first, first + n): out.append({"out": f"rogue/cast/sheets/{name}.{k}.png", "label": f"{name} {k}", "size": "1280x1024" if c["style"] == "beast" else "1024x1280", "seed": zlib.crc32(name.encode()) % 10000 + k, "prompt": d["style_" + c["style"]] + " " + c["text"]})
print(json.dumps(out))
