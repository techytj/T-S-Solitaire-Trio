#!/usr/bin/env python3
"""Serves the web version of T&S Solitaire Trio from this folder.
   python3 serve.py [port] [--saves]   (default 8770)
--saves keeps a copy of every device's progress in the "saves" folder beside this
program, so a deleted app or a new device can get it back. There are no passwords:
anyone who can open the game can see the players' names and restore a copy, so only
use it on a home network.
Every reply says "check for a newer copy first", so a reload always gets the
latest version once it's deployed. The program and text files are sent
compressed (about a third of the size); pictures and sounds already are."""
import functools, gzip, hashlib, http.server, io, json, os, re, sys, threading, time

SMALLER = (".wasm", ".js", ".html", ".svg", ".webmanifest", ".json")
packed, lock = {}, threading.Lock()

def pack(path):
    """The compressed file, made once and again whenever the file changes."""
    st = os.stat(path)
    key = (st.st_mtime_ns, st.st_size)
    with lock:
        if packed.get(path, (None,))[0] != key:
            with open(path, "rb") as f:
                packed[path] = (key, gzip.compress(f.read(), 9))
        return packed[path][1]

SAVES = None  # the folder, with --saves
KEEP, BIGGEST = 100, 4 << 20
KEY = re.compile(r"tstrio\.(progress(-[23])?|player)")
NAME = re.compile(r"[0-9a-f]{24}(-before)?")
saving = threading.Lock()

def players(data):
    """Who is in a copy: name, wins and XP (from the game's own files)."""
    out = []
    for i, k in enumerate(("tstrio.progress", "tstrio.progress-2", "tstrio.progress-3")):
        try:
            p = json.loads(data.get(k) or "null")
            if isinstance(p, dict):
                wins = sum(int(s.get("won", 0)) for s in p.get("stats", {}).values())
                xp = int(p.get("xp", 0))
                if wins or xp:
                    out.append({"name": str(p.get("name") or f"Player {i + 1}")[:40], "wins": wins, "xp": xp})
        except (ValueError, TypeError, AttributeError):
            pass
    return out

def read_save(name):
    with open(os.path.join(SAVES, name + ".json"), encoding="utf-8") as f:
        return json.load(f)

def list_saves():
    out = []
    for f in os.listdir(SAVES):
        try:
            s = read_save(f[:-5]) if NAME.fullmatch(f[:-5]) and f.endswith(".json") else None
            if s:
                out.append({"name": f[:-5], "device": s["device"], "at": s["at"], "players": s["players"]})
        except (OSError, ValueError, KeyError):
            pass
    return sorted(out, key=lambda s: -s["at"])

def write_save(secret, body):
    """Keeps a device's progress under a name made from its secret id, which is never
    listed: only the device itself can replace its copy."""
    sent = json.loads(body)
    data = {k: v for k, v in sent["data"].items() if KEY.fullmatch(k) and isinstance(v, str)}
    who = players(data)
    if not who:
        raise ValueError("nothing played yet")
    name = hashlib.sha256(secret.encode()).hexdigest()[:24]
    path = os.path.join(SAVES, name + ".json")
    with saving:
        try:
            # started over: the copy with more in it stays, under another name
            if sum(p["xp"] for p in read_save(name)["players"]) > sum(p["xp"] for p in who):
                os.replace(path, os.path.join(SAVES, name + "-before.json"))
        except (OSError, ValueError, KeyError, TypeError):
            pass
        with open(path + ".new", "w", encoding="utf-8") as f:
            json.dump({"device": str(sent.get("device", "Device"))[:40], "at": int(time.time()), "players": who, "data": data}, f)
        os.replace(path + ".new", path)
        for old in list_saves()[KEEP:]:
            os.remove(os.path.join(SAVES, old["name"] + ".json"))
    return name

class Handler(http.server.SimpleHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    def reply(self, value, code=200):
        body = json.dumps(value).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
    def do_GET(self):
        at = self.path.split("?")[0]
        if not SAVES or not (at == "/saves" or at.startswith("/saves/")):
            return super().do_GET()
        if at == "/saves":
            return self.reply(list_saves())
        name = at[7:]
        try:
            return self.reply(read_save(name)["data"] if NAME.fullmatch(name) else None, 200 if NAME.fullmatch(name) else 404)
        except (OSError, ValueError, KeyError):
            return self.reply(None, 404)
    def do_PUT(self):
        # (another website can't send this: browsers ask first for a PUT, and get no yes)
        secret, size = self.path[7:], self.headers.get("Content-Length", "")
        if not SAVES or not self.path.startswith("/saves/") or not re.fullmatch(r"[0-9a-f]{32}", secret) or not size.isdigit() or int(size) > BIGGEST:
            self.close_connection = True
            return self.reply(None, 400)
        body = self.rfile.read(int(size))
        try:
            self.reply({"name": write_save(secret, body)})
        except (ValueError, KeyError, TypeError, AttributeError):
            self.reply(None, 400)
        except OSError:
            self.reply(None, 500)
    def send_head(self):
        path = self.translate_path(self.path)
        if os.path.isdir(path):
            path = os.path.join(path, "index.html")
        takes = "gzip" in self.headers.get("Accept-Encoding", "")
        # (a "has it changed?" question goes the usual way: it's answered without the file)
        if not takes or "If-Modified-Since" in self.headers and self.fresh(path) or not path.endswith(SMALLER) or not os.path.isfile(path):
            return super().send_head()
        body = pack(path)
        self.send_response(200)
        self.send_header("Content-Type", self.guess_type(path))
        self.send_header("Content-Encoding", "gzip")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Last-Modified", self.date_time_string(os.stat(path).st_mtime))
        self.end_headers()
        return io.BytesIO(body)
    def fresh(self, path):
        try:
            return self.headers["If-Modified-Since"] == self.date_time_string(os.stat(path).st_mtime)
        except OSError:
            return False
    def end_headers(self):
        self.send_header("Cache-Control", "no-cache")
        self.send_header("Vary", "Accept-Encoding")
        super().end_headers()
    def log_message(self, *a):
        pass

if __name__ == "__main__":
    args = [a for a in sys.argv[1:] if a != "--saves"]
    port = int(args[0]) if args else 8770
    here = os.path.dirname(os.path.abspath(__file__))
    if "--saves" in sys.argv:
        SAVES = os.path.join(here, "saves")
        os.makedirs(SAVES, exist_ok=True)
    root = os.path.join(here, "site")
    http.server.ThreadingHTTPServer(("", port), functools.partial(Handler, directory=root)).serve_forever()
