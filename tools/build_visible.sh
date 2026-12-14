#!/usr/bin/env bash
# Builds and tests Katana in a console window of its own, so the owner sees
# every line of the build and the test run as it happens (the owner's standing
# instruction of 2026-11-03).
#
# Why a window: Claude's shell moves a command still running after ten minutes
# to the background, and in the IDE its output is not shown to the owner, so a
# full build or the whole suite was never seen. The window is the owner's view;
# every line also goes to a log Claude reads.
#
# Katana is Rust (docs/rust.md): the build is cargo's, and the process-level
# tests - the command-line tests, the headless window tests, the update and
# repository checks - are CTest's, from a CMake project that compiles nothing
# and runs the programs cargo built (the test runner, docs/building.md).
#
#   tools/build_visible.sh [wsl] [build]             clippy and the build, no tests: what a
#                                                    run during development is (the owner's
#                                                    instruction of 2026-12-09: the tests run
#                                                    only for a release to GitHub)
#   tools/build_visible.sh [wsl] release             clippy, the build, cargo test, then the
#                                                    runner's whole suite: before a release
#   tools/build_visible.sh [wsl] all                 the same as release, its older name
#   tools/build_visible.sh [wsl] update              the toolchain brought up to date (MSYS2
#                                                    whole, rustup; in WSL the prefix's pinned
#                                                    set), then the build and one program run.
#                                                    Every build, cargo and release run first
#                                                    reports what is out of date (2026-12-09)
#   tools/build_visible.sh [wsl] cargo [args...]     the Rust workspace alone: clippy, build,
#                                                    test; with cargo test arguments, only
#                                                    those tests
#   tools/build_visible.sh [wsl] test [ctest args]   the runner's suite only, against the
#                                                    programs the last build made, e.g.
#                                                    test -R PlanContextMenu
#   tools/build_visible.sh targets                   the release's targets this machine
#                                                    cannot run (ARM64 Windows and Linux,
#                                                    macOS), compiled: Clippy of every crate
#                                                    below the GDAL and PDAL shims, on
#                                                    Windows, with rustup's toolchain
#   tools/build_visible.sh close                     close this checkout's windows whose run
#                                                    has ended
#   tools/build_visible.sh prune                     delete the WSL build folders of
#                                                    worktrees that are gone (no window)
#
# A worktree's first WSL build starts from a copy of the main checkout's cargo
# folder, so the third-party crates are compiled once on this machine, not once
# a worktree (seed_from_main_checkout).
#
# With `wsl` a phase runs in the WSL distribution; without it the same phases
# run natively on Windows, in MSYS2 UCRT64 (docs/rust.md, "Windows, once the
# port works"; the owner lifted the WSL-only rule on 2026-11-16). Every
# Windows build ends with tools/stage_windows.sh --beside, which puts the
# programs' DLLs and data where a program started from Explorer finds them.
#
# Gone with the C++ (2026-11-15): `build` with its CMake targets, the C++
# configure and its ninja, and the two gates `gate` and `wgate`, which ran the
# C++ suite's cli and window tests against the Rust programs and compared the
# replies with the C++ programs' own. Their oracle, the C++ build, no longer
# exists; what they held is the suite the runner now runs against the Rust
# alone.
#
# A window stays open at its end so that the owner can read it; once its status
# file has been read, Claude closes it with `close` (the owner's instruction of
# 2026-11-05, "make sure to close any finished cmd"). A window whose run is
# still going is never closed: its bash has the run below it, and a finished
# one, waiting at its last prompt, has nothing.
#
# `wsl` runs the phase in the WSL distribution Ubuntu-24.04 (KATANA_WSL_DISTRO
# for another) with the conda-forge prefix of tools/setup_linux_toolchain.py
# (/opt/katana-toolchain, or KATANA_TOOLCHAIN): cargo and the runner both
# building on WSL's own disk, in ~/katana-build/<worktree>/ (cargo/ and
# tests/), because a build on /mnt/d is slow. The window, the log and the
# status file are on the Windows side as for any run, in build/wsl/, so they
# are waited on and read the same way. Git is never run inside WSL: a worktree
# made by Windows git names its repository by a D:/ path that Linux cannot
# open, and the build needs no git.
#
# Run from Claude's shell it opens the window and returns at once, printing
# where the log and the status file are. The status file appears when the run
# ends and holds exit=<code>: wait for it, judge the run by that code, then
# read the log. The window stays open at the end until the owner presses Enter
# or closes it.
#
# The log and the status file are in build/wsl/ for a WSL run and in
# build/windows/ for a native one. KATANA_BUILD_JOBS caps cargo's jobs, e.g. 4
# when agents build in several worktrees at once. A second run of the same kind
# while one is going is refused: two cargos in one target folder queue on its
# lock, and two runners in one directory overwrite each other's results.
# KATANA_TOOLCHAIN_BIN is put first on PATH in a native run, before
# /c/msys64/ucrt64/bin (which is always there, for cargo, cmake and ninja).
#
# Everything is in main(), called from the last line: bash reads a script as it
# runs it, so a window still open while this file was edited resumed at its old
# byte offset in the new text - mid-line, and once a step away from starting a
# second build. Parsed whole before it runs, an open window never reads the file
# again.

main() {
    local root script build log status running arguments phase host=windows
    root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
    script="$root/tools/build_visible.sh"

    # ---- inside WSL, started by a window below: run the steps, nothing else ---------------
    if [ "${1:-}" = "--inside-wsl" ]; then
        shift
        inside_wsl "$root" "$@"
        return
    fi
    if [ "${1:-}" = --prune-inside-wsl ]; then
        shift
        prune_build_folders "$@"
        return
    fi
    # Typed in PowerShell or cmd, "bash" is WSL's, which has no MSYS2, no cmd.exe window of
    # this kind and /mnt/c where /c is meant: the script runs itself again in MSYS2's bash, in
    # the same folder, with the same arguments (`wsl` among them still builds in WSL).
    if [ -z "${MSYSTEM:-}" ] && grep -qi microsoft /proc/version 2>/dev/null; then
        local msys_bash=/mnt/c/msys64/usr/bin/bash.exe
        if [ ! -x "$msys_bash" ]; then
            echo "build_visible.sh needs MSYS2's bash (C:\\msys64); this is WSL's" >&2
            return 1
        fi
        exec "$msys_bash" -lc 'cd "$1" && shift && exec bash "$@"' build_visible \
            "$(wslpath -m "$PWD")" "$(wslpath -m "$script")" "$@"
    fi
    if [ "${1:-}" = close ]; then
        close_finished "$script"
        return
    fi
    # `prune`: the WSL build folders of checkouts and worktrees that are gone.
    # The names to keep are this repository's checkout and worktrees, by their
    # folders' names, as inside_wsl names their build folders.
    if [ "${1:-}" = prune ]; then
        local keep=()
        mapfile -t keep < <(git -C "$root" worktree list --porcelain | sed -n 's/^worktree //p' |
            while IFS= read -r path; do basename "$path"; done)
        [ "${#keep[@]}" -gt 0 ] || { echo "no worktree list from git: nothing pruned" >&2; return 1; }
        MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*' wsl.exe -d "${KATANA_WSL_DISTRO:-Ubuntu-24.04}" \
            --cd "$(cygpath -w "$root")" --exec bash tools/build_visible.sh --prune-inside-wsl "${keep[@]}"
        return
    fi
    # `wsl` on Claude's command line; KATANA_BUILD_HOST in the window it opens,
    # which is given the phase alone.
    if [ "${1:-}" = wsl ]; then
        host=wsl
        shift
    elif [ "${KATANA_BUILD_HOST:-}" = wsl ]; then
        host=wsl
    fi

    local directory=build/windows
    if [ "$host" = wsl ]; then
        directory=build/wsl # the window's log and status; the build itself is on WSL's disk
    fi
    build="$root/$directory"
    log="$build/visible_build.log"
    status="$build/visible_build.status"
    running="$build/visible_build.running"
    # The phase's arguments, NUL-separated: they reach the window through this
    # file, not through cmd.exe's command line, which would read a | in a ctest
    # pattern (-R "a|b") as a pipe and a & or ^ as its own.
    arguments="$build/visible_build.args"

    phase="${1:-build}"
    case "$phase" in
        build | release | all | cargo | test | update) ;;
        targets)
            if [ "$host" = wsl ]; then
                echo "targets runs on Windows, with rustup's toolchain: tools/build_visible.sh targets" >&2
                return 2
            fi
            ;;
        *)
            echo "usage: tools/build_visible.sh [wsl] [build | release | all | update | cargo [cargo test arguments...] | test [ctest arguments...]] | targets | close | prune" >&2
            return 2
            ;;
    esac
    [ $# -gt 0 ] && shift

    # ---- in Claude's shell: open the window and return -----------------------------------
    if [ "${KATANA_BUILD_WINDOW:-}" != "1" ]; then
        mkdir -p "$build"
        if [ -f "$running" ] && kill -0 "$(cat "$running" 2> /dev/null)" 2> /dev/null; then
            echo "refused: a run is still going in $build (pid $(cat "$running")); wait for $status" >&2
            return 1
        fi
        rm -f "$status" "$running"
        : > "$log"
        if [ $# -gt 0 ]; then
            printf '%s\0' "$@" > "$arguments"
        else
            : > "$arguments"
        fi
        local title
        title="Katana $phase - $(basename "$root")"
        if [ "$host" = wsl ]; then
            title="Katana WSL $phase - $(basename "$root")"
        fi
        # start gives the window a console of its own on the owner's desktop; the
        # environment, KATANA_BUILD_WINDOW with it, goes with it. Only the phase
        # and two paths with no cmd.exe metacharacters are on its command line.
        KATANA_BUILD_WINDOW=1 KATANA_BUILD_HOST="$host" cmd.exe //c start "$title" \
            "$(cygpath -w "$BASH")" --login "$(cygpath -w "$script")" "$phase" || return
        echo "window=\"$title\" log=$log status=$status"
        return 0
    fi

    # ---- in the window: run, show, log -----------------------------------------------------
    # The arguments the launcher wrote, in place of the command line's.
    local given=()
    if [ -s "$arguments" ]; then
        mapfile -d '' given < "$arguments"
    fi
    set -- "${given[@]}"

    cd "$root" || return 1
    echo $$ > "$running"
    # shellcheck disable=SC2064 # the path is fixed now, on purpose
    trap "rm -f '$running'" EXIT

    local started code
    started=$SECONDS
    if [ "$host" = wsl ]; then
        local distro="${KATANA_WSL_DISTRO:-Ubuntu-24.04}"
        echo "== Katana $phase in WSL ($distro), sources $root, $(date '+%Y-%m-%d %H:%M:%S')" | tee -a "$log"
        # The caps and switches reach the Linux side through WSLENV; the phase's
        # arguments on wsl.exe's command line, with MSYS's path conversion off so
        # that a Linux path or a ctest pattern arrives as it was written. --exec,
        # not --, because -- hands the line to a shell, which takes a pattern's
        # ( | $ as its own syntax. KATANA_ONLINE_TESTS=1 lets the cases that
        # reach real hosts run (docs/testing.md). CARGO_LOG, when set, is
        # cargo's own log: CARGO_LOG=cargo::core::compiler::fingerprint=info
        # says why each unit it compiles was not fresh.
        export WSLENV="KATANA_BUILD_JOBS/u:KATANA_TOOLCHAIN/u:KATANA_SHEET_PNG/p:KATANA_ONLINE_TESTS/u:CARGO_LOG/u${WSLENV:+:$WSLENV}"
        MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*' wsl.exe -d "$distro" --cd "$(cygpath -w "$root")" \
            --exec bash tools/build_visible.sh --inside-wsl "$phase" "$@" 2>&1 | tee -a "$log"
        code=${PIPESTATUS[0]}
    else
        # The toolchain asked for in front of UCRT64, which holds cargo, cmake and
        # ninja. MSYS hands a path-like variable to cmd.exe in Windows form, so it
        # arrives here as C:/msys64/clang64/bin, whose drive colon would split
        # PATH into "C" and a folder that does not exist; cygpath -u takes either
        # form.
        local toolchain=""
        if [ -n "${KATANA_TOOLCHAIN_BIN:-}" ]; then
            toolchain="$(cygpath -u "$KATANA_TOOLCHAIN_BIN")"
        fi
        export PATH="${toolchain:+$toolchain:}/c/msys64/ucrt64/bin:$PATH"
        echo "== Katana $phase in $root, $(date '+%Y-%m-%d %H:%M:%S')" | tee -a "$log"
        echo "== toolchain first on PATH: ${toolchain:-none, UCRT64}" | tee -a "$log"
        # cargo's own target folder in the checkout (target, git-ignored), and
        # the runner's preset folder, build/release; it is handed the programs' folder in
        # Windows form, which cmake.exe reads.
        steps "build/release" "$(cygpath -m "$root/target/release")" "$phase" "$@" 2>&1 |
            tee -a "$log"
        code=${PIPESTATUS[0]}
    fi
    echo "== finished: exit=$code after $((SECONDS - started)) s" | tee -a "$log"
    echo "exit=$code" > "$status"
    rm -f "$running"
    read -r -p "Press Enter to close this window. " _
    return "$code"
}

# The runner's build directory, the folder of the programs cargo built, the
# phase, then its arguments: cargo test's, or ctest's. KATANA_LINUX_BUILD (set
# by inside_wsl) makes it the Linux run: the runner's suite under an X server,
# where the window's tests draw through Vulkan as in the release job.
steps() {
    local runner="$1" programs="$2" phase="$3"
    shift 3
    case "$phase" in
        build | release | all | cargo) toolchain_check ;;
    esac
    if [ "$phase" = targets ]; then
        target_steps
        return
    fi
    # update: the toolchain brought up to date (MSYS2 whole, rustup; in WSL the
    # prefix's pinned set), then the build, then a program run once, so an
    # update whose DLLs do not fit each other is found now (docs/building.md,
    # "0xC0000139"), not by the owner.
    if [ "$phase" = update ]; then
        toolchain_update || return
        # The crates at two weeks old; files the network refuses wait for
        # tools/fetch_through_vm.ps1 (exit 3), and the build goes on with the
        # lock as it was.
        echo "== python tools/update_crates.py --apply"
        python tools/update_crates.py --apply
        case $? in
            0) ;;
            3) echo "== crates: run tools/fetch_through_vm.ps1 (UAC), then build again" ;;
            *) echo "== crates: the update failed; the build goes on with Cargo.lock as it is" ;;
        esac
        toolchain_check
        cargo_steps build || return
        echo "== $programs/katana_cli -c HELP: the programs start"
        "$programs/katana_cli" -c HELP > /dev/null || {
            echo "== the updated toolchain built a program that does not start" >&2
            return 1
        }
        return
    fi
    # build: clippy and the build alone (with the Windows stage), the run of
    # every development step; the tests wait for a release.
    if [ "$phase" = build ]; then
        cargo_steps build
        return
    fi
    if [ "$phase" = cargo ]; then
        # With arguments, only those tests: `cargo -p katana_window --test codes NAME`
        # (cargo test's own arguments, after --locked --release), shown in full.
        if [ $# -gt 0 ]; then
            echo "== cargo test --locked --release $*"
            RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-D warnings" cargo test \
                --locked --release "$@" -- --nocapture
            return
        fi
        cargo_steps build && cargo_steps test
        return
    fi
    if [ "$phase" = test ]; then
        runner_steps "$runner" "$programs" "$@"
        return
    fi
    # all (release): the build first, and nothing after a build that failed - a suite run
    # against the programs of an earlier build would answer for code that is not
    # the checkout's. Then both suites, the runner's after a failed cargo test as
    # well, so that one run gives both answers.
    cargo_steps build || return
    local tested=0
    cargo_steps test || tested=$?
    if ! runner_steps "$runner" "$programs" && [ "$tested" -eq 0 ]; then
        tested=1
    fi
    return "$tested"
}

# Before every build, whether the toolchain and the crates are the newest they
# can be: the owner's standing instruction (2026-12-09), "always check all
# packages and toolchains up to date before building". It reports and changes
# nothing - `update` applies - and a check that cannot reach the network says
# so and lets the build go on, since a build offline is still a build.
# REJECTED: updating on every build, which would move MSYS2 under a feature
# half done and has once shipped a pair of DLLs that did not fit
# (docs/building.md, "0xC0000139"); a separate `update`, built and started
# straight after, keeps an update and its consequences in one run.
toolchain_check() {
    echo "== toolchain check (tools/build_visible.sh update applies what is out of date)"
    if [ -n "${KATANA_LINUX_BUILD:-}" ]; then
        python3 tools/setup_linux_toolchain.py --check --prefix "$KATANA_TOOLCHAIN" 2>&1 ||
            echo "== WSL toolchain: out of date: bash tools/build_visible.sh wsl update"
        crates_check
        return 0
    fi
    # The two network reads side by side (about 40 s one after the other), each
    # given TOOLCHAIN_CHECK_SECONDS. Polled rather than `wait`ed for: after the
    # MSYS2 runtime update of 2026-12-14 a bare `wait` here never returned,
    # every job it waited for long gone, and the build sat at this line twice.
    # A read that does not answer in time is said and stopped; the build goes on.
    local msys crates msys_pid crates_pid waited=0
    msys="$(mktemp)"
    crates="$(mktemp)"
    msys2_check > "$msys" 2>&1 &
    msys_pid=$!
    crates_check > "$crates" 2>&1 &
    crates_pid=$!
    while { kill -0 "$msys_pid" 2> /dev/null || kill -0 "$crates_pid" 2> /dev/null; } &&
        [ "$waited" -lt "$TOOLCHAIN_CHECK_SECONDS" ]; do
        sleep 1
        waited=$((waited + 1))
    done
    for job in "$msys_pid" "$crates_pid"; do
        if kill -0 "$job" 2> /dev/null; then
            kill "$job" 2> /dev/null
            echo "== toolchain check: a read did not answer in ${TOOLCHAIN_CHECK_SECONDS} s: stopped, not checked"
        fi
    done
    cat "$msys"
    rustup_check
    cat "$crates"
    rm -f "$msys" "$crates"
    return 0
}

# How long the toolchain check waits for its network reads: four times the
# 40 s the two take one after the other.
TOOLCHAIN_CHECK_SECONDS=180

# The MSYS2 packages Katana builds with (docs/building.md, "The packages"; the
# release job's pacboy line): listed by name when a newer build exists. The
# rest of MSYS2 is counted, since it is updated whole.
KATANA_MSYS2_PACKAGES="rust gcc cmake ninja python gdal pdal proj sqlite3 curl nsis"

# MSYS2's packages against its mirrors, read into a database of its own so that
# the system's stays as it is: a lone `pacman -Sy` followed by one install
# would mix builds (docs/building.md, "The packages").
msys2_check() {
    if ! command -v pacman > /dev/null; then
        echo "== MSYS2: no pacman on PATH: not checked"
        return 0
    fi
    local db outdated
    db="$(mktemp -d)"
    mkdir -p "$db/local"
    if ! pacman -Sy --dbpath "$db" --logfile /dev/null > /dev/null 2>&1; then
        echo "== MSYS2: its mirrors could not be read: not checked (a block by the network's filter: the Hyper-V VM, docs/building.md)"
        rm -rf "$db"
        return 0
    fi
    outdated="$(LC_ALL=C join <(pacman -Q | LC_ALL=C sort -k1,1) \
        <(pacman -Sl --dbpath "$db" | awk '{ print $2, $3 }' | LC_ALL=C sort -k1,1) |
        while read -r name have newest; do
            if [ "$have" != "$newest" ] && [ "$(vercmp "$have" "$newest")" -lt 0 ]; then
                echo "$name $have -> $newest"
            fi
        done)"
    rm -rf "$db"
    if [ -z "$outdated" ]; then
        echo "== MSYS2: every package is the newest build"
        return 0
    fi
    local pattern="^mingw-w64-ucrt-x86_64-($(tr ' ' '|' <<< "$KATANA_MSYS2_PACKAGES")) "
    echo "== MSYS2: $(wc -l <<< "$outdated") package(s) have a newer build; Katana's own:"
    grep -E "$pattern" <<< "$outdated" | sed 's/^mingw-w64-ucrt-x86_64-/     /'
    grep -qE '^(msys2-runtime|pacman) ' <<< "$outdated" &&
        echo "     and MSYS2's own runtime: the update closes this window once; run it again"
    # cargo keys every compiled crate on the rustc that built it (Rust has no
    # stable binary format between versions), so a new compiler rebuilds every
    # crate once; an unchanged crate is never rebuilt otherwise.
    grep -qE '^mingw-w64-ucrt-x86_64-rust ' <<< "$outdated" &&
        echo "     a newer rust: the first build after the update compiles every crate once, then only what changed"
    return 0
}

# rustup's toolchain, which only the `targets` phase uses; absent is fine.
rustup_check() {
    local rustup
    for rustup in "$HOME/.cargo/bin/rustup" "$(cygpath -u "${USERPROFILE:-}" 2> /dev/null)/.cargo/bin/rustup"; do
        if [ -x "$rustup" ] || [ -x "$rustup.exe" ]; then
            echo "== rustup: $("$rustup" check 2>&1 | tr '\n' ';')"
            return 0
        fi
    done
}

# The crates: what `cargo update` would take, without taking it. A newer crate
# is adopted only at two weeks old, with the owner's knowledge, and its notice
# (section 3 of CLAUDE.md), so this lists and never writes Cargo.lock.
crates_check() {
    local results
    if ! results="$(timeout 180 cargo update --dry-run --manifest-path Cargo.toml 2>&1)"; then
        echo "== crates: the registry could not be read: not checked (a block by the network's filter: the Hyper-V VM, docs/building.md)"
        return 0
    fi
    local newer
    newer="$(grep -E '^\s*(Updating|Upgrading|Downgrading|Adding|Removing) ' <<< "$results" | grep -v ' index$')"
    if [ -z "$newer" ]; then
        echo "== crates: every one is the newest its requirement allows"
    else
        # The count, and by name only those with a newer major release, which
        # take a change to a Cargo.toml and the owner's word.
        echo "== crates: $(grep -c '^\s*Updating ' <<< "$newer") newer within their requirements" \
            "(update takes those 14 days old: tools/update_crates.py)"
        grep 'available:' <<< "$newer" | sed 's/^ */     /'
    fi
    grep -E 'unchanged dependencies behind latest' <<< "$results" | sed 's/^/     /'
    return 0
}

# `update`: on Windows MSYS2 whole (`pacman -Syu`, never one package alone)
# and rustup's toolchain if there is one; in WSL the prefix's pinned set,
# installed again when its pins changed. The crates are not updated here.
toolchain_update() {
    if [ -n "${KATANA_LINUX_BUILD:-}" ]; then
        echo "== python3 tools/setup_linux_toolchain.py --prefix $KATANA_TOOLCHAIN"
        python3 tools/setup_linux_toolchain.py --prefix "$KATANA_TOOLCHAIN"
        return
    fi
    # An update of MSYS2's own runtime closes every MSYS2 process, this window
    # with it; the status file is then never written: run update again, which
    # finishes the rest.
    echo "== pacman -Syu --noconfirm"
    pacman -Syu --noconfirm || return
    local rustup
    for rustup in "$HOME/.cargo/bin/rustup" "$(cygpath -u "${USERPROFILE:-}" 2> /dev/null)/.cargo/bin/rustup"; do
        if [ -x "$rustup" ] || [ -x "$rustup.exe" ]; then
            # Only `targets` uses rustup, so a rustup that cannot update (its
            # download refused with 403 on 2026-12-09) is said, not fatal.
            echo "== rustup update"
            "$rustup" update || echo "== rustup could not update (a 403 is the network's filter: fetch through the Hyper-V VM, docs/building.md); only the targets phase uses it"
            break
        fi
    done
}

# The release builds five targets (.github/workflows/release.yml); this machine runs two of
# them, Windows x86-64 here and Linux x86-64 in WSL. The other three - Windows and Linux on
# ARM64, and macOS on ARM64 - are compiled here, not run: Clippy with warnings as errors, every
# target of every crate that needs no native library of the target's, so the ARM-only SIMD
# kernels and the macOS-only code meet a compiler before a release run does (the owner's
# request of 2026-11-25: "github workflow is slow try to build here first for all targets").
# Left out, with what reaches them: katana_gis and katana_pointcloud compile their GDAL and
# PDAL shims with the target's C++ compiler against its libraries, which this machine has not
# got, so they, and every crate that depends on them, wait for the release run. rustup's
# toolchain, not UCRT64's, since only rustup gives a Rust the other targets' standard
# libraries (`rustup target add` each of TARGETS); its own target folder, so the two
# toolchains never rebuild each other's work.
TARGETS=(aarch64-pc-windows-gnullvm aarch64-unknown-linux-gnu aarch64-apple-darwin)
target_steps() {
    local cargo="${KATANA_TARGETS_CARGO:-$HOME/.cargo/bin/cargo}" packages=() code=0
    # The crates that need no shim, by their manifests: a crate is out when it, or anything it
    # depends on (tests' dependencies included, as --all-targets compiles the tests), is one of
    # the two crates with a shim. Read each time, so a crate added is checked with no list to keep.
    # Python on Windows ends its lines with CR LF, and "-p<CR>" is not -p: the CRs go.
    mapfile -t packages < <(python -I - << 'EOF' | tr -d '\r'
import glob, tomllib
crates = {}
for path in glob.glob('crates/*/Cargo.toml'):
    manifest = tomllib.load(open(path, 'rb'))
    crates[manifest['package']['name']] = {
        name for section in ('dependencies', 'dev-dependencies', 'build-dependencies')
        for name in manifest.get(section, {})}
def native(crate, seen=()):
    if crate in ('katana_gis', 'katana_pointcloud'):
        return True
    return any(native(other, seen + (crate,)) for other in crates.get(crate, ())
               if other in crates and other not in seen)
for crate in sorted(crates):
    if not native(crate):
        print('-p')
        print(crate)
EOF
    )
    if [ "${#packages[@]}" -eq 0 ]; then
        echo "== no crate to check: could not read the manifests" >&2
        return 1
    fi
    # rustup's proxies first on PATH: cargo runs the rustc, cargo-clippy and clippy-driver it
    # finds there, and UCRT64's, which the window puts first, have no other target's std.
    export PATH="$(dirname "$cargo"):$PATH"
    echo "== cargo: $cargo, $("$cargo" --version), $(rustc --version)"
    echo "== crates: $(printf '%s ' "${packages[@]}" | sed 's/-p //g')"
    export CLIPPY_CONF_DIR="$PWD"
    local target
    for target in "${TARGETS[@]}"; do
        echo "== cargo clippy --locked --target $target --all-targets -- -D warnings"
        "$cargo" clippy --manifest-path Cargo.toml --locked --target "$target" \
            --target-dir target/targets "${packages[@]}" --all-targets -- -D warnings || code=1
    done
    return "$code"
}

# The test runner (the root CMakeLists.txt; docs/building.md): configured with
# its preset - linux-release in WSL, release on Windows - and the folder of the
# programs it runs, then the whole of its suite, or the ctest arguments given.
# The configure compiles nothing and takes seconds, so it runs every time: the
# tests it registers follow the checkout.
runner_steps() {
    local runner="$1" programs="$2" preset=release
    shift 2
    if [ -n "${KATANA_LINUX_BUILD:-}" ]; then
        preset=linux-release
    fi
    local configure=(cmake --preset "$preset" -B "$runner" "-DKATANA_PROGRAMS=$programs")
    echo "== runner: ${configure[*]}"
    "${configure[@]}" || return
    local display=()
    if [ -n "${KATANA_LINUX_BUILD:-}" ]; then
        display=(xvfb-run -a)
    fi
    echo "== test: ${display[*]} ctest --test-dir $runner --parallel 14 --output-on-failure $*"
    "${display[@]}" ctest --test-dir "$runner" --parallel 14 --output-on-failure "$@"
}

# `cargo clippy` with the clippy beside the cargo on PATH. cargo looks for a
# subcommand in its home's bin (%USERPROFILE%\.cargo\bin) before PATH, so on
# a machine with rustup installed there `cargo clippy` ran rustup's proxy -
# another toolchain's clippy than the build's, or, with no rustup toolchain
# installed, nothing ("rustup could not choose a version of cargo-clippy",
# 2026-12-07). Run directly, cargo-clippy drives the cargo on PATH with the
# clippy-driver beside itself.
cargo_clippy() {
    local beside
    beside="$(dirname "$(command -v cargo)")/cargo-clippy"
    if [ -x "$beside" ]; then
        "$beside" clippy "$@"
    else
        cargo clippy "$@"
    fi
}

# The Rust workspace: `build` is clippy and the build with warnings as errors,
# `test` is cargo test with the counts of every test binary summed. Every cargo
# here is given the same flags - RUSTFLAGS as the caller set it, then -D
# warnings - or each step would rebuild what the one before it built. Every
# cargo is --locked: the committed Cargo.lock is what is built, so a
# build never takes a newer crate on its own (docs/rust.md, "Third-party
# libraries": a crate is at least two weeks old, and listed in the notices).
cargo_steps() {
    local step="$1" manifest=Cargo.toml
    local flags="${RUSTFLAGS:+$RUSTFLAGS }-D warnings"
    local jobs=()
    if [ -n "${KATANA_BUILD_JOBS:-}" ]; then
        jobs=(--jobs "$KATANA_BUILD_JOBS")
    fi
    if [ "$step" = build ]; then
        export CLIPPY_CONF_DIR="$PWD"
        echo "== cargo: $(command -v cargo), $(cargo --version), $(rustc --version)"
        echo "== cargo clippy --locked --workspace --all-targets --release --keep-going ${jobs[*]} -- -D warnings"
        RUSTFLAGS="$flags" cargo_clippy --manifest-path "$manifest" --locked --workspace --all-targets \
            --release --keep-going "${jobs[@]}" -- -D warnings || return
        rust_float_guard "$flags" || return
        echo "== cargo build --locked --workspace --release ${jobs[*]}"
        RUSTFLAGS="$flags" cargo build --manifest-path "$manifest" --locked --workspace --release "${jobs[@]}" ||
            return
        # On Windows the programs import UCRT64's DLLs, which are on no PATH a
        # program started from Explorer has, so a build is not done until its
        # runtime is beside it: the owner's standing instruction, restated on
        # 2026-11-25 after a build whose katana.exe would not start. The suite
        # then runs the programs with the DLLs the owner's copy has.
        if [ -z "${KATANA_LINUX_BUILD:-}" ]; then
            echo "== bash tools/stage_windows.sh --beside"
            bash tools/stage_windows.sh --beside
        fi
        return
    fi
    # --no-fail-fast: a failing test binary must not hide the binaries after
    # it, or the counts summed below would read as the whole suite's.
    echo "== cargo test --locked --workspace --release --no-fail-fast ${jobs[*]}"
    local results code
    results="$(mktemp)"
    RUSTFLAGS="$flags" cargo test --manifest-path "$manifest" --locked --workspace --release --no-fail-fast \
        "${jobs[@]}" 2>&1 | tee "$results"
    code=${PIPESTATUS[0]}
    awk '/^test result:/ { for (i = 1; i < NF; i++) { if ($(i + 1) ~ /^passed;/) p += $i
                                                      if ($(i + 1) ~ /^failed;/) f += $i
                                                      if ($(i + 1) ~ /^ignored;/) s += $i } }
         END { printf "== cargo test: %d passed, %d failed, %d ignored\n", p, f, s }' "$results"
    rm -f "$results"
    return "$code"
}

# The float-to-text guard. A real becomes text through katana_core's number
# formatters, never through to_string, whose text is not the shortest
# round-trip text the replies are held to; clippy.toml forbids the call
# (disallowed-methods, KATANA_REAL_FORMATTER_REQUIRED). This proves the lint
# still fires, on a crate whose one function makes the forbidden call
# (tests/rust_check_fixtures/float_to_string): a lint that stopped firing would
# pass every build and find nothing.
rust_float_guard() {
    local flags="$1" results code
    results="$(mktemp)"
    echo "== Rust float-to-text canary: the forbidden call must be diagnosed"
    RUSTFLAGS="$flags" cargo_clippy \
        --manifest-path tests/rust_check_fixtures/float_to_string/Cargo.toml \
        --target-dir "${CARGO_TARGET_DIR:-target}/float-format-canary" \
        --release -- -D warnings 2>&1 | tee "$results"
    code=${PIPESTATUS[0]}
    if [ "$code" -eq 0 ] || ! grep -q 'KATANA_REAL_FORMATTER_REQUIRED' "$results"; then
        rm -f "$results"
        echo "Rust float-to-text guard failed: the forbidden call was not diagnosed" >&2
        return 1
    fi
    rm -f "$results"
    echo "== Rust float-to-text guard: forbidden call rejected"
}

# In WSL, from a window's wsl.exe: the toolchain prefix's build tools first on
# PATH (only those: its bin/ also holds a python3 that would shadow the
# system's), cargo linking with the prefix's GCC and sysroot, and both the
# cargo target and the runner on WSL's own disk; then steps() as on Windows.
inside_wsl() {
    local root="$1" phase="$2"
    shift 2
    local prefix="${KATANA_TOOLCHAIN:-/opt/katana-toolchain}"
    if [ ! -x "$prefix/bin-tools/cargo" ] || [ ! -x "$prefix/bin-tools/cmake" ]; then
        echo "no toolchain at $prefix/bin-tools: install it with tools/setup_linux_toolchain.py" \
            "and link its build tools there (docs/rust.md, \"WSL\")" >&2
        return 1
    fi
    export KATANA_TOOLCHAIN="$prefix" KATANA_LINUX_BUILD=1
    # A Linux PATH of its own. WSL appends the Windows one (/mnt/c/...), and a
    # program that searches PATH would find MSYS2's Windows tools through
    # /mnt/c/msys64: on 2026-11-05 a CMake configure took MSYS2's Windows CURL
    # package that way.
    export PATH="$prefix/bin-tools:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"
    local machine home
    machine="$(uname -m)"
    export "CARGO_TARGET_${machine^^}_UNKNOWN_LINUX_GNU_LINKER=$prefix/bin/$machine-conda-linux-gnu-gcc"
    # A program finds the prefix's libraries without LD_LIBRARY_PATH.
    export RUSTFLAGS="-C link-arg=-Wl,-rpath,$prefix/lib"
    home="$HOME/katana-build/$(basename "$root")"
    export CARGO_TARGET_DIR="$home/cargo"
    mkdir -p "$home"
    cd "$root" || return 1
    echo "== WSL: $(. /etc/os-release && echo "$PRETTY_NAME"), toolchain $prefix, builds in $home"
    seed_from_main_checkout "$root" "$CARGO_TARGET_DIR"
    steps "$home/tests" "$CARGO_TARGET_DIR/release" "$phase" "$@"
}

# A worktree's first WSL build starts from a copy of its main checkout's cargo
# folder. Each checkout builds in a folder of its own, so a new worktree once
# compiled every third-party crate again - the same crates, the same versions
# and features, several minutes of every core - before it compiled a line of
# Katana. Copied with its timestamps, the folder's third-party crates are fresh
# to cargo (their fingerprints name the registry's sources and the target's
# relative paths, not the worktree), and only the workspace's own crates, whose
# sources are elsewhere, are compiled. Skipped, building from nothing as
# before, when the worktree has a folder already, when the main checkout has
# none, and while a run is going there (a cargo writing it would be copied half
# written; the main checkout's build/wsl/visible_build.running says one is).
# The copy goes to a side name first, so an interrupted one is never taken for
# a build. REJECTED: one cargo folder shared by every checkout, whose lock
# would queue the agents' builds one behind another; sccache, a cache of every
# compile, a tool more to install and keep in step with the compiler for what
# one copy does.
seed_from_main_checkout() {
    local root="$1" target="$2" gitdir main seed
    [ -d "$target" ] && return 0
    # A worktree's .git is a file naming the repository: gitdir: D:/.../<main>/.git/worktrees/<name>.
    [ -f "$root/.git" ] || return 0
    gitdir="$(sed -n 's/^gitdir: //p' "$root/.git" | tr -d '\r')"
    main="${gitdir%%/.git/worktrees/*}"
    [ -n "$main" ] && [ "$main" != "$gitdir" ] || return 0
    seed="$HOME/katana-build/$(basename "$main")/cargo"
    [ -d "$seed" ] || return 0
    if [ -e "$(wslpath -u "$main")/build/wsl/visible_build.running" ]; then
        echo "== not seeded from $seed: a run is going in $(basename "$main"); every crate is compiled"
        return 0
    fi
    echo "== seeding $target from $seed: the third-party crates, compiled once, are not compiled again"
    rm -rf "$target.seeding"
    cp -a --reflink=auto "$seed" "$target.seeding" && mv "$target.seeding" "$target"
}

# Deletes the WSL build folders (~/katana-build/<name>) of checkouts and
# worktrees that no longer exist: each is a full cargo folder of about 3 GB, and
# removing a worktree (CLAUDE.md, section 8) left its folder behind. `names`
# are the folders to keep, this checkout's and its worktrees', given from the
# Windows side, where git is.
prune_build_folders() {
    local folder name keep wanted kept=0 removed=0
    for folder in "$HOME"/katana-build/*/; do
        [ -d "$folder" ] || continue
        name="$(basename "$folder")"
        keep=0
        for wanted in "$@"; do
            [ "$name" = "$wanted" ] && keep=1
        done
        if [ "$keep" = 1 ]; then
            kept=$((kept + 1))
            continue
        fi
        echo "removing $folder ($(du -sh "$folder" 2> /dev/null | cut -f1)): no checkout or worktree of that name"
        rm -rf "$folder"
        removed=$((removed + 1))
    done
    echo "pruned $removed build folder(s); kept $kept"
}

# Closes the windows of this script - this checkout's, by its full path - whose
# run has ended. A window is the bash that `start` gave a console (its parent
# is no window bash), with the script's own bash below it; at its last prompt
# nothing runs under either but those two and the console host, while a
# running one has cargo, cmake or wsl.exe somewhere below it. Counting only the
# window's direct children took that second bash for a run, and no finished
# window was ever closed (2026-11-16).
close_finished() {
    local script
    script="$(cygpath -w "$1")"
    powershell.exe -NoProfile -Command "
        \$script = '$script'
        \$all = Get-CimInstance Win32_Process
        \$windows = @(\$all | Where-Object { \$_.Name -eq 'bash.exe' -and \$_.CommandLine -and \$_.CommandLine.Contains(\$script) })
        \$closed = 0
        foreach (\$w in \$windows) {
            if (\$windows.ProcessId -contains \$w.ParentProcessId) { continue }
            \$below = @(\$w.ProcessId); \$busy = @()
            while (\$below.Count -gt 0) {
                \$kids = @(\$all | Where-Object { \$below -contains \$_.ParentProcessId })
                \$busy += @(\$kids | Where-Object { \$_.Name -ne 'conhost.exe' -and \$_.Name -ne 'bash.exe' })
                \$below = @(\$kids | ForEach-Object { \$_.ProcessId })
            }
            if (\$busy.Count -eq 0) { Stop-Process -Id \$w.ProcessId -Force; \$closed++ }
        }
        \"closed \$closed finished window(s); \$(@(\$windows | Where-Object { \$windows.ProcessId -notcontains \$_.ParentProcessId }).Count - \$closed) still running\"
    "
}

# One line, so bash has read the exit before main runs.
main "$@"; exit
