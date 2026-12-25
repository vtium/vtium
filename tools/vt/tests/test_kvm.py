#!/usr/bin/env python3
"""tools/vt/kvm.py against a stand-in JetKVM: a real HTTP server that checks
the token and the arguments, and draws a screen of four colors."""

import http.server
import json
import pathlib
import subprocess
import tempfile
import threading
import unittest
import urllib.parse

TOOL = pathlib.Path(__file__).parent.parent / "kvm.py"
TOKEN = "jk_test"
COLORS = ("red", "lime", "blue", "white")


def ffmpeg(*arguments):
    return subprocess.run(["ffmpeg", "-v", "error", *arguments], check=True, capture_output=True).stdout


def picture(width, height, quarter=None):
    """The whole screen, or one quarter of it, as a JPEG."""
    colors = COLORS if quarter is None else (COLORS[quarter],)
    each = (width // 2, height // 2) if quarter is None else (width, height)
    inputs = [w for c in colors for w in ("-f", "lavfi", "-i", f"color={c}:s={each[0]}x{each[1]}")]
    stack = ["-filter_complex", "xstack=inputs=4:layout=0_0|w0_0|0_h0|w0_h0"] if len(colors) == 4 else []
    return ffmpeg(*inputs, *stack, "-frames:v", "1", "-f", "mjpeg", "-")


class Jet(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def answer(self, code, body):
        self.send_response(code)
        self.end_headers()
        self.wfile.write(body if isinstance(body, bytes) else json.dumps(body).encode())

    def allowed(self):
        if self.headers["Authorization"] == f"Bearer {TOKEN}":
            return True
        self.answer(401, {"error": {"message": "no such token"}})
        return False

    def do_GET(self):
        if not self.allowed():
            return
        width, height = self.server.source
        view = min(1, 1280 / width)
        query = urllib.parse.parse_qs(urllib.parse.urlparse(self.path).query)
        if "region" not in query:
            return self.answer(200, picture(int(width * view), int(height * view)))
        x, y, w, h = map(int, query["region"][0].split(","))
        self.answer(200, picture(int(w / view), int(h / view), (x > 0) + 2 * (y > 0)))

    def do_POST(self):
        if not self.allowed():
            return
        call = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        name, arguments = call["params"]["name"], call["params"]["arguments"]
        if name == "type_text" and not 1 <= len(arguments["text"]) <= 2000:
            return self.answer(200, {"result": {"isError": True, "content": [{"text": "too long"}]}})
        if arguments.get("keys") == "nokey":
            return self.answer(200, {"result": {"isError": True, "content": [{"text": "unknown key"}]}})
        self.server.calls.append((name, arguments))
        self.answer(200, {"result": {"content": []}})


class KvmTest(unittest.TestCase):
    def setUp(self):
        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Jet)
        self.server.calls, self.server.source = [], (1920, 1080)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.addCleanup(self.server.server_close)
        self.addCleanup(self.server.shutdown)
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.home = pathlib.Path(folder.name)
        (self.home / "box").mkdir()
        (self.home / "box/jetkvm.host").write_text(f"127.0.0.1:{self.server.server_port}\n")
        self.token(TOKEN)

    def token(self, text, mode=0o600):
        path = self.home / "box/jetkvm.token"
        path.write_text(text + "\n")
        path.chmod(mode)

    def run_tool(self, *steps):
        return subprocess.run([TOOL, "box", *steps], env={"XDG_CONFIG_HOME": str(self.home), "PATH": "/usr/bin:/bin"},
                              capture_output=True, text=True)

    def test_a_stream_of_steps_reaches_the_keyboard_in_order(self):
        (self.home / "pw").write_text("s3cret\n")
        done = self.run_tool("type", "me", "key", "enter", "file", str(self.home / "pw"), "key", "down*3", "key", "ctrl+c")
        self.assertEqual((done.returncode, done.stdout, done.stderr), (0, "", ""))
        self.assertEqual(self.server.calls, [
            ("type_text", {"text": "me"}), ("press_key", {"keys": "enter", "repeat": 1}),
            ("type_text", {"text": "s3cret"}), ("press_key", {"keys": "down", "repeat": 3}),
            ("press_key", {"keys": "ctrl+c", "repeat": 1})])

    def test_long_text_goes_in_parts_the_jetkvm_takes(self):
        text = "a" * 2000 + "b" * 5
        self.assertEqual(self.run_tool("type", text).returncode, 0)
        self.assertEqual("".join(a["text"] for _, a in self.server.calls), text)

    def test_a_failed_step_is_named_and_ends_the_stream(self):
        done = self.run_tool("type", "a", "key", "nokey", "type", "b")
        self.assertEqual((done.returncode, done.stderr), (1, "kvm: step 2, key: unknown key\n"))
        self.assertEqual(len(self.server.calls), 1)

    def test_a_bad_step_stops_the_run_before_any_key(self):
        for bad in (("type", "a", "press", "b"), ("type", "a", "wait", "soon"), ("type", "a", "key")):
            self.assertEqual(self.run_tool(*bad).returncode, 2, bad)
        self.assertEqual(self.server.calls, [])

    def test_a_token_that_others_can_read_is_not_used(self):
        self.token(TOKEN, 0o644)
        done = self.run_tool("type", "a")
        self.assertEqual((done.returncode, self.server.calls), (1, []))
        self.assertIn("chmod 600", done.stderr)

    def test_a_refused_token_gives_the_reason_and_not_the_token(self):
        self.token("jk_wrong")
        done = self.run_tool("type", "a")
        self.assertEqual(done.returncode, 1)
        self.assertIn("401: no such token", done.stderr)
        self.assertNotIn("jk_wrong", done.stderr)

    def test_a_screen_comes_at_its_own_size_with_each_quarter_in_place(self):
        want = {"red": (255, 0, 0), "lime": (0, 255, 0), "blue": (0, 0, 255), "white": (255, 255, 255)}
        for size in ((1920, 1080), (1024, 768)):
            self.server.source = size
            path = self.home / "a.png"
            done = self.run_tool("shot", str(path))
            self.assertEqual(done.returncode, 0, done.stderr)
            pixels = ffmpeg("-i", str(path), "-f", "rawvideo", "-pix_fmt", "rgb24", "-")
            self.assertEqual(len(pixels), size[0] * size[1] * 3)
            for number, color in enumerate(COLORS):
                x = size[0] // 4 + (number % 2) * size[0] // 2
                y = size[1] // 4 + (number // 2) * size[1] // 2
                at = (y * size[0] + x) * 3
                for got, expected in zip(pixels[at:at + 3], want[color]):
                    self.assertAlmostEqual(got, expected, delta=12, msg=f"{size} {color}")


if __name__ == "__main__":
    unittest.main()
