#!/usr/bin/env python3
"""The static view's review script, `actions.js`, run in headless Chromium
against a real export, its download fed to `tm apply` (full review row 15;
owner ruling of 2026-12-23). The Rust tests check a copy of what the script
writes; this runs the script itself.

    python3 scripts/ci/static-view-actions.py TM_BINARY

In a temporary directory: a project from fixtures/ (`tm init`, de.tsv
registered, report.md added, one qualitative claim), `tm view --out`, the
claim's page opened in Chromium, "confirm" ticked and a note typed, the
download button's `actions.json` saved, `tm apply` answered `y`, and the
claim's review checked on the chain with that note.

Exit 0 when every check passes; 1 with a message naming the failed check;
2 for a usage error. Needs Playwright for Python with Chromium (CI's
`static-view-actions` job installs both); nothing else beyond the standard
library.
"""

import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

NOTE = "checked in headless Chromium"


class CheckFailed(Exception):
    pass


def check(ok, what):
    if not ok:
        raise CheckFailed(what)


def drive_review(page, outcome, note, download_to):
    """Open the claim page at `page` (a path), tick `outcome`, type `note`,
    and save what the download button offers to `download_to`. Returns the
    page's `tm-review` block, the item count the page shows, and any script
    errors the page raised."""
    from playwright.sync_api import sync_playwright

    errors = []
    with sync_playwright() as p:
        browser = p.chromium.launch()
        try:
            context = browser.new_context(accept_downloads=True)
            tab = context.new_page()
            tab.on("pageerror", lambda e: errors.append(str(e)))
            tab.goto(Path(page).resolve().as_uri())
            block = json.loads(tab.text_content("#tm-review"))
            tab.check(f"form.tm-review input[name=outcome][value={outcome}]")
            tab.fill("form.tm-review input[name=note]", note)
            # Enter in the note field must not submit the form (a GET that
            # reloads the page with the note in its URL).
            url_before = tab.url
            tab.press("form.tm-review input[name=note]", "Enter")
            check(tab.url == url_before, f"Enter in the note field changed the URL to {tab.url}")
            count = tab.text_content("#tm-count")
            with tab.expect_download() as download:
                tab.click("#tm-download")
            download.value.save_as(str(download_to))
        finally:
            browser.close()
    return block, count, errors


def main():
    if len(sys.argv) != 2:
        print(__doc__.split("\n\n")[1], file=sys.stderr)
        return 2
    tm = Path(sys.argv[1]).resolve()
    if not tm.is_file():
        print(f"static-view-actions: {tm} does not exist", file=sys.stderr)
        return 2
    root = Path(__file__).resolve().parents[2]
    with tempfile.TemporaryDirectory() as tmp_name:
        tmp = Path(tmp_name)
        repo = tmp / "repo"
        shutil.copytree(root / "fixtures", repo)
        (repo / ".git").mkdir()
        env = dict(os.environ)
        env.update(HOME=str(tmp / "home"), XDG_CONFIG_HOME=str(tmp / "config"), XDG_CACHE_HOME=str(tmp / "cache"))
        for name in ("AGENTBOX_SESSION", "AGENTBOX_AGENT", "CLAUDECODE"):
            env.pop(name, None)

        def run(*args, stdin=None):
            r = subprocess.run([str(tm), *args], cwd=repo, env=env, input=stdin, capture_output=True, text=True)
            check(r.returncode == 0, f"tm {' '.join(args)} exited {r.returncode}: {r.stderr.strip()}")
            return r.stdout

        def run_json(*args, stdin=None):
            return json.loads(run(*args, "--json", stdin=stdin))

        run("init", "--record", str(tmp / "record"))
        run("file", "register", "de.tsv", "--title", "Differential expression", "--description", "Fold changes")
        run("report", "add", "report.md")
        added = run_json(
            "claim", "add", "--report", "report.md", "--sentence", "The table was measured",
            "--cited", "F1@v1", "--kind", "qualitative",
        )
        ref = added["ref"]
        out = tmp / "view"
        run("view", "--out", str(out))

        actions = tmp / "actions.json"
        block, count, errors = drive_review(out / "claims" / f"{ref}.html", "confirmed", NOTE, actions)
        check(errors == [], f"the page raised script errors: {errors}")
        check(count == "1", f"the page counts {count!r} ticked items, not 1")
        written = json.loads(actions.read_text(encoding="utf-8"))
        want = {
            "actions": 1,
            "exported_at": block["exported_at"],
            "chain_head": block["chain_head"],
            "items": [{"op": "claim.review", "ref": ref, "revision": block["revision"], "outcome": "confirmed", "note": NOTE}],
        }
        check(written == want, f"actions.json is {written}, not {want}")

        applied = run_json("apply", str(actions), stdin="y\n")
        check(len(applied.get("applied", [])) == 1, f"tm apply applied {applied}")
        show = run_json("claim", "show", ref)
        reviews = show.get("reviews", [])
        check(
            len(reviews) == 1 and reviews[0].get("note") == NOTE and reviews[0].get("outcome") == "confirmed",
            f"{ref}'s reviews are {reviews}",
        )
    print(f"static-view-actions: {ref} reviewed through actions.js and tm apply")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except CheckFailed as e:
        print(f"static-view-actions: FAIL: {e}", file=sys.stderr)
        sys.exit(1)
