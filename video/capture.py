"""Records what `whyslow --demo` really prints, so the video and the website can't show anything the program doesn't.

Usage: python3 video/capture.py path/to/whyslow
"""
import codecs, fcntl, itertools, json, os, pathlib, pty, re, select, struct, sys, tempfile, termios, time

OUT = pathlib.Path(__file__).parent / "captures"


QUESTION = "\x1b]11;?\x07\x1b[c"


def record(command, cols, steps=(), rows=100, seconds=30):
    """Runs a command in a terminal of its own. Each step waits for a text (or a number of seconds), then presses a key."""
    pid, fd = pty.fork()
    if pid == 0:
        time.sleep(0.2)
        state = tempfile.mkdtemp()
        env = dict(os.environ, TERM="xterm-256color", COLORTERM="truecolor", XDG_STATE_HOME=state, XDG_CONFIG_HOME=state)
        env.pop("NO_COLOR", None)
        os.execve(command[0], command, env)
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
    decode = codecs.getincrementaldecoder("utf-8")().decode
    start = time.time()
    steps, output, seen, deadline = list(steps), "", 0, start + seconds
    while time.time() < deadline:
        if select.select([fd], [], [], 0.05)[0]:
            try:
                data = os.read(fd, 65536)
            except OSError:
                break
            if not data:
                break
            output += decode(data)
            if QUESTION in output:  # which background colour? Dark, like in the video.
                output = output.replace(QUESTION, "")
                os.write(fd, b"\x1b]11;rgb:0c0c/1a1a/1b1b\x07\x1b[?1c")
        if steps and (steps[0][0] in output[seen:] if isinstance(steps[0][0], str) else time.time() - start > steps[0][0]):
            seen = len(output)
            os.write(fd, steps.pop(0)[1].encode())
    else:
        os.kill(pid, 9)
        sys.exit(f"{command} did not finish. Last output:\n{output[-800:]}")
    os.waitpid(pid, 0)
    if steps:
        sys.exit(f"{command} never printed {steps[0][0]!r}")
    return output.replace("\r\n", "\n")


def fixing(whyslow, cols, keys):
    """A run where these causes get fixed."""
    steps = [step for key in keys for step in (("Fix something?", key), ("[y/N]", "y\n"))]
    end = [] if len(keys) == 4 else [("Fix something?", "\n")]
    return record([whyslow, "--demo"], cols, [*steps, *end])


def screen(output, cols, rows):
    """What a full-screen program shows at the end, as coloured lines. Understands just enough for ratatui."""
    cells = [[("", " ")] * cols for _ in range(rows)]
    x = y = 0
    style = ""
    output = output[: output.rindex("\x1b[?1049l")]
    for row, col, code, char in re.findall(r"\x1b\[(\d+);(\d+)H|\x1b\[([\d;]*)m|\x1b\[[?\d;]*[A-Za-z]|([^\x1b\r\n])", output):
        if row:
            y, x = int(row) - 1, int(col) - 1
        elif char:
            cells[y][x] = (style, char)
            x += 1
        elif code in ("", "0"):
            style = ""
        elif code == "22":
            style = style.removeprefix("1;")
        elif code.startswith("39"):
            style = "1;" if style.startswith("1;") else ""
        elif code == "1":
            style = "1;" + style
        elif code.startswith("38;"):
            style = ("1;" if style.startswith("1;") else "") + code
    lines = []
    for row in cells:
        parts = [("1;39" if s == "1;" else s, "".join(c for _, c in run)) for s, run in itertools.groupby(row, key=lambda cell: cell[0])]
        lines.append("".join(f"\x1b[{s}m{t}\x1b[0m" if s else t for s, t in parts).rstrip())
    return "\n".join(lines) + "\n"


if __name__ == "__main__":
    whyslow = os.path.abspath(sys.argv[1])
    for name, cols in (("wide", 80), ("tall", 50)):
        fix = fixing(whyslow, cols, "132")
        roast = record([whyslow, "--demo", "--roast", "--color", "always"], cols, [("Fix something?", "\n")])
        # What comes after "Enter leaves everything as it is", for every choice a visitor of the website can make.
        choices = ["".join(c) for n in range(1, 5) for c in itertools.combinations("1234", n)]
        after = {}
        for keys in choices:
            text = fixing(whyslow, cols, keys)
            after[keys] = text[text.rindex("\n", 0, text.index("Before")) + 1 :]
        (OUT / f"{name}.json").write_text(json.dumps({"fix": fix, "roast": roast, "after": after}, ensure_ascii=False, indent=1) + "\n")
        print(f"recorded {name}")
    watch = record([whyslow, "--demo", "--watch"], 104, [(45, "q")], rows=33, seconds=60)
    (OUT / "watch.ansi").write_text(screen(watch, 104, 33))
    print("recorded watch")
