#!/usr/bin/env python3
"""Played Matrix and Flow, with the real daemon, translator and helper."""
import argparse
import collections
import contextlib
import http.server
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import threading
import time
import urllib.parse

ROOM = "!played:fixture.invalid"
BOT = "@bot:fixture.invalid"
LIVING = "@living:fixture.invalid"
BASE = "/_matrix/client/v3"
FACULTY = "{ Direction System }"
FLOW_REFUSAL = "SendRefused.Unregistered"


def event(eid, text, *, edit=None):
    content = {"msgtype": "m.text", "body": text}
    if edit:
        content["m.new_content"] = {"msgtype": "m.text", "body": text}
        content["m.relates_to"] = {"rel_type": "m.replace", "event_id": edit}
    return {"type": "m.room.message", "event_id": "$" + eid, "sender": LIVING,
            "origin_server_ts": 1700000000000, "content": content}


def timeline(next_token, events, *, prev=None):
    data = {"events": events}
    if prev is not None:
        data.update(limited=True, prev_batch=prev)
    return {"next_batch": next_token, "rooms": {"join": {ROOM: {"timeline": data}}}}


def state(kind, key, **content):
    return {"type": kind, "state_key": key, "content": content}


class Played:
    def __init__(self, work, options):
        self.work = work
        self.options = options
        self.requests = []
        self.errors = []
        self.procs = []
        self.syncs = collections.deque([timeline("seed", [event("Seed", "seed-word")],
                                                 prev="before-first-listen")])
        self.pages = {}
        self.gap_limits = {"2"}
        self.lock = threading.Lock()

    def log(self, msg):
        print(f"{self.options.case}: {msg}", flush=True)

    def http(self, path, query):
        with self.lock:
            self.requests.append((path, query))
            if path == BASE + "/sync":
                since = query.get("since", [None])[0]
                filt = json.loads(query["filter"][0])
                assert filt["room"]["rooms"] == [ROOM], filt
                assert filt["room"]["timeline"]["types"] == ["m.room.message"], filt
                assert filt["room"]["timeline"]["limit"] == (100 if self.options.old else 2), filt
                return 200, self.syncs.popleft() if self.syncs else {"next_batch": since}
            if path.endswith("/messages"):
                assert path == f"{BASE}/rooms/{ROOM}/messages", path
                assert query["dir"] == ["f"] and query["limit"][0] in self.gap_limits, query
                assert json.loads(query["filter"][0])["types"] == ["m.room.message"], query
                src, dst = query["from"][0], query["to"][0]
                self.log(f"messages from={src} to={dst}")
                page = self.pages[(src, dst)]
                return page(query) if callable(page) else page
            if path == BASE + "/account/whoami":
                return 200, {"user_id": BOT, "device_id": "played"}
            if path == BASE + "/createRoom":
                return 200, {"room_id": ROOM}
            if path == f"{BASE}/rooms/{ROOM}/state":
                return 200, [state("m.room.join_rules", "", join_rule="invite"),
                             state("m.room.history_visibility", "", history_visibility="joined"),
                             state("m.room.member", BOT, membership="join"),
                             state("m.room.member", LIVING, membership="join")]
            if path.startswith(f"{BASE}/rooms/{ROOM}/send/m.room.message/"):
                return 200, {"event_id": "$Post"}
            raise AssertionError((path, query))

    @contextlib.contextmanager
    def running(self):
        fixture = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def log_message(self, *args):
                pass

            def request(self):
                length = int(self.headers.get("Content-Length", 0))
                self.rfile.read(length)
                parsed = urllib.parse.urlsplit(self.path)
                try:
                    assert self.headers.get("Authorization") == "Bearer played-token"
                    status, body = fixture.http(urllib.parse.unquote(parsed.path),
                                                urllib.parse.parse_qs(parsed.query))
                except Exception as e:
                    fixture.errors.append(repr(e))
                    status, body = 403, {"errcode": "M_FORBIDDEN"}
                if parsed.path.endswith("/sync") and not body.get("rooms"):
                    time.sleep(.04)
                data = json.dumps(body).encode()
                self.send_response(status)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                with contextlib.suppress(BrokenPipeError, ConnectionResetError):
                    self.wfile.write(data)

            do_GET = do_POST = do_PUT = request

        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        self.write_exec("psecret", f"""#!{sys.executable}
import sys
if sys.argv[1:] == ["show", "-o", "played"]:
    print("played-token")
elif sys.argv[1:] == ["show", "played", "homeserver"]:
    print("http://127.0.0.1:{server.server_port}")
else:
    sys.exit("unexpected played credential request")
""")
        self.write_exec("pflow", f"""#!{sys.executable}
import pathlib, sys, time
with open("flow.log", "a") as log:
    print(sys.argv[1], file=log, flush=True)
if "blocked-word" in sys.argv[1]:
    deadline = time.monotonic() + 6
    while not pathlib.Path("unblock").exists() and time.monotonic() < deadline:
        time.sleep(.015)
print("{FLOW_REFUSAL}" if "refused-word" in sys.argv[1] else "Sent.played")
""")
        try:
            self.launch("communication-translator", "tuning")
            settings = "[]" if self.options.old else "[ --sync-limit=2 --gap-pages=4 ]"
            self.say("tuning", "{ Some.{ " + self.options.matrix + " " + settings +
                     " } Some.{ ./psecret [] } None Some.{ ./pflow [] } }")
            self.start_nexus()
            for setting in ("Credential.AccessToken.played", f"Living.{LIVING}",
                            "Device.played", "Listening.1", "CallTimeout.8", "Pause.1",
                            "Choosing.Everyone", f"Unthreaded.Some.{FACULTY}"):
                reply = self.meta("Configure." + setting)
                assert reply.startswith("Configured."), (setting, reply)
            reply = self.say("translator", f"CommunicateReferenced.{{ {FACULTY} seed fixture }}")
            assert reply == "CommunicatedReferenced.Post", reply
            self.wait("initial cursor committed", lambda: "seed" in self.since())
            assert self.words() == ["seed-word"], self.calls()
            assert "seed-word" in self.inbox()
            assert "OlderLeftOut" not in self.meta("ReadIntake")
            assert not self.from_tokens()
            yield self
        finally:
            (self.work / "unblock").touch()
            for proc in reversed(self.procs):
                if proc.poll() is None:
                    proc.kill()
                proc.wait(timeout=4)
            server.shutdown()
            server.server_close()
            thread.join(timeout=3)
            assert not self.errors, self.errors

    def write_exec(self, name, content):
        path = self.work / name
        path.write_text(content)
        path.chmod(0o700)

    def launch(self, name, socket):
        with open(self.work / (name + ".log"), "ab") as log:
            proc = subprocess.Popen([self.options.bins / name], cwd=self.work,
                                    stdin=subprocess.DEVNULL, stdout=log, stderr=log)
        self.procs.append(proc)
        self.wait(name, lambda: (self.work / socket).is_socket() or proc.poll() is not None)
        assert proc.poll() is None, (name, (self.work / (name + ".log")).read_text())
        return proc

    def start_nexus(self):
        for name in ("nexus", "nexus-meta"):
            (self.work / name).unlink(missing_ok=True)
        self.nexus = self.launch("communication-nexus", "nexus-meta")

    def stop_nexus(self):
        self.nexus.kill()
        self.nexus.wait(timeout=4)

    def say(self, sock, datom):
        return subprocess.check_output([self.options.bins / "say", sock, datom],
                                       cwd=self.work, timeout=5, text=True).strip()

    def meta(self, datom):
        return self.say("translator-meta", datom)

    def inbox(self):
        return self.say("translator", f"Inbox.{{ {FACULTY} 20 }}")

    def calls(self):
        file = self.work / "flow.log"
        return file.read_text().splitlines() if file.exists() else []

    def words(self):
        return [line.split("» ", 1)[1].removesuffix(" } }") for line in self.calls()]

    def arms(self, sync, pages=None):
        with self.lock:
            if pages:
                self.pages.update(pages)
            self.syncs.append(sync)

    def since(self):
        with self.lock:
            return [q.get("since", [None])[0] for p, q in self.requests if p == BASE + "/sync"]

    def from_tokens(self):
        with self.lock:
            return [q["from"][0] for p, q in self.requests if p.endswith("/messages")]

    def wait(self, condition, read, seconds=8):
        until = time.monotonic() + seconds
        while time.monotonic() < until:
            result = read()
            if result:
                return result
            time.sleep(.02)
        raise AssertionError(f"{condition}; since={self.since()[-12:]}, "
                             f"pages={self.from_tokens()}, Flow={self.calls()}, errors={self.errors}")


def page(src, events, end=None):
    value = {"start": src, "chunk": events}
    if end is not None:
        value["end"] = end
    return 200, value


def gap(p):
    a = event("GapA", "older-word")
    edit = event("Edit", "edited-word", edit="$GapA")
    tail = event("Tail", "tail-word")
    p.arms(timeline("closed", [tail], prev="before-tail"), {
        ("seed", "before-tail"): page("seed", [a], "mid"),
        ("mid", "before-tail"): page("mid", [], "later"),
        ("later", "before-tail"): page("later", [a, edit], "overlap"),
        ("overlap", "before-tail"): page("overlap", [tail], "before-tail"),
    })
    p.wait("new cursor", lambda: "closed" in p.since())
    p.log(f"Flow={p.calls()} Inbox={p.inbox()}")
    assert p.words() == ["seed-word", "older-word", "edited-word", "tail-word"], \
        "limited sync advanced but chronological gap words were not delivered exactly once"
    assert p.from_tokens() == ["seed", "mid", "later", "overlap"], p.from_tokens()
    box = p.inbox()
    assert "edited-word" in box and "tail-word" in box and "older-word" not in box
    assert p.calls()[1].split("»", 1)[0] == p.calls()[2].split("»", 1)[0]


def partial(p):
    partial_event = event("Part", "partial-word")
    tail = event("Stop", "finish-word")
    response = timeline("finished", [tail], prev="bound")
    p.arms(response, {
        ("seed", "bound"): page("seed", [partial_event], "mid"),
        ("mid", "bound"): (403, {"errcode": "M_FORBIDDEN"}),
    })

    def observed():
        intake = p.meta("ReadIntake")
        return intake if "Unheard.Refused.{ 403 M_FORBIDDEN }" in intake else None

    diag = p.wait("failed page reported in the intake", observed)
    assert "finished" not in p.since(), "cursor advanced without a completed gap"
    assert p.words() == ["seed-word", "partial-word"], p.calls()
    assert "partial-word" in p.inbox() and "finish-word" not in p.inbox()
    p.log(diag)
    p.stop_nexus()
    start = len(p.since())
    with p.lock:
        p.pages[("mid", "bound")] = page("mid", [], "bound")
    p.start_nexus()
    p.wait("durable continuation reaches the frozen tail", lambda: "finished" in p.since()[start:])
    assert p.since()[start] == "finished", p.since()[start:]
    assert p.from_tokens().count("seed") == 1 and p.from_tokens()[-1] == "mid", p.from_tokens()
    assert p.words() == ["seed-word", "partial-word", "finish-word"], p.calls()
    p.log(f"restart went straight to mid; sync resumed at finished, Flow={p.calls()}")


def refusal(p):
    p.arms(timeline("refused", [event("Nope", "refused-word")]))
    p.wait("refused cursor committed", lambda: "refused" in p.since())
    diag = p.meta("ReadIntake")
    assert "Untold" in diag and FLOW_REFUSAL in diag, diag
    assert p.words() == ["seed-word", "refused-word"], p.calls()
    assert "refused-word" in p.inbox()
    p.log(f"before restart: {diag}, Inbox={p.inbox()}")
    p.stop_nexus()
    start = len(p.since())
    p.arms(timeline("refusal-replay", [event("Nope", "refused-word")]))
    p.start_nexus()
    p.wait("refusal replay passed", lambda: "refusal-replay" in p.since()[start:])
    assert p.since()[start] == "refused", p.since()[start:]
    assert p.words() == ["seed-word", "refused-word"], p.calls()
    assert "refused-word" in p.inbox()
    assert "Untold" not in p.meta("ReadIntake")
    p.log("one Flow call for the refused word; Inbox kept, no retry, Untold reset")


def crash(p):
    response = timeline("crash-done", [event("Good", "admitted-word"),
                                      event("Stop", "blocked-word")])
    p.arms(response)
    p.wait("second Flow attempt blocked after first returned Sent",
           lambda: p.words()[-2:] == ["admitted-word", "blocked-word"])
    assert "crash-done" not in p.since()
    p.stop_nexus()
    (p.work / "unblock").touch()
    start = len(p.since())
    p.arms(response)
    p.start_nexus()
    p.wait("cursor commits after replay", lambda: "crash-done" in p.since()[start:])
    assert p.since()[start] == "seed", p.since()[start:]
    assert p.words() == ["seed-word", "admitted-word", "blocked-word"], p.calls()
    p.log("the first word stayed journaled; the surviving translator returned its kept second answer")


def replay(p):
    original = event("Original", "original-word")
    p.arms(timeline("after-edit", [original, event("Edit1", "newer-word", edit="$Original")]))
    p.wait("original and edit reached Flow", lambda: "after-edit" in p.since())
    assert p.words() == ["seed-word", "original-word", "newer-word"], p.calls()
    p.stop_nexus()
    p.arms(timeline("after-replay", [original]))
    p.start_nexus()
    p.wait("replay passed", lambda: "after-replay" in p.since())
    assert p.words() == ["seed-word", "original-word", "newer-word"], p.calls()
    assert "newer-word" in p.inbox() and "original-word" not in p.inbox(), p.inbox()
    p.log("original event returned after restart; it neither reached Flow again nor undid the edit")


def empty_checkpoint(p):
    (p.work / "intake.datom").write_text("{ 2 1048576 2 }")
    p.arms({"next_batch": "idle-a"})
    p.wait("first empty cursor was used", lambda: "idle-a" in p.since())
    start = len(p.since())
    p.stop_nexus()
    p.start_nexus()
    p.wait("first start after one changed empty", lambda: len(p.since()) > start)
    assert p.since()[start] == "seed", p.since()[start:]
    p.arms({"next_batch": "idle-b"})
    p.wait("new first cursor was used", lambda: "idle-b" in p.since())
    p.arms({"next_batch": "idle-c"})
    p.wait("second cursor was used", lambda: "idle-c" in p.since())
    p.stop_nexus()
    start = len(p.since())
    p.start_nexus()
    p.wait("first start after two changed empties", lambda: len(p.since()) > start)
    assert p.since()[start] == "idle-c", p.since()[start:]
    assert p.words() == ["seed-word"], p.calls()
    p.log("after one changed empty restarted at seed, after two at idle-c")


def multipart_bytes(p):
    # Two large words exceed this fixture's configured part budget; one fits.
    # The fixture honours the request's limit and issues a new start token.
    (p.work / "intake.datom").write_text("{ 2 800 1 }")
    history = [f"history-{i}-" + "x" * 480 for i in range(7)]
    p.gap_limits.add("1")
    for i in range(len(history)):
        def read(query, i=i):
            count = int(query["limit"][0])
            end = min(i + count, len(history))
            return page("seed" if i == 0 else f"page-{i}", [
                event(f"Large{j}", history[j]) for j in range(i, end)
            ], "bound" if end == len(history) else f"page-{end}")
        p.pages[("seed" if i == 0 else f"page-{i}", "bound")] = read
    p.arms(timeline("after-many", [event("Frozen", "frozen-tail")], prev="bound"))
    p.wait("all parts and tail closed", lambda: "after-many" in p.since(), seconds=12)
    assert p.words() == ["seed-word", *history, "frozen-tail"]
    actual = [(q["from"][0], q["limit"][0]) for path, q in p.requests if path.endswith("/messages")]
    assert actual[:4] == [("seed", "2"), ("seed", "1"), ("page-1", "2"), ("page-1", "1")], actual
    assert len(set(p.from_tokens())) == 7, actual
    p.log(f"seven page starts, refetched over-budget pages at the same token: {actual}")


def pacing(p):
    # Zero used to turn the configured failure wait into an immediate retry.
    # The shortest positive pause in the contract is one second.
    assert p.meta("Configure.Pause.0") == "Configured.Pause.0"
    head = len(p.since())
    p.wait("an unchanged sync was requested", lambda: len(p.since()) > head)
    time.sleep(.35)
    unchanged = len(p.since()) - head
    p.log(f"fast idle syncs in the sample: {unchanged}")
    assert unchanged <= 2, p.since()[head:]
    p.arms({"next_batch": "idle-paced-1"})
    p.arms({"next_batch": "idle-paced-2"})
    p.arms({"next_batch": "idle-paced-3"})
    p.wait("first changed empty cursor", lambda: "idle-paced-1" in p.since())
    time.sleep(.35)
    assert "idle-paced-2" not in p.since(), p.since()
    p.wait("empty checkpoints still advanced", lambda: "idle-paced-3" in p.since())
    assert p.words() == ["seed-word"]
    p.log("changed empty cursors were paced too and finished without a Flow call")


def stationary_gap(p):
    p.arms(timeline("seed", [event("StillTail", "invalid-stationary-tail")], prev="bound"), {
        ("seed", "bound"): page("seed", [], "bound"),
    })

    def observed():
        if p.from_tokens():
            raise AssertionError("stationary limited sync attempted another gap")
        return "limited sync did not advance the room cursor" in p.meta("ReadIntake")

    p.wait("stationary limited sync is a reported failure", observed)
    assert p.words() == ["seed-word"], p.calls()
    p.arms(timeline("after-stationary", [event("LaterValid", "next-valid-word")]))
    p.wait("a subsequent valid sync continued", lambda: "after-stationary" in p.since())
    assert p.words() == ["seed-word", "next-valid-word"], p.calls()
    p.log("stationary limited sync did not freeze a gap; the later valid sync continued")


def flow_away(p):
    def tune(program):
        p.say("tuning", "{ Some.{ " + p.options.matrix + " [ --sync-limit=2 ] } "
              "Some.{ ./psecret [] } None Some.{ " + program + " [] } }")

    tune("./unavailable")
    unseen = event("Unavailable", "word-while-away")
    p.arms(timeline("while-away", [unseen]))
    p.wait("Flow absence recorded at the cursor", lambda: "while-away" in p.since())
    intake = p.meta("ReadIntake")
    assert "Untold" in intake and "NotFound" in intake, intake
    assert "word-while-away" in p.inbox() and p.words() == ["seed-word"]
    tune("./pflow")
    p.arms(timeline("after-away", [unseen, event("Back", "word-after-return")]))
    p.wait("a distinct word reached the returned Flow", lambda: "after-away" in p.since())
    assert p.words() == ["seed-word", "word-after-return"], p.calls()
    p.log("terminal Untold for unavailable Flow unchanged; only the distinct later word reached Flow")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bins", type=lambda p: pathlib.Path(p).resolve())
    parser.add_argument("matrix", type=lambda p: str(pathlib.Path(p).resolve()))
    parser.add_argument("--old", action="store_true")
    parser.add_argument("case", choices=["gap", "partial", "refusal", "crash", "replay", "empty_checkpoint", "multipart_bytes", "pacing", "stationary_gap", "flow_away"])
    options = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="communication-played-") as place:
        p = Played(pathlib.Path(place), options)
        with p.running():
            globals()[options.case](p)
            p.log("PASS")


if __name__ == "__main__":
    main()
