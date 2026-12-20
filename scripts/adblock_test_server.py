#!/usr/bin/env python3
"""Controlled local HTTP server to verify ad/tracker blocking in LIGHTNING Browser."""

from http.server import BaseHTTPRequestHandler, HTTPServer

HITS = {"ad": 0, "tracker": 0, "content": 0}

HTML = """<!doctype html>
<html>
<head><meta charset="utf-8"><title>LIGHTNING Adblock Test Page</title></head>
<body>
  <h1>LIGHTNING Adblock Verification</h1>
  <p id="status">Loading test resources...</p>
  <script src="http://ads.lightning-test.local:8765/ad.js"></script>
  <img src="http://tracker.lightning-test.local:8765/pixel.gif" alt="tracker" width="1" height="1">
  <script>
    document.getElementById('status').textContent = 'Test page loaded. Check server console for hit counts.';
  </script>
</body>
</html>
"""


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/":
            HITS["content"] += 1
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.end_headers()
            self.wfile.write(HTML.encode("utf-8"))
        elif "ad.js" in self.path:
            HITS["ad"] += 1
            self.send_response(200)
            self.send_header("Content-Type", "application/javascript")
            self.end_headers()
            self.wfile.write(b"// ad fixture")
        elif "pixel.gif" in self.path:
            HITS["tracker"] += 1
            self.send_response(204)
            self.end_headers()
        else:
            self.send_response(404)
            self.end_headers()
        print(f"[HITS] {HITS}", flush=True)


if __name__ == "__main__":
    addr = ("127.0.0.1", 8765)
    print(f"Serving test page on http://{addr[0]}:{addr[1]}/", flush=True)
    HTTPServer(addr, Handler).serve_forever()
