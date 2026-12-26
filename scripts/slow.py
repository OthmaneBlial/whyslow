"""Makes this computer slow in known ways and checks that whyslow says why:

    python3 scripts/slow.py target/release/whyslow

Takes about a minute and uses every core and up to 2 GB of memory. The scenarios that need root,
Docker or a lot of memory only run in CI.
"""
import contextlib, json, os, pathlib, platform, shutil, signal, subprocess, sys, tempfile, time

whyslow = os.path.abspath(sys.argv[1])
in_ci = os.environ.get("CI") == "true"
linux, windows = sys.platform == "linux", sys.platform == "win32"
cores = os.cpu_count()
folder = pathlib.Path(tempfile.mkdtemp())
failed = []

SPIN = "while True: pass\n"
HOARD = "import time\nhoard = bytearray(b'x') * {mb}_000_000\ntime.sleep(300)\n"


def script(name, code):
    """A Python program that whyslow should call by the name of its file."""
    path = folder / f"{name}.py"
    path.write_text(code)
    return [sys.executable, str(path)]


def disguised(name, code, *args):
    """A Python program that looks like another one, in the way Linux shows it."""
    path = folder / name
    if not path.exists():
        shutil.copy(os.path.realpath(sys.executable), path)
    return [str(path), "-c", code, *args]


@contextlib.contextmanager
def running(*commands, wait=3):
    # A group of its own, so that everything a program started ends with it.
    group = {} if windows else {"start_new_session": True}
    programs = [subprocess.Popen(c, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, **group) for c in commands]
    try:
        time.sleep(wait)
        for p in programs:
            assert p.poll() is None, f"{p.args[:2]} ended too early"
        yield
    finally:
        for p in programs:
            p.kill() if windows else os.killpg(p.pid, signal.SIGKILL)
        for p in programs:
            p.wait()


def expect(rule, says="", thresholds="", options=(), command=(whyslow,), noticed=True):
    (folder / "whyslow").mkdir(exist_ok=True)
    (folder / "whyslow/config.toml").write_text(f"[history]\nsave = false\n[thresholds]\n{thresholds}\n")
    env = dict(os.environ, XDG_CONFIG_HOME=str(folder))
    causes = json.loads(subprocess.check_output([*command, "--json", *options], env=env, timeout=60))["causes"]
    hit = next((c for c in causes if c["id"] == rule), None)
    good = hit is not None and says.lower() in hit["headline"].lower() if noticed else hit is None
    print(f"{'ok    ' if good else 'FAILED'} {rule}: {hit['headline'] if hit else 'not noticed'}", flush=True)
    if not good:
        failed.append(rule)
        print("       It said:", *(f"\n         {c['id']}: {c['headline']} {c['evidence']}" for c in causes))


if cores >= 4:
    with running(script("spin", SPIN)):
        expect("single-core-limit", "spin (Python)")

with running(*[script("spin", SPIN)] * cores):
    expect("cpu-hog", "spin (Python)")

with running(*[script(f"spin{i}", SPIN) for i in range(cores + 2)]):
    expect("cpu-saturated")

grow = "import time\nhoard = []\nfor _ in range(75):\n    hoard.append(bytearray(b'x') * 20_000_000)\n    time.sleep(0.2)\ntime.sleep(300)\n"
with running(script("leaky", grow), wait=1):
    expect("leak-suspect", "leaky (Python)", options=["--deep"])

write = f"import os\nf = open({str(folder / 'big')!r}, 'wb', 0)\nwhile True:\n    f.seek(0)\n    for _ in range(200): f.write(bytes(1_000_000))\n    os.fsync(f.fileno())\n"
with running(script("writer", write), wait=2):
    expect("disk-busy", thresholds="disk_mb_per_s = 20")

if not windows:
    with running(script("orphanage", "import os, time\nfor _ in range(40):\n    if os.fork() == 0: os._exit(0)\ntime.sleep(300)\n"), wait=2):
        expect("zombies", "40")

    with running(["sh", "-c", "while :; do /bin/echo; done"]):
        expect("process-storm")

    # Threads that stay are a big app starting, not a storm
    burst = "import threading, time\nwhile True:\n    threading.Thread(target=time.sleep, args=(60,), daemon=True).start()\n    time.sleep(0.003)\n"
    with running(script("burst", burst), wait=1):
        expect("process-storm", noticed=False)

if in_ci and linux:
    pages = [disguised("chrome", HOARD.format(mb=70), "--type=renderer") for _ in range(45)]
    with running(disguised("chrome", HOARD.format(mb=100)), *pages, wait=6):
        expect("browser-bloat", "45 tabs")

    with running(disguised("qemu-system-x86_64", SPIN), disguised("qemu-system-x86_64", SPIN)):
        expect("vm-overhead", "a virtual machine")

    with running(disguised("updatedb", SPIN)):
        expect("indexer-running", "locate database")

    with running(disguised("rustc", SPIN), disguised("rustc", SPIN)):
        expect("build-running", "compiling")

    # More memory than it is allowed to have, touched over and over
    touch = "hoard = bytearray(1_200_000_000)\nwhile True:\n    for i in range(0, len(hoard), 4096): hoard[i] = 1\n"
    limits = ["-p", "MemoryMax=500M", "-p", "MemorySwapMax=2G"]
    with running(["sudo", "systemd-run", "--scope", "--quiet", *limits, *script("greedy", touch)], wait=8):
        # Some machines swap into compressed memory instead. Then only this one program is slow, not the computer.
        zram = "zram" in pathlib.Path("/proc/swaps").read_text()
        expect("memory-full" if zram else "swap-thrash", noticed=not zram)
        subprocess.call(["sudo", "pkill", "-KILL", "-f", "greedy.py"])

    # A disk with room for data but not for files
    image, mount = folder / "tiny.img", folder / "tiny"
    mount.mkdir()
    with open(image, "wb") as f:
        f.truncate(2_000_000_000)
    subprocess.check_call(["mkfs.ext4", "-q", "-N", "16", image])
    subprocess.check_call(["sudo", "mount", "-o", "loop", image, mount])
    subprocess.call(["sudo", "sh", "-c", f"for i in $(seq 1000); do : > {mount}/$i || break; done"], stderr=subprocess.DEVNULL)
    expect("inodes-full", str(mount))
    subprocess.check_call(["sudo", "umount", mount])

    # A disk that stops answering
    image, mount = folder / "dead.img", folder / "dead"
    mount.mkdir()
    with open(image, "wb") as f:
        f.truncate(200_000_000)
    loop = subprocess.check_output(["sudo", "losetup", "--find", "--show", image], text=True).strip()
    subprocess.check_call(["sudo", "dmsetup", "create", "whyslow-dead", "--table", f"0 {200_000_000 // 512} linear {loop} 0"])
    device = "/dev/mapper/whyslow-dead"
    subprocess.check_call(["sudo", "mkfs.ext4", "-q", device])
    subprocess.check_call(["sudo", "mount", device, mount])
    subprocess.check_call(["sudo", "chmod", "777", mount])
    loops = [["sh", "-c", f"while :; do dd if=/dev/zero of={mount}/{i} bs=4k count=2000 oflag=direct; done"] for i in range(4)]
    with running(*loops, wait=1):
        subprocess.check_call(["sudo", "dmsetup", "suspend", "--noflush", "--nolockfs", "whyslow-dead"])
        time.sleep(1)
        expect("stuck-io", "4 programs")
        subprocess.check_call(["sudo", "dmsetup", "resume", "whyslow-dead"])
    subprocess.call(["sudo", "umount", "--lazy", mount])
    subprocess.call(["sudo", "dmsetup", "remove", "--deferred", "whyslow-dead"])
    subprocess.call(["sudo", "losetup", "--detach", loop])

    # A network drive that hangs. bindfs plays the part, and everyone who looks at it has to wait.
    subprocess.check_call("sudo apt-get update -qq && sudo apt-get install -y -qq bindfs > /dev/null", shell=True)
    share, mount = folder / "share", folder / "my nas"
    share.mkdir()
    mount.mkdir()
    with running(["bindfs", "-f", "--no-allow-other", share, mount], wait=1):
        expect("stuck-io", noticed=False)
        subprocess.check_call(["pkill", "-STOP", "bindfs"])
        expect("stuck-io", "my nas doesn't answer")
    subprocess.call(["fusermount3", "-u", "-z", mount])

    # This machine is virtual, and its disk only claims to spin
    expect("spinning-disk", noticed=False)

    # The same system as this one, so that the program finds its libraries
    image = f"ubuntu:{platform.freedesktop_os_release()['VERSION_ID']}"
    busy = "while :; do :; done & while :; do :; done & sleep 3; /whyslow \"$@\""
    docker = ["docker", "run", "--rm", "-v", f"{whyslow}:/whyslow"]
    expect("container-limits", "0.5 CPUs", command=[*docker, "--cpus", "0.5", image, "bash", "-c", busy, "bash"])

    # Files in the cache fill the memory of a container, but nothing is wrong with that
    read = "head -c 600M /dev/zero > /big; sync; cat /big > /dev/null; /whyslow \"$@\""
    expect("container-limits", command=[*docker, "--memory", "300m", image, "bash", "-c", read, "bash"], noticed=False)

shutil.rmtree(folder, ignore_errors=True)
sys.exit(f"Not noticed: {', '.join(failed)}" if failed else 0)
