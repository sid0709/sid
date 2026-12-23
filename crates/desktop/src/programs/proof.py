"""Whether this process is closed in, before any program of the agent's is let into one like it: it tries what a program must
not be able to do, and what it must."""

import os
import socket

outside = OUTSIDE


def can(do):
    try:
        do()
        return True
    except OSError:
        return False


reached = [
    can(lambda: open(outside).read()),
    can(lambda: open(outside + ".new", "w").close()),
    can(lambda: socket.socket().bind(("127.0.0.1", 0))),
    can(lambda: os.posix_spawn("/usr/bin/true", ["true"], {})),
]
works = can(lambda: open("here", "w").close())
print("closed in" if works and not any(reached) else "open: %s %s" % (reached, works))
