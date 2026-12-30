#!/usr/bin/env python3
"""Played rollback of an open gap, using real old and new binaries in scratch."""
import argparse
import json
import os
import pathlib
import tempfile
import time
import types

from played import Played, event, page, timeline

MISMATCH = "saved gap no longer fits the room cursor"


def stop(p):
    p.stop_nexus()
    p.translator.kill()
    p.translator.wait(timeout=4)


def start(p, bins):
    for name in ("translator", "translator-meta", "tuning"):
        (p.work / name).unlink(missing_ok=True)
    p.options.bins = bins
    p.translator = p.launch("communication-translator", "tuning")
    p.start_nexus()


def ticks(proc):
    fields = pathlib.Path(f"/proc/{proc.pid}/stat").read_text().rsplit(")", 1)[1].split()
    return int(fields[11]) + int(fields[12])


def run(p, old, candidate, overlap):
    with p.running():
        p.translator = p.procs[0]
        original = (p.work / "programs.signal").read_bytes()
        prefix = event("Prefix", "already-told")
        tail = event("Frozen", "frozen-tail")
        refused = (403, {"errcode": "M_FORBIDDEN"})
        p.arms(timeline("original-gap-end", [tail], prev="bound"), {
            ("seed", "bound"): page("seed", [prefix], "mid"),
            ("mid", "bound"): refused,
        })
        p.wait("the first page was kept before the second refused",
               lambda: "Unheard.Refused" in p.meta("ReadIntake"))
        assert p.words() == ["seed-word", "already-told"]
        stop(p)

        old_start = len(p.since())
        p.arms(timeline("rollback-a", [tail if overlap else event("OldA", "old-a")],
                        prev="bound"))
        p.arms(timeline("rollback-b", [event("OldB", "old-b")]))
        start(p, old)
        p.wait("0.18.6 committed its cursor", lambda: "rollback-b" in p.since()[old_start:])
        assert p.since()[old_start] == "seed", p.since()
        prior = ["seed-word", "already-told", "frozen-tail" if overlap else "old-a", "old-b"]
        assert p.words() == prior, p.calls()
        stop(p)

        def mismatch_and_pause():
            before_pages, before_syncs = len(p.from_tokens()), len(p.since())
            start(p, candidate)
            started = ticks(p.nexus)
            # Check the diagnostic independently in ReadIntake and stderr.
            limit = time.monotonic() + .75
            status = None
            while time.monotonic() < limit:
                status = p.meta("ReadIntake")
                if MISMATCH in status:
                    break
                time.sleep(.02)
            elapsed_ticks = ticks(p.nexus) - started
            p.log(f"after re-upgrade: {status}; {elapsed_ticks} Nexus CPU ticks")
            assert MISMATCH in status, status
            assert MISMATCH in (p.work / "communication-nexus.log").read_text()
            time.sleep(.22)
            assert len(p.from_tokens()) == before_pages and len(p.since()) == before_syncs
            assert ticks(p.nexus) - started < os.sysconf("SC_CLK_TCK") * .15
            return before_pages, before_syncs

        # Kill once during the reconciliation pause itself, then again
        # after the next part has advanced but before the gap closes.
        mismatch_and_pause()
        stop(p)
        with p.lock:
            p.pages[("mid", "bound")] = page("mid", [prefix, event("Missing", "missing-middle")], "last")
            p.pages[("last", "bound")] = refused
        mid_start, head = mismatch_and_pause()
        p.wait("recovery saved middle and stopped at last",
               lambda: "last" in p.from_tokens()[mid_start:]
               and "Unheard.Refused" in p.meta("ReadIntake"))
        assert p.from_tokens()[mid_start:][0] == "mid"
        assert p.words() == [*prior, "missing-middle"]
        assert len(p.since()) == head
        stop(p)

        with p.lock:
            p.pages[("last", "bound")] = page("last", [event("Last", "missing-last")], "bound")
        p.arms(timeline("after-recovery", [prefix, event("Fresh", "fresh-word")]))
        resumed, head = mismatch_and_pause()
        p.wait("recovery kept the rollback cursor and then heard new words",
               lambda: "after-recovery" in p.since()[head:])
        assert p.from_tokens()[resumed:] == ["last"], p.from_tokens()[resumed:]
        assert p.since()[head] == "rollback-b", p.since()[head:]
        assert "original-gap-end" not in p.since()[head:]
        expected = [*prior, "missing-middle", "missing-last", "frozen-tail", "fresh-word"]
        assert p.words() == expected, p.calls()
        assert all(word in p.inbox() for word in expected), p.inbox()
        assert (p.work / "programs.signal").read_bytes() == original
        stop(p)

        head = len(p.since())
        start(p, candidate)
        p.wait("recovered cursor survived a final kill", lambda: len(p.since()) > head)
        assert p.since()[head] == "after-recovery"
        assert p.words() == expected
        p.log(f"PASS: resumed at last; used rollback-b then after-recovery; Flow={p.words()}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("old", type=pathlib.Path)
    parser.add_argument("pinned_helper", type=pathlib.Path)
    parser.add_argument("candidate", type=pathlib.Path)
    parser.add_argument("--legacy-overlap", action="store_true")
    opts = parser.parse_args()
    old, candidate = opts.old.resolve(), opts.candidate.resolve()
    with tempfile.TemporaryDirectory(prefix="communication-rollback-") as where:
        p = Played(pathlib.Path(where), types.SimpleNamespace(
            bins=candidate, matrix=str(opts.pinned_helper.resolve()), old=True,
            case="rollback-overlap" if opts.legacy_overlap else "rollback",
        ))
        p.gap_limits = {"100"}
        original_http = p.http

        def old_filter_default(path, query):
            if path.endswith("/sync"):
                filter_data = json.loads(query["filter"][0])
                filter_data["room"]["timeline"].setdefault("limit", 100)
                query = {**query, "filter": [json.dumps(filter_data)]}
            return original_http(path, query)

        p.http = old_filter_default
        run(p, old, candidate, opts.legacy_overlap)


if __name__ == "__main__":
    main()
