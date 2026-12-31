"""Shows in plain lines what the Claudes of run.sh are doing. Only reads, so closing it stops nothing."""
import datetime, glob, json, os, sys, time

work = os.path.expanduser(os.environ.get("SHIP_FOLDER", "~/ship-speed-hour") + "/build")
once = "--once" in sys.argv


def short(text, most=220):
    text = " ".join(str(text).split())
    return text if len(text) <= most else text[:most] + " ..."


def lines_of(entry):
    """What one line of Claude's own log says, in words for people."""
    if entry.get("type") != "assistant":
        return
    who = "   helper: " if entry.get("isSidechain") else ""
    for part in entry.get("message", {}).get("content", []):
        if not isinstance(part, dict):
            continue
        if part.get("type") == "text" and part.get("text", "").strip():
            yield who + "SAYS: " + short(part["text"], 400)
        elif part.get("type") == "tool_use":
            name, given = part.get("name"), part.get("input", {})
            file = os.path.basename(str(given.get("file_path", "")))
            if name == "Bash":
                yield who + "runs: " + short(given.get("description") or given.get("command", ""))
            elif name in ("Edit", "Write"):
                yield who + "writes in " + file
            elif name == "Read":
                yield who + "reads " + file
            elif name in ("Grep", "Glob"):
                yield who + "searches the project"
            elif name == "Agent":
                yield who + "starts a helper: " + short(given.get("description", ""))


def running():
    try:
        os.kill(int(open(work + "/pid").read()), 0)
        return True
    except (OSError, ValueError):
        return False


def job():
    try:
        return open(work + "/report/status.txt").read().strip().splitlines()[-1].split(" ", 1)[1]
    except (OSError, IndexError):
        return "nothing yet"


def main():
    places, last_sign, said = {}, 0, time.time()
    first = True
    print("Live view. Closing this window stops nothing.\nNow: " + job() + "\n", flush=True)
    while True:
        news = []
        for path in glob.glob(work + "/claude/projects/**/*.jsonl", recursive=True):
            try:
                changed = os.path.getmtime(path)
                last_sign = max(last_sign, changed)
                if first and changed < time.time() - 7200:
                    places[path] = os.path.getsize(path)
                    continue
                with open(path, "rb") as file:
                    file.seek(places.get(path, 0))
                    for raw in file:
                        if not raw.endswith(b"\n"):
                            break
                        places[path] = places.get(path, 0) + len(raw)
                        try:
                            entry = json.loads(raw)
                        except ValueError:
                            continue
                        news += [(entry.get("timestamp", ""), line) for line in lines_of(entry)]
            except OSError:
                continue
        news.sort(key=lambda one: one[0])
        for stamp, line in news[-25:] if first else news:
            try:
                when = datetime.datetime.strptime(stamp[:19], "%Y-%m-%dT%H:%M:%S").replace(tzinfo=datetime.timezone.utc)
                clock = when.astimezone().strftime("%H:%M")
            except ValueError:
                clock = "     "
            print(clock + " " + line, flush=True)
        if news:
            said = time.time()
        first = False
        if not running():
            print("\nNOT RUNNING. Last: " + job(), flush=True)
            return
        if once:
            return
        if time.time() - said > 120:
            quiet = int((time.time() - last_sign) / 60)
            print("      ... still on: " + job() + ". Quiet for " + str(quiet) + " min"
                  + (", which is normal while it builds or tests" if quiet < 45 else ". That is long: tell Claude in the chat"), flush=True)
            said = time.time()
        time.sleep(3)


try:
    main()
except KeyboardInterrupt:
    pass
