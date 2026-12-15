"""The account sign-in a local bundle offers, as a release's does: the account server and the sign-in clients are
compiled in from the build's environment (release.py takes the same names from its own). A bundle built without them
has no account server and no Continue with Google, and Settings > Sid Account falls back to the email sign-in.

So that every bundle built on the owner's Mac offers Google, `packaging/build.py` fills what its environment leaves
out from the release runner's settings (`~/actions-runner-sid/.env`) and Google's desktop client from
`sid-server/secrets/client_secret_desktop.json` beside this repository. Neither is in the repository, which is public,
and no value is ever printed: only where each one came from.
"""
import json
from pathlib import Path

SERVER = "SID_SERVER_URL"
GOOGLE_ID = "SID_SIGNIN_GOOGLE_CLIENT_ID"
GOOGLE_SECRET = "SID_SIGNIN_GOOGLE_CLIENT_SECRET"
MICROSOFT_ID = "SID_SIGNIN_MICROSOFT_CLIENT_ID"
KEYS = (SERVER, GOOGLE_ID, GOOGLE_SECRET, MICROSOFT_ID)

RUNNER_ENV = Path.home() / "actions-runner-sid" / ".env"
GOOGLE_CLIENT = Path(__file__).resolve().parents[2] / "sid-server" / "secrets" / "client_secret_desktop.json"


def read_env_file(path):
    """`KEY=value` lines of an env file, without comments or quotes. Nothing when it cannot be read."""
    values = {}
    try:
        text = Path(path).read_text()
    except OSError:
        return values
    for line in text.splitlines():
        line = line.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        key, value = line.split("=", 1)
        key = key.strip()
        if key.startswith("export "):
            key = key[len("export "):].strip()
        value = value.strip()
        if len(value) >= 2 and value[0] == value[-1] and value[0] in "\"'":
            value = value[1:-1]
        values[key] = value
    return values


def google_client(path):
    """(id, secret) of a Google "Desktop app" client JSON, or None."""
    try:
        installed = json.loads(Path(path).read_text()).get("installed", {})
    except (OSError, ValueError, AttributeError):
        return None
    pair = (str(installed.get("client_id", "")).strip(), str(installed.get("client_secret", "")).strip())
    return pair if all(pair) else None


def fill(environ, runner_env=RUNNER_ENV, client_json=GOOGLE_CLIENT):
    """What to add to `environ` for the build, and lines that say where each came from or what is missing (names and
    paths only). A value `environ` already has wins; Google's id and secret come as a pair or not at all."""
    have = lambda key: bool(str(environ.get(key, "")).strip())
    added, notes = {}, []
    runner = read_env_file(runner_env)
    for key in (SERVER, MICROSOFT_ID):
        if not have(key) and runner.get(key, "").strip():
            added[key] = runner[key].strip()
            notes.append(f"{key}: from {runner_env}")
    google_here = [have(GOOGLE_ID), have(GOOGLE_SECRET)]
    if google_here == [False, False]:
        if runner.get(GOOGLE_ID, "").strip() and runner.get(GOOGLE_SECRET, "").strip():
            added[GOOGLE_ID], added[GOOGLE_SECRET] = runner[GOOGLE_ID].strip(), runner[GOOGLE_SECRET].strip()
            notes.append(f"Google sign-in client: from {runner_env}")
        elif (pair := google_client(client_json)) is not None:
            added[GOOGLE_ID], added[GOOGLE_SECRET] = pair
            notes.append(f"Google sign-in client: from {client_json}")
    elif google_here != [True, True]:
        notes.append(f"warning: set both {GOOGLE_ID} and {GOOGLE_SECRET}, or neither; Google sign-in is left as it is")
    if not (have(SERVER) or SERVER in added):
        notes.append(f"warning: no {SERVER}: this bundle offers no account server, and Settings shows the email sign-in")
    if not (have(GOOGLE_ID) or GOOGLE_ID in added):
        notes.append("warning: no Google sign-in client: this bundle has no Continue with Google")
    return added, notes
