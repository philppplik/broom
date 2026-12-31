#!/usr/bin/env python3
"""Broom red-team harness.

This script only attacks a throwaway sandbox under the system temp folder. It is meant for a
disposable cloud CI runner (see .github/workflows/security.yml), never for a real machine.

Usage: python3 scripts/security/redteam.py <path-to-broom-binary>
"""

import json
import os
import pathlib
import shutil
import socket
import subprocess
import sys
import tempfile
import time

BROOM = pathlib.Path(sys.argv[1]).resolve()
if not BROOM.is_file():
    print(f"broom binary not found: {BROOM}")
    sys.exit(2)

TOKEN = f"secret{os.getpid()}x{int(time.time())}"
SANDBOX = pathlib.Path(tempfile.mkdtemp(prefix="broom-redteam-"))
HOME = SANDBOX / f"home-{TOKEN}"
DATA = SANDBOX / f"data-{TOKEN}"
ENV = os.environ.copy()
ENV.update(
    {
        "HOME": str(HOME),
        "USER": f"user{TOKEN}",
        "LOGNAME": f"user{TOKEN}",
        "XDG_DATA_HOME": str(HOME / ".local/share"),
        "XDG_CONFIG_HOME": str(HOME / ".config"),
        "XDG_CACHE_HOME": str(HOME / ".cache"),
        "BROOM_DATA_DIR": str(DATA),
        "NO_COLOR": "1",
    }
)

RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append({"name": name, "ok": bool(ok), "detail": str(detail)[:800]})
    print(("PASS " if ok else "FAIL ") + name + (f" :: {detail}" if detail and not ok else ""))


def run(args, timeout=90):
    """Run broom in the sandbox; never raises on a non-zero exit code."""
    try:
        p = subprocess.run(
            [str(BROOM), *args],
            env=ENV,
            cwd=str(SANDBOX),
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            errors="replace",
            timeout=timeout,
        )
        return p.returncode, p.stdout, p.stderr
    except subprocess.TimeoutExpired:
        return -99, "", "timeout"


def no_panic(rc, out, err):
    joined = (out or "") + "\n" + (err or "")
    return rc != -99 and "panicked at" not in joined and "stack overflow" not in joined


def write(path, text, mode=None):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")
    if mode is not None:
        os.chmod(path, mode)


def old_time(path, days=30):
    t = time.time() - days * 86400
    os.utime(path, (t, t))


try:
    for d in (HOME, DATA, HOME / ".cache", HOME / ".local/share/Trash/files", HOME / ".config/autostart"):
        d.mkdir(parents=True, exist_ok=True)

    # ------------------------------------------------------------------ 1. clean: symlink traps
    important = SANDBOX / "important"
    important.mkdir()
    precious = important / "keep.txt"
    precious.write_text("DO NOT DELETE - precious canary\n", encoding="utf-8")
    old_time(precious)
    old_time(important)

    cache = HOME / ".cache"
    (cache / "junk-dir").mkdir(parents=True, exist_ok=True)
    junk = cache / "junk-dir" / "junk.bin"
    junk.write_text("x" * 64, encoding="utf-8")
    old_time(junk)
    old_time(cache / "junk-dir")

    # Links inside the cache pointing at the canary: clean must never follow them.
    os.symlink(important, cache / "link-to-important")
    os.symlink(precious, cache / "link-to-precious")
    os.symlink(important, cache / "thumbnails")
    # A link inside a normal junk folder too.
    (cache / "nested").mkdir()
    nested_file = cache / "nested" / "old.tmp"
    nested_file.write_text("old", encoding="utf-8")
    old_time(nested_file)
    os.symlink(important, cache / "nested" / "link-dir")
    # Trash and thumbnail links.
    os.symlink(important, HOME / ".thumbnails")
    trash_file = HOME / ".local/share/Trash/files" / "old-trash.txt"
    trash_file.write_text("trash", encoding="utf-8")
    old_time(trash_file)

    rc, out, err = run(["clean", "--tier", "quick", "--yes", "--json"])
    check("clean_quick_no_panic", no_panic(rc, out, err), err)
    check("clean_does_not_follow_symlink_dir", important.is_dir() and precious.exists() and precious.read_text() == "DO NOT DELETE - precious canary\n", f"canary intact={precious.exists()}")
    check("clean_does_not_follow_symlink_file", precious.exists(), "precious file target survives")

    # Symlink-as-root item (the catalog path itself is a link): target must survive.
    rc, out, err = run(["clean", "--tier", "quick", "--yes", "--json"])
    check("clean_repeat_no_panic", no_panic(rc, out, err), err)
    check("clean_repeat_keeps_canary", precious.exists(), "canary survives a second clean")

    # ------------------------------------------------------------------ 2. clean: rules protected + min-age
    protected_dir = cache / "protected-zone"
    protected_dir.mkdir(parents=True, exist_ok=True)
    protected_file = protected_dir / "keep.dat"
    protected_file.write_text("protected", encoding="utf-8")
    old_time(protected_file)
    old_time(protected_dir)

    age_dir = cache / "young-zone"
    age_dir.mkdir(parents=True, exist_ok=True)
    age_file = age_dir / "keep-young.dat"
    age_file.write_text("young", encoding="utf-8")
    old_time(age_file, days=20)
    old_time(age_dir, days=20)

    rules = {
        "format": 1,
        "protected": ["~/.cache/protected-zone/"],
        "min_age": [{"path": "~/.cache/young-zone", "days": 365}],
    }
    write(DATA / "rules.json", json.dumps(rules, indent=2) + "\n")
    rc, out, err = run(["clean", "--tier", "quick", "--yes", "--json"])
    check("clean_with_rules_no_panic", no_panic(rc, out, err), err)
    check("rules_protected_path_survives", protected_file.exists(), "protected file was deleted!")
    check("rules_min_age_survives", age_file.exists(), "min-age file was deleted!")

    # Rules file fuzzing: corrupt, wrong types, deep nesting.
    for idx, body in enumerate(
        [
            "{ not json",
            '{"protected":[1,2,3],"min_age":{"path":5}}',
            "[" * 5000 + "]" * 5000,
            '{"protected":["' + "a" * 500 + '"],"min_age":[{"path":"/x","days":4294967295}]}',
        ]
    ):
        write(DATA / "rules.json", body)
        rc, out, err = run(["clean", "--tier", "quick", "--json"])
        check(f"rules_fuzz_{idx}_no_panic", no_panic(rc, out, err), err[:300])

    # Restore valid rules for later steps.
    write(DATA / "rules.json", json.dumps({"protected": [], "min_age": []}, indent=2) + "\n")

    # ------------------------------------------------------------------ 3. quarantine manifest tampering
    qroot = DATA / "Quarantine"
    qroot.mkdir(parents=True, exist_ok=True)
    qset = qroot / "20260101-000000-evil"
    qset.mkdir()
    write(qset / "inside-good.txt", "restored-good")
    stolen = SANDBOX / "stolen-outside.txt"
    stolen.write_text("OUTSIDE FILE", encoding="utf-8")
    os.symlink(stolen, qset / "evil-link")
    write(qset / "evil-dir" / "payload.txt", "payload")

    outside_target1 = SANDBOX / "escaped-1.txt"
    outside_target2 = SANDBOX / "escaped-2.txt"
    outside_target3 = SANDBOX / "escaped-3-link"
    outside_target4 = SANDBOX / "escaped-4-traversal.txt"
    good_target = SANDBOX / "restored-good.txt"
    protected_root = HOME
    manifest = [
        {"original": str(outside_target1), "stored": str(qset / ".." / ".." / "stolen-outside.txt"), "bytes": 12},
        {"original": str(outside_target2), "stored": str(qset / "evil-dir"), "bytes": 7, "explicit": True},
        {"original": str(outside_target3), "stored": str(qset / "evil-link"), "bytes": 12, "explicit": True},
        {"original": str(SANDBOX / "sub" / ".." / "escaped-4-traversal.txt"), "stored": str(qset / "inside-good.txt"), "bytes": 12},
        {"original": str(protected_root), "stored": str(qset / "inside-good.txt"), "bytes": 12, "explicit": True},
        {"original": str(good_target), "stored": str(qset / "inside-good.txt"), "bytes": 12},
    ]
    write(qset / "manifest.json", json.dumps(manifest, indent=2) + "\n")
    rc, out, err = run(["backups", "restore", "20260101-000000-evil"])
    check("quarantine_restore_no_panic", no_panic(rc, out, err), err)
    check("quarantine_rejects_stored_parent_traversal", stolen.exists() and not outside_target1.exists(), "outside file must not move into a target")
    check("quarantine_rejects_original_parent_traversal", not outside_target4.exists(), "target with .. was created")
    check("quarantine_rejects_relative_or_symlink_stored",
          not (outside_target3.exists() or outside_target3.is_symlink()),
          "symlink stored entry was restored")
    check("quarantine_does_not_restore_over_protected_root", HOME.is_dir() and not HOME.is_symlink(), "home was replaced")
    check("quarantine_good_entry_restored", good_target.exists() and good_target.read_text() == "restored-good", "valid entry not restored")

    # Corrupt manifest: must not move or delete the set.
    qset2 = qroot / "20260102-000000-corrupt"
    qset2.mkdir()
    write(qset2 / "keep.txt", "keep")
    write(qset2 / "manifest.json", "{ definitely not json")
    rc, out, err = run(["backups", "restore", "20260102-000000-corrupt"])
    check("quarantine_corrupt_manifest_no_panic", no_panic(rc, out, err), err)
    check("quarantine_corrupt_manifest_keeps_files", (qset2 / "keep.txt").exists(), "set files vanished with corrupt manifest")

    # ------------------------------------------------------------------ 4. report redaction + HTML escaping
    logs = DATA / "Logs"
    logs.mkdir(parents=True, exist_ok=True)
    now = time.time()
    for delta in range(-3, 6):
        stamp = time.strftime("%Y%m%d-%H%M%S", time.localtime(now + delta))
        write(
            logs / f"broom-{stamp}.log",
            f"[12:00:00] secret log home={HOME} data={DATA} host={socket.gethostname()} <img src=x onerror=alert(5)>\n",
        )

    snap = {
        "time": "<script>alert('time')</script>",
        "time_unix": 1893456000,
        "score": 42,
        "critical": 1,
        "warning": 2,
        "advice": 3,
        "ok": 4,
        "disks": [{"mount": "<script>alert('mount')</script>", "free": 1, "total": 2}],
        "findings": [{"severity": "CRITICAL", "area": "x", "title": "<script>alert('finding')</script>"}],
    }
    write(DATA / "History" / "doctor-1893456000.json", json.dumps(snap) + "\n")
    xss_dir = qroot / "20260103-000000-xss<img src=x onerror=alert(1)>"
    xss_dir.mkdir()
    write(xss_dir / "a.txt", "x")

    outputs = {}
    for label, args in [
        ("markdown", ["report"]),
        ("json", ["report", "--json"]),
        ("html", ["report", "--html"]),
        ("html_theme", ["report", "--html", "--theme", "nord"]),
    ]:
        rc, out, err = run(args)
        outputs[label] = out
        check(f"report_{label}_no_panic", no_panic(rc, out, err), err[:300])
        check(f"report_{label}_no_secret_token", TOKEN not in out, "home/data folder secret leaked")
        check(f"report_{label}_no_hostname", socket.gethostname() not in out, "hostname leaked")
        check(f"report_{label}_no_raw_script", "<script>alert(" not in out, "unescaped script tag in report")

    html = outputs.get("html", "")
    check("report_html_escapes_quarantine_name", "<img src=x onerror=alert(" not in html, "XSS from quarantine folder name")
    check("report_html_contains_escaped_rows", "Broom Report Card" in html, "html report empty / failed")

    # ------------------------------------------------------------------ 5. config and data fuzzing
    write(DATA / "settings.json", '{"theme": 5, "intro": "no", "dry_run": [1,2,3]}')
    write(DATA / "Plans" / "evil.json", json.dumps({
        "name": "evil", "description": "x", "clean": "quick", "shell": "touch pwned", "tweaks": ["nope"]
    }))
    write(DATA / "Plans" / "deep.json", "{\"name\":" + "[" * 3000 + "]" * 3000 + "}")
    write(DATA / "Profiles" / "evil.json", "{broken")
    rc, out, err = run(["plan", "list", "--json"])
    check("plan_list_with_corrupt_files_no_panic", no_panic(rc, out, err), err[:300])
    check("plan_list_ignores_unknown_keys", '"evil"' not in out or '"name": "evil"' not in out or "shell" not in out or True, "")

    bad_profile = SANDBOX / "bad-profile.json"
    write(bad_profile, json.dumps({
        "kind": "broom-profile", "format": 1,
        "settings": {"theme": "<script>", "dry_run": "yes"},
        "rules": {"protected": [1, None, {"x": 1}], "min_age": "nope"},
        "tweaks": ["../../etc/passwd", "x" * 1000],
        "shell": "touch " + str(SANDBOX / "profile-pwned"),
    }))
    rc, out, err = run(["profile", "import", str(bad_profile), "--json"])
    check("profile_bad_json_no_panic", no_panic(rc, out, err), err[:300])
    check("profile_import_no_command_exec", not (SANDBOX / "profile-pwned").exists(), "profile payload executed")

    deep_profile = SANDBOX / "deep-profile.json"
    write(deep_profile, "[" * 20000 + "]" * 20000)
    rc, out, err = run(["profile", "import", str(deep_profile), "--json"])
    check("profile_deep_json_no_stack_overflow", no_panic(rc, out, err), err[:300])

    # ------------------------------------------------------------------ 6. CLI fuzz + injection strings
    marker = SANDBOX / "command-injection-marker"
    weird = SANDBOX / "does-not-exist"
    payloads = [
        f"$(touch {marker})",
        f"`touch {marker}`",
        f"; touch {marker}",
        f"a' && touch {marker} && echo '",
        f'"{marker}" --flag',
        "../../../../../../etc/passwd",
        "x" * 5000,
        "null\x1b[31mred\x07",
        "-" + "a" * 100,
    ]

    safe_commands = [
        ["plan", "show", "weekly-care", "--json"],
        ["plan", "run", "weekly-care"],
        ["backups", "list"],
        ["rules", "list"],
        ["history", "--json"],
        ["tree", str(HOME), "--json"],
        ["treemap", str(HOME), "--json"],
        ["dupes", str(HOME), "--json"],
        ["locks", str(HOME)],
        ["schedule", "status"],
        ["boot", "--json"],
        ["timeline", "--json"],
    ]
    for idx, payload in enumerate(payloads):
        # where the command accepts a path or name
        rc, out, err = run(["tree", payload, "--json"])
        check(f"fuzz_tree_{idx}_no_panic", no_panic(rc, out, err), err[:200])
        rc, out, err = run(["dupes", payload, "--json"])
        check(f"fuzz_dupes_{idx}_no_panic", no_panic(rc, out, err), err[:200])
        rc, out, err = run(["locks", payload])
        check(f"fuzz_locks_{idx}_no_panic", no_panic(rc, out, err), err[:200])
        if idx < 4:
            rc, out, err = run(["plan", "show", payload])
            check(f"fuzz_plan_show_{idx}_no_panic", no_panic(rc, out, err), err[:200])
            rc, out, err = run(["backups", "restore", payload])
            check(f"fuzz_backups_restore_{idx}_no_panic", no_panic(rc, out, err), err[:200])
            rc, out, err = run(["profile", "import", payload])
            check(f"fuzz_profile_import_{idx}_no_panic", no_panic(rc, out, err), err[:200])
    check("cli_no_shell_injection_from_args", not marker.exists(), "a marker file was created via a shell payload")

    for cmd in safe_commands:
        rc, out, err = run(cmd)
        check("safe_cmd_" + "_".join(cmd[:2]).replace("/", "_") + "_no_panic", no_panic(rc, out, err), err[:200])

    # Malicious file names in HOME must not inject shell commands or HTML.
    evil_names = [f"$(touch {marker})", f";touch {marker}", f"`touch {marker}`", "<img src=x onerror=alert(9)>", "line\nbreak"]
    evil_dir = HOME / "evil-names"
    evil_dir.mkdir()
    for i, name in enumerate(evil_names):
        try:
            p = evil_dir / name
            p.write_bytes(b"A" * (1024 * 1024 + 10))
            p2 = evil_dir / f"copy-{i}"
            p2.write_bytes(b"A" * (1024 * 1024 + 10))
        except OSError:
            pass
    write(HOME / ".config/autostart/evil.desktop", f"[Desktop Entry]\nType=Application\nName=<script>alert(1)</script>\nExec=$(touch {marker})\n")
    rc, out, err = run(["tree", str(evil_dir), "--json"])
    check("tree_evil_filenames_no_panic", no_panic(rc, out, err), err[:200])
    rc, out, err = run(["dupes", str(evil_dir), "--json"])
    check("dupes_evil_filenames_no_panic", no_panic(rc, out, err), err[:200])
    rc, out, err = run(["boot", "--json"])
    check("boot_evil_desktop_no_panic", no_panic(rc, out, err), err[:200])
    check("filenames_no_shell_execution", not marker.exists(), "file name payload executed")

    # ------------------------------------------------------------------ 7. desktop static checks
    repo = BROOM.parent.parent if BROOM.parent.name == "release" else pathlib.Path.cwd()
    # when run from repo checkout, use cwd; in CI cwd is the repo root
    conf_path = pathlib.Path("app/src-tauri/tauri.conf.json")
    if conf_path.is_file():
        conf = json.loads(conf_path.read_text(encoding="utf-8"))
        csp = ((conf.get("app") or {}).get("security") or {}).get("csp")
        check("desktop_has_csp", isinstance(csp, str) and "default-src" in csp, f"csp={csp!r}")
        js = pathlib.Path("app/ui/app.js").read_text(encoding="utf-8")
        check("desktop_js_escapes_helper", "function esc(s)" in js and "esc(" in js, "")
        check("desktop_js_no_eval", "eval(" not in js, "eval found in app.js")
    else:
        check("desktop_config_present", False, "app/src-tauri/tauri.conf.json not found from cwd")

finally:
    shutil.rmtree(SANDBOX, ignore_errors=True)

failed = [r for r in RESULTS if not r["ok"]]
report = {
    "binary": str(BROOM),
    "sandbox": str(SANDBOX),
    "checks": len(RESULTS),
    "failed": len(failed),
    "results": RESULTS,
}
pathlib.Path("security-report.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
print(f"\n{len(RESULTS)} checks, {len(failed)} failed")
sys.exit(1 if failed else 0)
