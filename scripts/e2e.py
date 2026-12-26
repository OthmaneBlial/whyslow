"""Lets whyslow really fix things, on a throwaway computer: python3 scripts/e2e.py target/release/whyslow

Clears a cache in a temporary home folder everywhere. In CI it also quits a program that hoards
memory and turns off a startup item. Needs macOS or Linux, for the pretend terminal.
"""
import json, os, pathlib, pty, re, select, subprocess, sys, tempfile, time

whyslow = os.path.abspath(sys.argv[1])
in_ci = os.environ.get("CI") == "true"
mac = sys.platform == "darwin"
all_rules = [r["id"] for r in json.loads(subprocess.check_output([whyslow, "--explain", "list", "--json"]))]


def fix(rule, thresholds, answers, home=None):
    """Runs `whyslow --fix` with one rule. Each answer waits for its text, so nothing unexpected gets a yes."""
    config = tempfile.mkdtemp()
    os.mkdir(f"{config}/whyslow")
    others = [r for r in all_rules if r != rule]
    text = f"[ignore]\nrules = {json.dumps(others)}\n[history]\nsave = false\n[thresholds]\n{thresholds}\n"
    pathlib.Path(config, "whyslow/config.toml").write_text(text)
    if rule == "startup-bloat" and not mac:
        os.mkdir(f"{config}/autostart")
        pathlib.Path(config, "autostart/dummy.desktop").write_text("[Desktop Entry]\nName=Dummy\nExec=true\n")
    env = dict(os.environ, XDG_CONFIG_HOME=config, TERM="dumb", COLUMNS="200")
    if home:
        env["HOME"] = home
    pid, fd = pty.fork()
    if pid == 0:
        os.execve(whyslow, [whyslow, "--fix", "--plain"], env)
    output, seen, deadline = "", 0, time.time() + 60
    while time.time() < deadline:
        if select.select([fd], [], [], 0.1)[0]:
            try:
                data = os.read(fd, 65536)
            except OSError:
                break
            if not data:
                break
            output += data.decode(errors="replace")
        if answers and (found := re.search(answers[0][0], output[seen:], re.S)):
            seen += found.end()
            os.write(fd, answers.pop(0)[1].encode())
    else:
        os.kill(pid, 9)
    os.waitpid(pid, 0)
    print(output)
    assert not answers, f"whyslow never asked {answers[0][0]!r}"
    return config, output


# A cache in a temporary home folder
with tempfile.TemporaryDirectory() as home:
    cache = pathlib.Path(home, "Library/Caches/pip" if mac else ".cache/pip")
    cache.mkdir(parents=True)
    (cache / "wheel").write_bytes(os.urandom(320_000_000))
    precious = pathlib.Path(home, "precious.txt")
    precious.write_text("keep me")
    fix("disk-full", "disk_percent = 1", [(r"pip downloads.*\[y/N\]", "y\n")], home)
    assert cache.is_dir() and not list(cache.iterdir()), "the cache is not empty"
    assert precious.read_text() == "keep me"

if in_ci:
    # Two copies of a program that takes more memory than anything else here
    script = pathlib.Path(tempfile.mkdtemp(), "whyslow-dummy.py")
    script.write_text("import time\nhoard = bytearray(b'x') * 900_000_000\ntime.sleep(300)\n")
    dummies = [subprocess.Popen([sys.executable, script]) for _ in range(2)]
    time.sleep(3)
    _, output = fix("memory-hog", "app_ram_percent = 5", [(r"Quit whyslow-dummy.*\[y/N\]", "y\n")])
    assert all(d.wait(5) != 0 for d in dummies), "the program is still running"
    assert re.search(r"Freed 1\.\d GB of memory", output), "the memory did not come back"

    if mac:
        agent = pathlib.Path.home() / "Library/LaunchAgents/whyslow.test.plist"
        agent.parent.mkdir(exist_ok=True)
        keys = "<key>Label</key><string>whyslow.test</string><key>RunAtLoad</key><true/>"
        agent.write_text(f'<plist version="1.0"><dict>{keys}<key>ProgramArguments</key><array><string>/usr/bin/true</string></array></dict></plist>')
        gui = f"gui/{os.getuid()}"
        subprocess.check_call(["launchctl", "bootstrap", gui, agent])
        name = "whyslow.test"
    else:
        name = "Dummy"
    # Only our own item is ever listed here, unless the CI image has some: then this fails instead of guessing.
    config, _ = fix("startup-bloat", "startup_items = 0", [(rf"1  {re.escape(name)}.*Numbers to turn off[^:]*:", "1\n"), (rf"Turn off {re.escape(name)}\?.*\[y/N\]", "y\n")])
    if mac:
        state = subprocess.check_output(["launchctl", "print-disabled", gui], text=True)
        assert re.search(r'"whyslow.test" => (disabled|true)', state), state
    else:
        assert "Hidden=true" in pathlib.Path(config, "autostart/dummy.desktop").read_text()

print("Every fix did what it said.")
