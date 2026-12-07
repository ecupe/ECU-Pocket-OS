import sys
sys.stdout.reconfigure(encoding="utf-8")
M = {"▌":"▐","▐":"▌","◢":"◣","◣":"◢","◥":"◤","◤":"◥"}
def mirror(s): return "".join(M.get(c,c) for c in reversed(s))
rows = [
 ("▄▄                ", " "),
 ("▀███▄▄          ▄▄", "▄"),
 (" ▀▀█████▄▄     ▐██", "█"),
 ("   ▄▄▄▀████▄▄  ███", "▀"),
 ("    ▀▀█████████▄██", "▄"),
 ("       ▀▀▀████████", "█"),
 ("          ▀▀▀█████", "█"),
 ("              ▄█▀▀", "▀"),
 ("             ▀▀   ", " "),
]
out = [l + c + mirror(l) for l,c in rows]
print("\n".join(out))
open("eagle.txt","w",encoding="utf-8").write("\n".join(r.rstrip() for r in out)+"\n")
