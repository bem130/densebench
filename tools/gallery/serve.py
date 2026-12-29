"""Local-only preview of the explicitly listed rendering fixtures."""
import argparse
import json
import mimetypes
import os
import subprocess
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import urlsplit


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FRAMES = ROOT / "target/gallery"
REV = subprocess.check_output(["git", "rev-parse", "--short", "HEAD"], cwd=ROOT, text=True).strip()


def assets():
    rows = json.loads((HERE / "catalog.json").read_text(encoding="utf-8"))
    has_canvas = (FRAMES / "paint.js").is_file()
    return [row for row in rows if (FRAMES / row["file"]).is_file()
            and (has_canvas or not row["file"].endswith("-canvas.json"))]


class Gallery(BaseHTTPRequestHandler):
    def handle(self):
        # A tab may navigate away while the browser is still reading a frame.
        try:
            super().handle()
        except ConnectionError:
            pass

    def do_HEAD(self):
        self.do_GET()

    def do_GET(self):
        name = urlsplit(self.path).path
        rows = assets()
        files = {"/": HERE / "index.html", "/gallery.js": HERE / "gallery.js",
                 "/gallery.css": HERE / "gallery.css", "/workspace.html": FRAMES / "workspace.html"}
        files.update({"/" + row["file"]: FRAMES / row["file"] for row in rows})
        if name == "/catalog.json":
            body = json.dumps({"rev": REV, "items": rows,
                               "workspace": files["/workspace.html"].is_file()}).encode()
            mime = "application/json"
        elif name in files and files[name].is_file():
            body = files[name].read_bytes()
            mime = mimetypes.guess_type(str(files[name]))[0] or "application/octet-stream"
            if name.endswith(".js"):
                mime = "text/javascript"
        else:
            self.send_error(404)
            return
        self.send_response(200)
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Content-Type", mime)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(body)

    def log_message(self, *args):
        pass


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--port", type=int, default=4185)
    parser.add_argument("--check", action="store_true", help="run browser checks on a temporary port")
    parser.add_argument("--all", action="store_true", help="require all native and reference captures")
    args = parser.parse_args()
    if args.all and not args.check:
        parser.error("--all requires --check")
    with ThreadingHTTPServer(("127.0.0.1", 0 if args.check else args.port), Gallery) as http:
        url = f"http://127.0.0.1:{http.server_port}/"
        print(url, flush=True)
        if args.check:
            worker = threading.Thread(target=http.serve_forever, daemon=True)
            worker.start()
            try:
                command = ["node", str(HERE / "check.mjs")]
                if args.all:
                    command.append("--all")
                subprocess.run(command, env={**os.environ, "DBDS_GALLERY_URL": url}, check=True)
            finally:
                http.shutdown()
                worker.join()
        else:
            http.serve_forever()
