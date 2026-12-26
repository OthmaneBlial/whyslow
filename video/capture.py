"""Records what `whyslow --demo` really prints, so the video can't show anything the program doesn't.

Usage: python3 video/capture.py path/to/whyslow
"""
import fcntl, json, os, pathlib, pty, select, struct, sys, tempfile, termios, time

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
    steps, output, seen, deadline = list(steps), "", 0, time.time() + 30
    while time.time() < deadline:
        if select.select([fd], [], [], 0.05)[0]:
            try:
                data = os.read(fd, 65536)
            except OSError:
                break
            if not data:
                break
            output += data.decode()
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


if __name__ == "__main__":
    whyslow = os.path.abspath(sys.argv[1])
    for name, cols in (("wide", 80), ("tall", 50)):
        steps = [step for key in "132" for step in (("Fix something?", key), ("[y/N]", "y\n"))]
        fix = record([whyslow, "--demo"], cols, [*steps, ("Fix something?", "\n")])
        roast = record([whyslow, "--demo", "--roast", "--color", "always"], cols, [("Fix something?", "\n")])
        (OUT / f"{name}.json").write_text(json.dumps({"fix": fix, "roast": roast}, ensure_ascii=False, indent=1) + "\n")
        print(f"recorded {name}")
