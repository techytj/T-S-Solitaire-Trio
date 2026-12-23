#!/usr/bin/env python3
"""Serves the web version of T&S Solitaire Trio from this folder.
   python3 serve.py [port]   (default 8770)
Every reply says "check for a newer copy first", so a reload always gets the
latest version once it's deployed. The program and text files are sent
compressed (about a third of the size); pictures and sounds already are."""
import functools, gzip, http.server, io, os, sys, threading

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

class Handler(http.server.SimpleHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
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
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8770
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "site")
    http.server.ThreadingHTTPServer(("", port), functools.partial(Handler, directory=root)).serve_forever()
