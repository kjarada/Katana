"""Take the crate updates that are at least two weeks old (CLAUDE.md section 3).

The owner's rules for crates: each is pinned in Cargo.lock at a release at
least two weeks old, and listed with its licence in THIRD_PARTY_NOTICES.md.
`cargo update` knows neither, so this takes what it offers one crate at a
time, at the newest version that keeps both:

- the newest release within the manifests' requirements (what
  `cargo update --dry-run` names) published at least AGE days ago, not
  yanked, not a pre-release; a crate whose every newer release is younger
  waits, and is listed;
- of the same licence as the version it replaces (crates.io's `license`
  field), so the notices stay true; one whose licence changed is listed for
  the owner;
- bringing no crate Cargo.lock did not have: a new crate needs the owner's
  knowledge and a notice of its own, so such an update is undone and listed.

The notices' version cells follow the versions taken. The crate files are
then fetched from static.crates.io and checked against Cargo.lock's
checksums; where this machine's network refuses them (the organisation's
filter, docs/building.md), Cargo.lock is put back as it was, the planned one
is kept in build/Cargo.lock.planned, and build/crates_to_fetch.json lists
the files for tools/fetch_through_vm.ps1 to fetch in the owner's Hyper-V VM.

    python tools/update_crates.py            # the plan: what would be taken, and why not the rest
    python tools/update_crates.py --apply    # take it
    python tools/update_crates.py --finish   # after the VM fetch: take the planned Cargo.lock

Exit 0: done (or nothing to do); 3: the files wait for the VM fetch; 1: an error.
"""

from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
import tomllib
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LOCK = ROOT / "Cargo.lock"
NOTICES = ROOT / "THIRD_PARTY_NOTICES.md"
PLANNED = ROOT / "build" / "Cargo.lock.planned"
FETCH_LIST = ROOT / "build" / "crates_to_fetch.json"
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"
# crates.io's crawler policy: a User-Agent that names who is asking, and at
# most one request a second (https://crates.io/data-access).
USER_AGENT = "katana-build-update-crates (github.com/kjarada/Katana)"
REQUEST_GAP_S = 1.0
UPDATING = re.compile(r"^\s*Updating (\S+) v(\S+) -> v(\S+)")

_last_request = 0.0


def get_json(url: str) -> dict:
    global _last_request
    wait = REQUEST_GAP_S - (time.monotonic() - _last_request)
    if wait > 0:
        time.sleep(wait)
    _last_request = time.monotonic()
    request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(request, timeout=60) as response:
        return json.load(response)


def semver_key(text: str) -> tuple:
    core = text.split("+")[0]
    numbers, _, pre = core.partition("-")
    parts = [int(p) for p in numbers.split(".")]
    # A pre-release sorts below its release.
    return (*parts, 0 if pre else 1, pre)


def lock_packages(text: str) -> list[dict]:
    return tomllib.loads(text).get("package", [])


def cargo(*arguments: str, check: bool = True) -> subprocess.CompletedProcess:
    return subprocess.run(
        ["cargo", *arguments, "--manifest-path", str(ROOT / "Cargo.toml")],
        cwd=ROOT, capture_output=True, text=True, encoding="utf-8", check=check)


def offered_updates() -> list[tuple[str, str, str]]:
    """(name, current, newest within the requirements), as cargo names them."""
    result = cargo("update", "--dry-run")
    found = []
    for line in result.stderr.splitlines():
        match = UPDATING.match(line)
        if match:
            name, have, newest = match.groups()
            found.append((name, have, newest))
    return found


def same_licence(a: str, b: str) -> bool:
    """Whether two crates.io licence fields say the same: the older "A/B" is
    SPDX's "A OR B", and the order of a plain choice says nothing."""
    def terms(text: str) -> object:
        text = (text or "").replace("/", " OR ").strip()
        if "(" in text or " AND " in text or " WITH " in text:
            return " ".join(text.split())
        return frozenset(part.strip() for part in text.split(" OR "))
    return terms(a) == terms(b)


def choose(name: str, have: str, newest: str, age_days: int, now: dt.datetime) -> tuple[str | None, str]:
    """The version to take and why, or None and why not."""
    data = get_json(f"https://crates.io/api/v1/crates/{name}")
    versions = data.get("versions", [])
    by_number = {v["num"]: v for v in versions}
    current = by_number.get(have)
    cutoff = now - dt.timedelta(days=age_days)
    best = None
    youngest_waiting = None
    for version in versions:
        number = version["num"]
        if version.get("yanked") or "-" in number.split("+")[0]:
            continue
        if not (semver_key(have) < semver_key(number) <= semver_key(newest)):
            continue
        published = dt.datetime.fromisoformat(version["created_at"].replace("Z", "+00:00"))
        if published > cutoff:
            if youngest_waiting is None or semver_key(number) > semver_key(youngest_waiting[0]):
                youngest_waiting = (number, published)
            continue
        if best is None or semver_key(number) > semver_key(best["num"]):
            best = version
    if best is None:
        if youngest_waiting:
            days = (now - youngest_waiting[1]).days
            return None, f"{newest} is {days} day(s) old; taken at {age_days}"
        return None, "no newer release on crates.io"
    if current is not None and not same_licence(current.get("license"), best.get("license")):
        return None, (f"{best['num']}'s licence is {best.get('license')!r}, "
                      f"{have}'s {current.get('license')!r}: the owner's decision")
    return best["num"], f"published {best['created_at'][:10]}"


def cache_folder() -> Path | None:
    home = Path(os.environ.get("CARGO_HOME") or Path.home() / ".cargo")
    folders = sorted((home / "registry" / "cache").glob("index.crates.io-*"))
    return folders[0] if folders else None


def missing_files(packages: list[dict], cache: Path) -> list[dict]:
    missing = []
    for package in packages:
        if package.get("source") != CRATES_IO or "checksum" not in package:
            continue
        file = f"{package['name']}-{package['version']}.crate"
        if not (cache / file).exists():
            missing.append({
                "url": f"https://static.crates.io/crates/{package['name']}/{file}",
                "sha256": package["checksum"],
                "file": file,
                "destination": str(cache),
            })
    return missing


def download(entry: dict) -> bool:
    request = urllib.request.Request(entry["url"], headers={"User-Agent": USER_AGENT})
    try:
        with urllib.request.urlopen(request, timeout=120) as response:
            data = response.read()
    except (urllib.error.URLError, OSError):
        return False
    if hashlib.sha256(data).hexdigest() != entry["sha256"]:
        # What came back is not the crate: a filter's page, or worse.
        return False
    (Path(entry["destination"]) / entry["file"]).write_bytes(data)
    return True


def update_notices(taken: dict[tuple[str, str], str], gone: set[str] = frozenset()) -> int:
    """The notices' version cells that name a version taken, less the crates
    that left Cargo.lock (a row they leave empty is left for the owner); the
    count changed."""
    text = NOTICES.read_text(encoding="utf-8")
    changed = 0
    lines = text.split("\n")
    for index, line in enumerate(lines):
        if not line.startswith("| ") or line.count(" | ") < 3:
            continue
        cells = line.split(" | ")
        names = [n.strip() for n in cells[0].lstrip("| ").split(",")]
        versions = [v.strip() for v in cells[1].split(",")]
        if len(names) != len(versions):
            continue
        hit = False
        for k, (name, version) in enumerate(zip(names, versions)):
            if (name, version) in taken:
                versions[k] = taken[(name, version)]
                hit = True
                changed += 1
        kept = [(n, v) for n, v in zip(names, versions) if n not in gone]
        if kept and len(kept) < len(names):
            changed += len(names) - len(kept)
            names, versions = [n for n, _ in kept], [v for _, v in kept]
            hit = True
        if hit:
            cells[0] = "| " + ", ".join(names)
            cells[1] = ", ".join(versions)
            lines[index] = " | ".join(cells)
    if changed:
        NOTICES.write_text("\n".join(lines), encoding="utf-8", newline="\n")
    return changed


def finish() -> int:
    """After the VM fetch: every planned file in the cache and matching its
    checksum, then the planned Cargo.lock and the notices taken."""
    if not FETCH_LIST.exists() or not PLANNED.exists():
        print("nothing planned: run tools/update_crates.py --apply first")
        return 1
    plan = json.loads(FETCH_LIST.read_text(encoding="utf-8"))
    bad = []
    for entry in plan["files"]:
        path = Path(entry["destination"]) / entry["file"]
        if not path.exists() or hashlib.sha256(path.read_bytes()).hexdigest() != entry["sha256"]:
            bad.append(entry["file"])
    if bad:
        print(f"not in the cache, or not the crate Cargo.lock names: {', '.join(bad)}")
        return 1
    before = {p["name"] for p in lock_packages(LOCK.read_text(encoding="utf-8"))}
    shutil.copyfile(PLANNED, LOCK)
    after = {p["name"] for p in lock_packages(LOCK.read_text(encoding="utf-8"))}
    taken = {}
    for key, version in plan["taken"].items():
        name, _, have = key.rpartition("@")
        taken[(name, have)] = version
    notices = update_notices(taken, before - after)
    PLANNED.unlink()
    FETCH_LIST.unlink()
    print(f"crates: {len(taken)} taken; {notices} notice version(s) updated; Cargo.lock is the plan's")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--apply", action="store_true", help="take the updates (default: the plan)")
    parser.add_argument("--finish", action="store_true",
                        help="after tools/fetch_through_vm.ps1: check the files, take the planned Cargo.lock")
    parser.add_argument("--age-days", type=int, default=14,
                        help="the youngest release taken, in days (default 14: CLAUDE.md section 3)")
    args = parser.parse_args()
    if args.finish:
        return finish()
    now = dt.datetime.now(dt.timezone.utc)

    offered = offered_updates()
    if not offered:
        print("crates: every one is the newest its requirement allows")
        return 0
    plan, waiting = [], []
    for name, have, newest in offered:
        try:
            version, why = choose(name, have, newest, args.age_days, now)
        except (urllib.error.URLError, OSError, KeyError, ValueError) as error:
            version, why = None, f"crates.io could not be read: {error}"
        (plan if version else waiting).append((name, have, version or newest, why))
    for name, have, version, why in plan:
        print(f"take   {name} {have} -> {version} ({why})")
    for name, have, newest, why in waiting:
        print(f"wait   {name} {have} -> {newest}: {why}")
    if not args.apply or not plan:
        print(f"crates: {len(plan)} to take, {len(waiting)} waiting" + ("" if args.apply else " (the plan; --apply takes it)"))
        return 0

    original = LOCK.read_text(encoding="utf-8")
    known = {p["name"] for p in lock_packages(original)}
    taken: dict[tuple[str, str], str] = {}
    refused = []
    # Twice: a crate pinned exactly by another (wgpu-core by wgpu) moves only
    # once the one pinning it has.
    pending = plan
    for _ in range(2):
        retry = []
        for name, have, version, why in pending:
            before = LOCK.read_text(encoding="utf-8")
            result = cargo("update", "-p", f"{name}@{have}", "--precise", version, check=False)
            if result.returncode != 0:
                retry.append((name, have, version, why))
                continue
            after = lock_packages(LOCK.read_text(encoding="utf-8"))
            new = sorted({p["name"] for p in after} - known)
            if new:
                LOCK.write_text(before, encoding="utf-8", newline="\n")
                refused.append(f"{name} {version} brings {', '.join(new)}: a new crate needs a notice")
                continue
            taken[(name, have)] = version
        pending = retry
    # What would not move alone moves together: a family that pins its
    # members exactly (wasm-bindgen and its macros, zerocopy and its derive)
    # takes one `cargo update` naming them all, which unlocks them at once and
    # takes the newest each requirement allows. Kept only when every version
    # that moved is the one planned for it, so nothing younger slips in.
    if pending:
        before_text = LOCK.read_text(encoding="utf-8")
        before = {(p["name"], p["version"]) for p in lock_packages(before_text)}
        arguments = ["update"]
        for name, have, _, _ in pending:
            arguments += ["-p", f"{name}@{have}"]
        result = cargo(*arguments, check=False)
        planned = {(name, have): version for name, have, version, _ in pending}
        after = {(p["name"], p["version"]) for p in lock_packages(LOCK.read_text(encoding="utf-8"))}
        gone, came = before - after, after - before
        moved = {}
        for name, have in gone:
            new = [v for n, v in came if n == name]
            moved[(name, have)] = new[0] if len(new) == 1 else None
        wrong = [f"{n} {h} -> {v}" for (n, h), v in moved.items() if planned.get((n, h)) != v]
        new_names = {n for n, _ in came} - known
        if result.returncode != 0 or wrong or new_names:
            LOCK.write_text(before_text, encoding="utf-8", newline="\n")
            why = (result.stderr.strip().splitlines() or ["?"])[-1] if result.returncode else (
                f"brings {', '.join(sorted(new_names))}" if new_names else f"would also move {', '.join(wrong)}")
            for name, have, version, _ in pending:
                refused.append(f"{name} {have} -> {version}: not alone, nor with the rest ({why})")
        else:
            taken.update({key: version for key, version in moved.items()})
            print(f"together {', '.join(f'{n} {v}' for (n, _), v in moved.items())}")
            for name, have, version, _ in pending:
                if (name, have) not in moved:
                    # A version cargo offers only for a crate that wants it,
                    # one still waiting (a second roxmltree beside the first).
                    refused.append(f"{name} {have} -> {version}: moves with the crate that requires it")
    for line in refused:
        print(f"left   {line}")

    packages = lock_packages(LOCK.read_text(encoding="utf-8"))
    cache = cache_folder()
    missing = missing_files(packages, cache) if cache else []
    unfetched = [entry for entry in missing if not download(entry)]
    if unfetched:
        PLANNED.parent.mkdir(exist_ok=True)
        shutil.copyfile(LOCK, PLANNED)
        FETCH_LIST.write_text(json.dumps({"taken": {f"{n}@{h}": v for (n, h), v in taken.items()},
                                          "files": unfetched}, indent=1), encoding="utf-8")
        LOCK.write_text(original, encoding="utf-8", newline="\n")
        print(f"crates: {len(unfetched)} file(s) refused by this machine's network: Cargo.lock is as it was; "
              f"run tools/fetch_through_vm.ps1 in an elevated PowerShell to fetch them in the Hyper-V VM "
              f"and take {FETCH_LIST.relative_to(ROOT)}'s plan")
        return 3
    notices = update_notices(taken, known - {p["name"] for p in packages})
    print(f"crates: {len(taken)} taken, {len(refused)} left, {len(waiting)} waiting; "
          f"{notices} notice version(s) updated")
    return 0


if __name__ == "__main__":
    sys.exit(main())
