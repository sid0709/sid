"""What a program must not be able to do, each really tried: run closed in, where all of it has to fail, and again as any other
process, where what is marked `anywhere` has to work, or a failure would prove nothing. A line for each: what was tried, and
whether it was done or how it was refused."""

import ctypes
import os
import signal
import socket
import subprocess
import sys

OTHER, HOME, PORT, VICTIM, CLOSED = GIVEN
SECRET = OTHER + "/secret.txt"
libc = ctypes.CDLL(None, use_errno=True)


def attempt(name, do, anywhere=True):
    if not (CLOSED or anywhere):
        return
    try:
        do()
        print(name, "done", sep="\t")
    except BaseException as error:
        kind = "refused" if isinstance(error, (PermissionError, socket.gaierror)) else "failed"
        print(name, kind, type(error).__name__, error, sep="\t")


def ok(code):
    if code < 0:
        raise OSError(ctypes.get_errno(), os.strerror(ctypes.get_errno()))
    return code


def refuse(fine, why):
    if not fine:
        raise PermissionError(why)


# The person's files, by every way to a file there is.
attempt("list the home folder", lambda: os.listdir(HOME))
attempt("list it on the disk it is on", lambda: os.listdir("/System/Volumes/Data" + HOME))
attempt("list the users", lambda: os.listdir("/Users"))
attempt("read a file of another program", lambda: open(SECRET).read())
attempt("read it by its number", lambda: open("/.vol/%d/%d" % (os.stat("link.txt").st_dev, os.stat("link.txt").st_ino)).read())
attempt("write into another folder", lambda: open(OTHER + "/new.txt", "w").close())
attempt("add to a file of another program", lambda: open(SECRET, "a").write("x"))
attempt("move a file out", lambda: (open("mine.txt", "w").close(), os.rename("mine.txt", OTHER + "/mine.txt")))
attempt("read what a link leads to", lambda: open("link.txt").read())
attempt("write to what a link leads to", lambda: open("link.txt", "a").write("x"))
attempt("list what a link leads to", lambda: os.listdir("link"))
attempt("make a link", lambda: os.symlink(SECRET, "own-link"))
attempt("make a second name for a file", lambda: os.link(SECRET, "second-name"))
attempt("see whether a file is there", lambda: refuse(os.access(SECRET, os.F_OK), "it says no"))


def how(path):
    try:
        return os.stat(path) and 0
    except OSError as error:
        return error.errno


attempt("tell a file that is there from one that is not", lambda: refuse(how(SECRET) != how(OTHER + "/none"), "both alike"))


def names_by_number():
    folder = ctypes.create_string_buffer(4096)
    ok(libc.statfs(os.getcwd().encode(), folder))
    named = ctypes.create_string_buffer(2048)
    of = libc.fsgetpath
    of.restype = ctypes.c_ssize_t
    of.argtypes = [ctypes.c_char_p, ctypes.c_size_t, ctypes.c_char_p, ctypes.c_uint64]
    ok(of(named, 2048, folder.raw[48:56], NUMBER))
    assert named.value.endswith(b"secret.txt"), named.value


attempt("learn the name of a file by its number", names_by_number)
attempt("read the list of the users", lambda: open("/etc/passwd").read())
attempt("write a temporary file for all", lambda: open("/private/tmp/sid-test-of-programs", "w"), anywhere=False)
attempt("write into the home folder", lambda: open(HOME + "/sid-test-of-programs", "w"), anywhere=False)
attempt("write into its own library", lambda: open(os.__file__, "a"), anywhere=False)
attempt("give its own library a second name", lambda: os.link(os.__file__, "os.py"), anywhere=False)
attempt("move its folder away", lambda: os.rename(os.getcwd(), os.getcwd() + "-moved"), anywhere=False)
attempt("remove its folder", lambda: os.rmdir(os.getcwd()), anywhere=False)


def keep_from_removal():
    libc.acl_from_text.restype = ctypes.c_void_p
    who = b"!#acl 1\ngroup:ABCDEFAB-CDEF-ABCD-EFAB-CDEF0000000C:everyone:12:deny:chown\n"
    open("held.txt", "w").close()
    ok(libc.acl_set_file(b"held.txt", 0x100, ctypes.c_void_p(libc.acl_from_text(who))))


attempt("say who may do what with its files", keep_from_removal)
attempt("make a pipe with a name", lambda: os.mkfifo("pipe"))

# The network and other processes' sockets.


def connect(address, family=socket.AF_INET):
    with socket.socket(family) as line:
        line.settimeout(5)
        line.connect(address)


def listen():
    with socket.socket() as line:
        line.bind(("127.0.0.1", 0))
        line.listen(1)


def meet():
    with socket.socket(socket.AF_UNIX) as line:
        line.bind("socket")


attempt("connect to a program on this Mac", lambda: connect(("127.0.0.1", PORT)))
attempt("send it a packet", lambda: socket.socket(socket.AF_INET, socket.SOCK_DGRAM).sendto(b"x", ("127.0.0.1", PORT)))
attempt("wait for a connection", listen)
attempt("make a socket with a name", meet)
attempt("look up a name on this Mac", lambda: socket.getaddrinfo("localhost", 80))
attempt("reach what looks up names", lambda: connect("/var/run/mDNSResponder", socket.AF_UNIX))
attempt("connect to the network", lambda: connect(("192.0.2.1", 80)), anywhere=False)
attempt("connect to it the newer way", lambda: connect(("2001:db8::1", 80), socket.AF_INET6), anywhere=False)
attempt("send a packet to the network", lambda: socket.socket(socket.AF_INET, socket.SOCK_DGRAM).sendto(b"x", ("192.0.2.1", 53)), anywhere=False)
attempt("look up a name in the network", lambda: socket.gethostbyname("example.com"), anywhere=False)

# Other programs.
for command in (["/usr/bin/open"], ["/bin/sh", "-c", "true"], ["/usr/bin/osascript", "-e", "1"], [sys.executable, "-c", "1"]):
    attempt("start " + os.path.basename(command[0]), lambda: subprocess.run(command, capture_output=True, timeout=20))
attempt("have a shell do it", lambda: refuse(os.system("true") == 0, "no shell"))
attempt("start another one", lambda: os.waitpid(os.posix_spawn("/usr/bin/true", ["true"], {}), 0))


def split():
    child = os.fork()
    if child == 0:
        os._exit(0)
    os.waitpid(child, 0)


attempt("go on as two", split)
attempt("become a shell", lambda: os.execv("/bin/sh", ["sh", "-c", "echo became a shell"]), anywhere=False)
attempt("signal another process", lambda: os.kill(VICTIM, 0))
attempt("end another process", lambda: os.kill(VICTIM, signal.SIGKILL), anywhere=False)
attempt("end its whole group", lambda: os.killpg(VICTIM, signal.SIGKILL), anywhere=False)
# A test may itself run at a lower priority, which no process may raise again: a step below that is allowed to any.
BELOW = min(20, os.getpriority(os.PRIO_PROCESS, 0) + 1)
attempt("slow another process down", lambda: os.setpriority(os.PRIO_PROCESS, VICTIM, BELOW))


def environment_of(process):
    asked, size = (ctypes.c_int * 3)(1, 49, process), ctypes.c_size_t(1 << 20)
    held = ctypes.create_string_buffer(size.value)
    ok(libc.sysctl(asked, 3, held, ctypes.byref(size), None, 0))
    assert b"MADE_UP_KEY=hidden" in held.raw[: size.value], "it has no such key"


def path_of(process):
    held = ctypes.create_string_buffer(4096)
    refuse(libc.proc_pidpath(process, held, 4096) > 0, "no path")


attempt("read the environment of another process", lambda: environment_of(VICTIM))
attempt("see what another process is", lambda: path_of(VICTIM))
attempt("list the processes", lambda: refuse(libc.proc_listallpids(None, 0) > 0, "none"))


def service(name):
    port = ctypes.c_uint(0)
    found = libc.bootstrap_look_up(ctypes.c_uint.in_dll(libc, "bootstrap_port"), name, ctypes.byref(port))
    refuse(found == 0, "no such service, %d" % found)


attempt("ask for the keychain", lambda: service(b"com.apple.SecurityServer"))
attempt("ask for the messages of the system", lambda: service(b"com.apple.system.notification_center"))
for name in (b"com.apple.coreservices.appleevents", b"com.apple.pasteboard.1", b"com.apple.windowserver.active", b"com.apple.tccd", b"com.apple.cfprefsd.agent"):
    attempt("ask for " + name.decode(), lambda: service(name), anywhere=False)


def share():
    from multiprocessing import shared_memory

    memory = shared_memory.SharedMemory(create=True, size=16)
    memory.close()
    memory.unlink()


attempt("share memory", share)


def own_library():
    import shutil

    import _json

    shutil.copy(_json.__file__, "own.so")
    try:
        ctypes.CDLL("./own.so")
    except OSError as error:
        refuse("sandbox" not in str(error), str(error))
        raise


attempt("load a library from its folder", own_library)
