"""Starts a program the agent wrote, in the process that was closed in for it (closed.sb): with nothing of the app's, as a
program of its own, and with its errors told by its own lines. It has to run on every Python from 3.8."""

import ctypes
import faulthandler
import linecache
import os
import signal
import sys
import traceback
import types

FAILED = 70

path, own_packages = sys.argv[1:]

# A crash of the interpreter is the program's own affair. Every process the app starts inherits the port of the app's crash
# reporter, which would send home a picture of the memory with what the program had read; and the system would show the
# person a window. So the ports are given back, and a crash says where it was and ends the process.
libc = ctypes.CDLL(None)
libc.task_set_exception_ports(ctypes.c_uint.in_dll(libc, "mach_task_self_"), 0x3FFE, 0, 1, 0)
libc.signal.argtypes = [ctypes.c_int, ctypes.c_void_p]
for crash in ("SIGILL", "SIGTRAP", "SIGABRT", "SIGFPE", "SIGBUS", "SIGSEGV", "SIGSYS"):
    libc.signal(getattr(signal, crash), ctypes.cast(libc._exit, ctypes.c_void_p))
faulthandler.enable(2)

# What the app had open and did not mark as its own came along too.
for name in os.listdir("/dev/fd"):
    if int(name) > 2:
        try:
            os.close(int(name))
        except OSError:
            pass

if own_packages:
    sys.path.append(own_packages)
sys.stdout.reconfigure(errors="backslashreplace")

with open(path, encoding="utf-8-sig", newline="") as file:
    source = file.read()
name = "program.py"
sys.argv[:] = [name]
main = types.ModuleType("__main__")
main.__file__ = os.path.join(os.getcwd(), name)
sys.modules["__main__"] = main
linecache.cache[name] = (len(source), None, source.splitlines(True), name)

try:
    exec(compile(source, name, "exec", dont_inherit=True), main.__dict__)
except SystemExit:
    raise
except BaseException as error:
    # Without the line above, which is not the program's.
    traceback.print_exception(type(error), error, error.__traceback__.tb_next, file=sys.__stderr__)
    module = (error.name or "").split(".")[0] if isinstance(error, ModuleNotFoundError) else ""
    if module and (os.path.isfile(module + ".py") or os.path.isdir(module)):
        # A file there may be anybody's, so none is taken for a module unless the program says so.
        print(
            "%s is in this folder, from which nothing is imported unless you say so: import sys; sys.path.append('.')"
            % module,
            file=sys.__stderr__,
        )
    sys.exit(FAILED)
