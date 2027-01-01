"""Serve one installer to a monify_integration test build on loopback only."""
import hashlib
import json
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
import sys

path = Path(sys.argv[1])
data = path.read_bytes()
metadata = json.dumps({
    "tag_name": "v"+sys.argv[2], "draft": False, "prerelease": False,
    "assets": [{"name": "Monify-Setup-x64.exe", "id": 1, "size": len(data),
                "digest": "sha256:"+hashlib.sha256(data).hexdigest()}]
}).encode()

class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/releases/latest":
            body, mime = metadata, "application/json"
        elif self.path == "/releases/assets/1":
            body, mime = data, "application/octet-stream"
        else:
            return self.send_error(404)
        self.send_response(200)
        self.send_header("Content-Type", mime)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

with HTTPServer(("127.0.0.1",39177), Handler) as server:
    server.timeout = 75
    for _ in range(2):
        server.handle_request()
