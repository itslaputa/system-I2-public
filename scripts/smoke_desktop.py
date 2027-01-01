"""Exercise the actual release executable on a disposable GitHub-hosted runner."""
import json
import os
import shutil
import sqlite3
import subprocess
import sys
import tempfile
from contextlib import closing
from pathlib import Path


def verify(release, config, data, env):
    ext = ".exe" if os.name == "nt" else ""
    exe = release / f"system-i2{ext}"
    if sys.platform == "darwin":
        (exe,) = release.glob("bundle/macos/*.app/Contents/MacOS/system-i2")
    db = data / "tasks.sqlite3"
    subprocess.run([release / f"init_db{ext}", db], env=env, check=True, timeout=30)
    for folder, default, output in [("categories", "default_tree", "task_categories"),
                                    ("project_categories", "default_list", "project_categories")]:
        shutil.copyfile(Path("src-tauri/src") / folder / f"{default}.json", data / f"{output}.json")
    (data / "task_category_change_log.log").touch()
    with closing(sqlite3.connect(db)) as conn:
        identity = conn.execute("SELECT runtime_id FROM import_runtime").fetchone()[0]
        for table in ["tasks", "projects", "relationship_people", "goals", "planning_periods"]:
            assert conn.execute(f"SELECT count(*) FROM {table}").fetchone()[0] == 0
    config.write_text(json.dumps({"schemaVersion": 1, "bundleDir": str(data)}), encoding="utf-8")
    messages = [("initialize", {}), ("tools/list", {}),
                ("tools/call", {"name": "i2_get_status", "arguments": {}})]
    payload = "".join(json.dumps(dict(jsonrpc="2.0", method=m, params=p, id=i)) + "\n"
                      for i, (m, p) in enumerate(messages))
    result = subprocess.run([exe, "--mcp"], env=env, input=payload, stdout=subprocess.PIPE,
                            encoding="utf-8", check=True, timeout=30)
    init, listing, reply = [json.loads(line)["result"] for line in result.stdout.splitlines()]
    status = reply["structuredContent"]
    assert status["runtimeId"] == identity and status["readOnly"] and status["profile"] == "release"
    assert init["serverInfo"]["version"] == json.loads(Path("package.json").read_text())["version"]
    print(init["serverInfo"], len(listing["tools"]), "read-only MCP tools, empty profile OK")


def main():
    release = Path("src-tauri/target") / sys.argv[1] / "release"
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp)
        env = dict(os.environ, HOME=temp, XDG_CONFIG_HOME=temp)
        config_root = root
        if sys.platform == "darwin":
            config_root = root / "Library/Application Support"
        elif os.name == "nt":
            # Windows Known Folders ignore HOME. Only use a fresh hosted CI account.
            if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted":
                raise SystemExit("Windows release checks require a disposable hosted runner")
            config_root = Path(os.environ["APPDATA"])
        profile = config_root / "System-I2-Public"
        profile.mkdir(parents=True, exist_ok=False)
        config = profile / "runtime-bundle.json"
        try:
            verify(release, config, root, env)
        finally:
            config.unlink(missing_ok=True)
            profile.rmdir()


if __name__ == "__main__":
    main()
