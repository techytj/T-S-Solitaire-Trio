#!/usr/bin/env python3
"""Serves the web version of T&S Solitaire Trio from this folder.
   python3 serve.py [port]   (default 8770)
Every reply says "check for a newer copy first", so a reload always gets the
latest version once it's deployed."""
import functools, http.server, os, sys

class Handler(http.server.SimpleHTTPRequestHandler):
    def end_headers(self):
        self.send_header("Cache-Control", "no-cache")
        super().end_headers()
    def log_message(self, *a):
        pass

port = int(sys.argv[1]) if len(sys.argv) > 1 else 8770
root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "site")
http.server.ThreadingHTTPServer(("", port), functools.partial(Handler, directory=root)).serve_forever()
