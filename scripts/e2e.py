"""Lets whyslow really fix things, on a throwaway computer: python3 scripts/e2e.py target/release/whyslow

Clears a cache in a temporary home folder everywhere. In CI it also quits a program that hoards
memory and real browsers, and turns off a startup item. On Windows the pretend terminal needs `pip install pywinpty`.
"""
import http.server, json, os, pathlib, queue, re, shutil, subprocess, sys, tempfile, threading, time

whyslow = os.path.abspath(sys.argv[1])
in_ci = os.environ.get("CI") == "true"
mac = sys.platform == "darwin"
windows = sys.platform == "win32"
all_rules = [r["id"] for r in json.loads(subprocess.check_output([whyslow, "--explain", "list", "--json"]))]


def open_terminal(command, env):
    """Starts a command in a pretend terminal. Returns how to read, write, ask whether it still runs, and stop it."""
    if windows:
        from winpty import PtyProcess

        p = PtyProcess.spawn(command, env=env, dimensions=(50, 200))
        return lambda: p.read(65536), lambda text: p.write(text.replace("\n", "\r\n")), p.isalive, lambda: p.terminate(force=True)
    import fcntl, pty, struct, termios

    pid, fd = pty.fork()
    if pid == 0:
        fcntl.ioctl(0, termios.TIOCSWINSZ, struct.pack("HHHH", 50, 200, 0, 0))
        os.execve(command[0], command, env)
    read = lambda: os.read(fd, 65536).decode(errors="replace")
    return read, lambda text: os.write(fd, text.encode()), lambda: True, lambda: os.kill(pid, 9)


def talk(arguments, answers, env):
    """Runs whyslow in a pretend terminal. Each answer waits for its text, so nothing unexpected gets a yes.
    "{0}" in an answer is what the first group of the pattern found."""
    answers = list(answers)
    read, write, alive, stop = open_terminal([whyslow, *arguments], env)
    pieces = queue.Queue()

    def listen():
        try:
            while piece := read():
                pieces.put(piece)
        except (OSError, EOFError):
            pass
        pieces.put(None)

    threading.Thread(target=listen, daemon=True).start()
    output, seen, deadline = "", 0, time.time() + 60
    while True:
        try:
            piece = pieces.get(timeout=2)
        except queue.Empty:
            if not alive():
                break  # the terminal of Windows sometimes forgets to say so
            if time.time() < deadline:
                continue
            stop()
            raise SystemExit(f"{output}\nwhyslow {arguments} did not end")
        if piece is None:
            break
        # Windows moves the cursor instead of writing spaces, and sets the window title.
        output += re.sub(r"\x1b\][^\x07]*\x07|\x1b\[[0-9;?]*[A-Za-z]", "", re.sub(r"\x1b\[\d*C", " ", piece))
        if answers and (found := re.search(answers[0][0], output[seen:], re.S)):
            seen += found.end()
            write(answers.pop(0)[1].format(*found.groups()))
        if "Force it to stop?" in output and not windows:  # there, the tests use force on purpose
            stop()
            left = subprocess.check_output(["ps", "-axww", "-o", "pid,ppid,stat,etime,args"], text=True)
            if mac and in_ci:
                subprocess.call(["screencapture", "-x", "failure.png"])
            raise SystemExit(f"{output}\nIt did not quit when asked. Running now:\n{left}")
    if answers and mac and in_ci:
        subprocess.call(["screencapture", "-x", "failure.png"])
    assert not answers, f"{output}\nwhyslow never said {answers[0][0]!r}"
    return output


def fix(rule, thresholds, answers, home=None):
    """Runs `whyslow --fix` with one rule."""
    config = tempfile.mkdtemp()
    os.mkdir(f"{config}/whyslow")
    others = [r for r in all_rules if r != rule]
    text = f"[ignore]\nrules = {json.dumps(others)}\n[history]\nsave = false\n[thresholds]\n{thresholds}\n"
    pathlib.Path(config, "whyslow/config.toml").write_text(text)
    if rule == "startup-bloat" and not mac and not windows:
        os.mkdir(f"{config}/autostart")
        pathlib.Path(config, "autostart/dummy.desktop").write_text("[Desktop Entry]\nName=Dummy\nExec=true\n")
    env = dict(os.environ, XDG_CONFIG_HOME=config, TERM="dumb", COLUMNS="200")
    if home:
        env["USERPROFILE" if windows else "HOME"] = home
    output = talk(["--fix", "--plain"], answers, env)
    print(output)
    return config, output


# The live view of this computer: next cause, roast mode, quit. Blank cells are not drawn, hence the ` *`.
talk(["--watch"], [(r"Biggest *apps.*What *happened.*quit", "j"), (".", "r"), (".", "q")], dict(os.environ, TERM="xterm-256color"))
print("The live view works.")

# A cache in a temporary home folder
with tempfile.TemporaryDirectory() as home:
    cache = pathlib.Path(home, "Library/Caches/pip" if mac else "AppData/Local/pip/Cache" if windows else ".cache/pip")
    cache.mkdir(parents=True)
    (cache / "wheel").write_bytes(os.urandom(320_000_000))
    precious = pathlib.Path(home, "precious.txt")
    precious.write_text("keep me")
    fix("disk-full", "disk_percent = 1\ndisk_free_gb = 100000", [(r"pip downloads.*\[y/N\]", "y\n")], home)
    assert cache.is_dir() and not list(cache.iterdir()), "the cache is not empty"
    assert precious.read_text() == "keep me"

if in_ci:
    # Two copies of a program that takes more memory than anything else here
    script = pathlib.Path(tempfile.mkdtemp(), "whyslow-dummy.py")
    script.write_text("import time\nhoard = bytearray(b'x') * 900_000_000\ntime.sleep(300)\n")
    dummies = [subprocess.Popen([sys.executable, script]) for _ in range(2)]
    time.sleep(3)
    answers = [(r"Quit whyslow-dummy.*\[y/N\]", "y\n")]
    if windows:
        answers.append((r"no window to close.*Force it to stop.*\[y/N\]", "y\n"))
    _, output = fix("memory-hog", "app_ram_percent = 5", answers)
    assert all(d.wait(5) != 0 for d in dummies), "the program is still running"
    assert re.search(r"Freed 1\.\d GB of memory", output), "the memory did not come back"

    if windows:
        # A program with a window gets the chance to say goodbye
        window = script.with_name("whyslow-window.py")
        window.write_text("import tkinter\nhoard = bytearray(b'x') * 1_800_000_000\ntkinter.Tk().mainloop()\n")
        dummy = subprocess.Popen([sys.executable, window])
        time.sleep(4)
        fix("memory-hog", "app_ram_percent = 5", [(r"Quit whyslow-window.*\[y/N\]", "y\n")])
        assert dummy.wait(5) == 0, "the window was not closed the polite way"

    # Real browsers with ten heavy tabs each. Every tab is a website of its own, or Firefox would let them share a process.
    loaded = set()

    class Page(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            self.send_response(200)
            self.send_header("Content-Type", "text/html")
            self.end_headers()
            megabytes = 150 if mac else 300  # GitHub's Macs are small
            self.wfile.write(f"<title>Tab</title><script>window.hoard = new Uint8Array({megabytes}e6).fill(1)</script>".encode())
            if "favicon" not in self.path:
                loaded.add((self.headers["Host"], self.path))

        def log_message(self, *_):
            pass

    http.server.ThreadingHTTPServer.request_queue_size = 64  # ten tabs knock at the same moment
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Page)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    pages = [f"http://tab{i}.localhost:{server.server_port}/" for i in range(10)]
    screen = [] if mac or windows else ["xvfb-run", "-a"]
    places = {
        "Chrome": ["/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", r"C:\Program Files\Google\Chrome\Application\chrome.exe", "google-chrome"],
        "Firefox": ["/Applications/Firefox.app/Contents/MacOS/firefox", r"C:\Program Files\Mozilla Firefox\firefox.exe", "firefox"],
    }
    if mac:
        places["Safari"] = ["/usr/bin/open"]
    for name, paths in places.items():
        path = shutil.which(paths[0 if mac else 1 if windows else 2])
        if not path:
            print(f"There is no {name} here.")
            continue
        profile = tempfile.mkdtemp()
        flags = [f"--user-data-dir={profile}", "--no-first-run", "--no-default-browser-check", "--use-mock-keychain"] if name == "Chrome" else ["-no-remote", "-profile", profile]
        command = [*screen, path, *flags, *pages]
        if name == "Safari":  # takes one page at a time
            command = ["sh", "-c", 'for i in 0 1 2 3 4 5 6 7 8 9; do open -a Safari "$0/$i"; sleep 2; done', f"http://127.0.0.1:{server.server_port}"]
        loaded.clear()
        started = time.time()
        browser = subprocess.Popen(command, stderr=subprocess.DEVNULL)
        while len(loaded) < len(pages) and time.time() < started + 150:  # the first start on a fresh machine takes long
            time.sleep(1)
        print(f"{name} loaded {len(loaded)} pages in {time.time() - started:.0f} s.", flush=True)
        time.sleep(15)
        _, output = fix("browser-bloat", "browser_pages = 5", [(rf"Quit {name}.*\[y/N\]", "y\n")])
        browser.wait(10)
        counted = int(re.search(rf"{name} holds .* across (\d+) tabs", output)[1])
        assert len(pages) <= counted <= len(pages) + 8, f"{counted} tabs instead of {len(pages)}"
        if name == "Chrome":
            # It has to leave in peace, or it would talk about a crash the next time.
            preferences = json.loads(pathlib.Path(profile, "Default/Preferences").read_text())
            assert preferences["profile"]["exit_type"] != "Crashed", "Chrome thinks it crashed"

    run_key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run"
    if windows:
        name = "whyslow.test"
        subprocess.check_call(["reg", "add", run_key, "/v", name, "/d", "whyslow-test", "/f"])
    elif mac:
        agent = pathlib.Path.home() / "Library/LaunchAgents/whyslow.test.plist"
        agent.parent.mkdir(exist_ok=True)
        keys = "<key>Label</key><string>whyslow.test</string><key>RunAtLoad</key><true/>"
        agent.write_text(f'<plist version="1.0"><dict>{keys}<key>ProgramArguments</key><array><string>/usr/bin/true</string></array></dict></plist>')
        gui = f"gui/{os.getuid()}"
        subprocess.check_call(["launchctl", "bootstrap", gui, agent])
        name = "whyslow.test"
    else:
        name = "Dummy"
    # There may be others. Firefox adds itself on Windows.
    config, _ = fix("startup-bloat", "startup_items = 0", [(rf"(\d+)  {re.escape(name)}.*Numbers to turn off[^:]*:", "{0}\n"), (rf"Turn off {re.escape(name)}\?.*\[y/N\]", "y\n")])
    if windows:
        approved = run_key.replace("Run", r"Explorer\StartupApproved\Run")
        state = subprocess.check_output(["reg", "query", approved, "/v", name], text=True)
        assert "0300000000" in state, state
    elif mac:
        state = subprocess.check_output(["launchctl", "print-disabled", gui], text=True)
        assert re.search(r'"whyslow.test" => (disabled|true)', state), state
    else:
        assert "Hidden=true" in pathlib.Path(config, "autostart/dummy.desktop").read_text()

print("Every fix did what it said.")
