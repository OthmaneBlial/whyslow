"""Records what `whyslow --demo` really prints, so the video and the website can't show anything the program doesn't.

Usage: python3 video/capture.py path/to/whyslow
"""
import codecs, fcntl, itertools, json, os, pathlib, pty, select, struct, sys, tempfile, termios, time

OUT = pathlib.Path(__file__).parent / "captures"


def record(command, cols, steps=()):
    """Runs a command in a terminal of its own. Each step waits for a text, then presses a key."""
    pid, fd = pty.fork()
    if pid == 0:
        time.sleep(0.2)
        state = tempfile.mkdtemp()
        env = dict(os.environ, TERM="xterm-256color", COLORTERM="truecolor", XDG_STATE_HOME=state, XDG_CONFIG_HOME=state)
        env.pop("NO_COLOR", None)
        os.execve(command[0], command, env)
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 100, cols, 0, 0))
    decode = codecs.getincrementaldecoder("utf-8")().decode
    steps, output, seen, deadline = list(steps), "", 0, time.time() + 30
    while time.time() < deadline:
        if select.select([fd], [], [], 0.05)[0]:
            try:
                data = os.read(fd, 65536)
            except OSError:
                break
            if not data:
                break
            output += decode(data)
        elif steps and steps[0][0] in output[seen:]:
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
