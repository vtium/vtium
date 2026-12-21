"""Bind the native driver to tier 3's QMP, ISO and screenshot helpers."""
import base64
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import time

TIER = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(TIER))
from t3_qemu import Qemu, make_iso


def image_info(path):
    info = json.loads(subprocess.check_output(
        ["qemu-img", "info", "-f", "qcow2", "--output=json", path]))
    return info.get("full-backing-filename") or info.get("backing-filename")


def check_image(image, os_name, pins):
    backing = image_info(image)
    if os_name == "arch":
        if not backing:
            raise ValueError("the Arch tier 3 base needs its pristine backing image")
        with open(backing, "rb") as raw:
            if hashlib.file_digest(raw, "sha256").hexdigest() != pins.read_text().splitlines()[1]:
                raise ValueError("unexpected Arch backing image")
        backing = image_info(backing)
    if backing:
        raise ValueError("the pristine image must have no backing file")


def boot(phase, work, disk, guest):
    seed = phase == "seed"
    disc = work / "disc"
    if seed:
        disc.mkdir()
        data = (Path(guest) / "user-data.in").read_text()
        for name in ("tier3-install", "tier3-install.service"):
            content = (TIER / "guest" / name).read_bytes()
            data = data.replace(f"@{name}@", base64.b64encode(content).decode())
        (disc / "user-data").write_text(data)
        (disc / "meta-data").write_text("instance-id: vtium-native\nlocal-hostname: guest\n")
    iso = str(work / "test.iso")
    make_iso(str(disc), "cidata" if seed else "T3PKG", iso)
    vm = Qemu(str(work), [(str(disk), "qcow2", False), (iso, "raw", True)],
              "virtio-vga,xres=1024,yres=768,edid=on", print, cpus=2,
              memory_mb=2048, net=seed)

    def wait(mark, seconds=90):
        vm.wait_serial(mark, seconds, log_path=vm.events, fail="A18-FAIL")

    def shot(name):
        vm.screendump(str(work / (name + ".ppm")))

    try:
        if phase in ("login", "live", "getty"):
            wait("A18-READY")
            time.sleep(2)
            vm.keys("ctrl", "alt", "f1" if phase == "getty" else "f3")
            time.sleep(12 if phase == "getty" else 3)
            shot("prompt")
            vm.type("tester\n")
            time.sleep(1)
            vm.type("tester\n")
            time.sleep(2)
            shot("login")
            if phase == "live":
                vm.type("echo $$ > /tmp/before\n")
            if guest == "upgrade" and phase != "getty":
                vm.type("stty size > /tmp/size\n")
                vm.type("echo '")
                vm.keys("shift", "2")
                vm.type("' > /tmp/layout\n")
            vm.type("touch /tmp/proof\n")
            wait("A18-SHELL", 20)
            if phase == "live":
                wait("A18-UPGRADED")
                vm.type("vtium --version\n")
                time.sleep(1)
                shot("running")
                vm.type("echo $$ > /tmp/after\n")
        wait("A18-PASS", 900 if seed else 90)
        status = vm.wait_exit(40)
        if status is None:
            raise RuntimeError("QEMU did not exit within 40 seconds of A18-PASS")
        if status != 0:
            raise RuntimeError(f"QEMU exited with status {status} after A18-PASS")
    except Exception:
        if vm.proc.poll() is None:
            shot("failed")
        raise
    finally:
        vm.stop()


if __name__ == "__main__":
    action, directory, arg, last = sys.argv[1:]
    if action == "image":
        check_image(Path(directory), arg, Path(last))
    else:
        boot(action, Path(directory), arg, last)
