#!/usr/bin/env python3
"""Works a test machine's console through a JetKVM: a stream of key presses,
typed text and screenshots of what the display really shows.

  kvm.py MACHINE STEP...

  type TEXT    type TEXT, without Enter
  file PATH    type what the file PATH holds, without its last newline and
               without showing it, for a password
  key KEYS     press a key or a combination: enter, esc, f5, ctrl+c
  key KEYS*N   press it N times
  wait SECS    wait
  shot PATH    save the screen as a PNG

The steps run in order, and the first that fails ends the run and is named.
For example, to log in and look:

  kvm.py laptop type me key enter wait 1 file ~/pw key enter wait 2 shot a.png

~/.config/MACHINE/jetkvm.host holds the JetKVM's address, and
~/.config/MACHINE/jetkvm.token its API token. The token comes from the
JetKVM's web page, under Settings > Access > Agents and API. Screenshots need
the View role, and keys the Control role. The token file must be closed to
other users. The JetKVM takes both over plain HTTP, so use a trusted network,
and its web page shows the text that a token types.

The JetKVM sends JPEG, at most 1280x720 for one picture. A larger screen is
fetched in four quarters and joined with ffmpeg, so a 1920x1080 screen comes
at its own size. The quarters are four moments: hold the screen still. JPEG
is right for judging a layout, and shot.sh reads the exact pixels.

Exit status: 0, 1 when a step fails, and 2 for a usage error.
"""

import json
import os
import pathlib
import struct
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

TYPE_MAX = 2000  # characters the JetKVM types in one call
STEPS = ("type", "file", "key", "wait", "shot")


class Failed(Exception):
    """A step that did not work, with the reason to print."""


class Kvm:
    def __init__(self, host, token):
        self.host, self.token = host, token

    def fetch(self, path, body=None):
        request = urllib.request.Request(
            f"http://{self.host}{path}",
            data=None if body is None else json.dumps(body).encode(),
            headers={"Authorization": f"Bearer {self.token}"},
        )
        try:
            with urllib.request.urlopen(request, timeout=90) as reply:
                return reply.read()
        except urllib.error.HTTPError as error:
            try:
                why = json.loads(error.read())["error"]["message"]
            except (ValueError, KeyError, TypeError):
                why = error.reason
            raise Failed(f"the JetKVM answered {error.code}: {why}") from None
        except OSError as error:
            raise Failed(f"cannot reach the JetKVM at {self.host}: {error}") from None

    def tool(self, name, **arguments):
        call = {"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": {"name": name, "arguments": arguments}}
        reply = json.loads(self.fetch("/api/mcp", call))
        if "error" in reply:
            raise Failed(reply["error"]["message"])
        if reply["result"].get("isError"):
            raise Failed(" ".join(c.get("text", "") for c in reply["result"]["content"]))

    def type(self, text):
        for at in range(0, len(text), TYPE_MAX):
            self.tool("type_text", text=text[at:at + TYPE_MAX])

    def key(self, keys):
        name, star, count = keys.rpartition("*")
        self.tool("press_key", keys=name if star else keys, repeat=int(count) if star else 1)

    def shot(self, path):
        whole = self.fetch("/api/screenshot")
        width, height = jpeg_size(whole)
        half_w, half_h = width // 2, height // 2
        parts = [whole]
        corner = self.fetch(f"/api/screenshot?region=0,0,{half_w},{half_h}")
        if jpeg_size(corner)[0] > half_w:
            parts = [corner] + [
                self.fetch(f"/api/screenshot?region={x},{y},{half_w},{half_h}")
                for x, y in ((half_w, 0), (0, half_h), (half_w, half_h))
            ]
        join(parts, path)


def jpeg_size(data):
    """The width and height that a JPEG's frame header gives."""
    at = 2
    while data[:2] == b"\xff\xd8" and at + 9 <= len(data) and data[at] == 0xFF:
        kind, length = data[at + 1], struct.unpack(">H", data[at + 2:at + 4])[0]
        if 0xC0 <= kind <= 0xCF and kind not in (0xC4, 0xC8, 0xCC):
            height, width = struct.unpack(">HH", data[at + 5:at + 9])
            return width, height
        at += 2 + length
    raise Failed("the JetKVM sent a screenshot that is not a JPEG")


def join(parts, path):
    """Writes one JPEG, or four quarters in reading order, as the PNG path."""
    with tempfile.TemporaryDirectory() as folder:
        command = ["ffmpeg", "-v", "error", "-y"]
        for number, part in enumerate(parts):
            name = pathlib.Path(folder, f"{number}.jpg")
            name.write_bytes(part)
            command += ["-i", str(name)]
        if len(parts) == 4:
            command += ["-filter_complex", "xstack=inputs=4:layout=0_0|w0_0|0_h0|w0_h0"]
        done = subprocess.run(command + ["-frames:v", "1", "-f", "image2", "-c:v", "png", path],
                              capture_output=True, text=True)
        if done.returncode:
            raise Failed(f"ffmpeg: {done.stderr.strip()}")


def usage(why):
    print(f"kvm: {why}\n", file=sys.stderr)
    print("\n".join(__doc__.splitlines()[3:13]), file=sys.stderr)
    raise SystemExit(2)


def read_steps(words):
    """The steps as (name, value) pairs, all checked before any runs."""
    if not words or len(words) % 2:
        usage("each step is a word and its value")
    steps = list(zip(words[::2], words[1::2]))
    for name, value in steps:
        if name not in STEPS:
            usage(f"no step is called {name}")
        try:
            if name == "wait" and not 0 <= float(value) <= 600:
                raise ValueError
            if name == "key" and "*" in value and int(value.rpartition("*")[2]) < 1:
                raise ValueError
        except ValueError:
            usage(f"{name} cannot take {value}")
    return steps


def connect(machine):
    folder = pathlib.Path(os.environ.get("XDG_CONFIG_HOME") or "~/.config").expanduser() / machine
    token = folder / "jetkvm.token"
    try:
        if token.stat().st_mode & 0o077:
            raise Failed(f"other users can read {token}: run chmod 600 on it")
        return Kvm((folder / "jetkvm.host").read_text().strip(), token.read_text().strip())
    except OSError as error:
        raise Failed(f"{error.filename}: {error.strerror}") from None


def main(arguments):
    if len(arguments) < 2:
        usage("name a machine and at least one step")
    steps = read_steps(arguments[1:])
    number, name = 0, "start"
    try:
        kvm = connect(arguments[0])
        for number, (name, value) in enumerate(steps, 1):
            if name == "wait":
                time.sleep(float(value))
            elif name == "file":
                try:
                    text = pathlib.Path(value).expanduser().read_text()
                except OSError as error:
                    raise Failed(f"{value}: {error.strerror}") from None
                kvm.type(text.removesuffix("\n"))
            else:
                getattr(kvm, name)(value)
    except Failed as why:
        print(f"kvm: step {number}, {name}: {why}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
