"""Process-level tests for a debug app. All data lives in a temporary bundle."""
import json
import os
import select
import sqlite3
import subprocess
import tempfile
import unittest
from contextlib import contextmanager, closing
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEBUG = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "src-tauri/target")) / "debug"
APP = Path(os.environ.get("I2_TEST_DEBUG_APP", DEBUG / "system-i2"))
PERIOD = {"fromDate": "2025-03-01", "toDate": "2025-03-02"}


class Client:
    def __init__(self, process):
        self.process = process
        self.seq = 0

    def request(self, method, params):
        self.seq += 1
        data = {"jsonrpc": "2.0", "id": self.seq, "method": method, "params": params}
        self.process.stdin.write(json.dumps(data) + "\n")
        self.process.stdin.flush()
        if not select.select([self.process.stdout], [], [], 10)[0]:
            raise TimeoutError(method)
        response = json.loads(self.process.stdout.readline())
        if response.get("id") != self.seq or "result" not in response:
            raise AssertionError(response)
        return response["result"]

    def call(self, name, args=None, error=None):
        result = self.request("tools/call", {"name": name, "arguments": args or {}})
        body = result["structuredContent"]
        if not isinstance(body, dict) or json.loads(result["content"][0]["text"]) != body:
            raise AssertionError(result)
        if bool(result.get("isError")) != bool(error) or (error and body.get("code") != error):
            raise AssertionError((name, body))
        return body

    def operation(self, tool, op, error=None, **fields):
        return self.call(tool, {"operation": op, "input": fields}, error)


class EmbeddedMcp(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(prefix="System I2 тест ")
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        self.db = root / "tasks.sqlite3"
        self.config = root / "runtime-bundle.json"
        self.config.write_text(json.dumps({"schemaVersion": 1, "bundleDir": tmp.name}))
        self.env = dict(os.environ, SYSTEM_I2_DEV_CONFIG_PATH=str(self.config))
        (root / "task_categories.json").write_text('[{"id":"logic","label":"Логика"}]')
        (root / "project_categories.json").write_text('[{"id":"film","label":"Фильм","order":0}]')
        (root / "task_category_change_log.log").write_text("one\ntwo\n")
        subprocess.run([DEBUG / "init_db", self.db], env=self.env, check=True,
                       stdout=subprocess.DEVNULL, timeout=15)
        with closing(sqlite3.connect(self.db)) as db:
            self.identity = db.execute("SELECT runtime_id FROM import_runtime").fetchone()[0]

    @contextmanager
    def server(self, write=False, legacy=False):
        cmd = [DEBUG / "system-i2-mcp", "serve", "--profile", "dev"] if legacy else [APP, "--mcp"]
        if write and not legacy:
            cmd.append("--allow-write")
        with subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              text=True, env=self.env) as process:
            try:
                c = Client(process)
                init = c.request("initialize", {"protocolVersion": "2025-11-25",
                    "capabilities": {}, "clientInfo": {"name": "fixture", "version": "1"}})
                self.assertEqual(init["serverInfo"]["name"], "system-i2-dev")
                process.stdin.write('{"jsonrpc":"2.0","method":"notifications/initialized"}\n')
                self.assertEqual(c.request("ping", {}), {})
                status = c.call("i2_get_status")
                self.assertEqual((status["profile"], status["runtimeId"]), ("dev", self.identity))
                self.assertEqual(status["readOnly"], not write)
                yield c
            finally:
                process.stdin.close()
                try:
                    process.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    process.kill()
                    raise
            self.assertEqual(process.returncode, 0)

    def test_read_only_and_runtime_guard(self):
        before = self.db.read_bytes()
        with self.server() as c:
            tools = {t["name"]: t for t in c.request("tools/list", {})["tools"]}
            self.assertEqual(len(tools), 7)
            self.assertTrue(all(t["annotations"]["readOnlyHint"] for t in tools.values()))
            self.assertNotIn("project_delete", tools["i2_manage"]["inputSchema"]["properties"]["operation"]["enum"])
            c.operation("i2_manage", "project_delete", "READ_ONLY", projectId="1")
            c.call("i2_import_commit", {}, "READ_ONLY")
            c.operation("i2_planning_write", "goal_create", "READ_ONLY")
            self.assertEqual(c.operation("i2_manage", "category_log", limit=1)["items"], ["two"])
            self.assertEqual(c.operation("i2_planning_read", "periods")["items"], [])
            c.operation("i2_planning_read", "periods", "INVALID_INPUT", includeArchived="yes")
            c.operation("i2_manage", "dashboard", "INVALID_DATE",
                        fromDate="2025-01-01", toDate="2026-03-01")

            self.assertEqual(before, self.db.read_bytes())
            with closing(sqlite3.connect(self.db)) as db:
                db.execute("UPDATE import_runtime SET runtime_id=lower(hex(randomblob(16)))")
                db.commit()
            c.call("i2_get_status", error="RUNTIME_UNAVAILABLE")

    def test_import_restart_and_goal_history(self):
        with self.server(write=True) as c:
            self.assertEqual(len(c.request("tools/list", {})["tools"]), 10)
            project = c.operation("i2_manage", "project_create", label="Test",
                                  allowedCategoryIds=["logic"], requestId="p1")
            c.operation("i2_manage", "project_note", projectId=project["id"], note="Тест")
            c.operation("i2_manage", "project_note", "INVALID_INPUT", projectId=project["id"])
            self.assertEqual(c.call("i2_list_catalog", {"kind": "projects", "projectTypeId": "film"})["items"], [])
            self.assertEqual(c.call("i2_list_catalog", {"kind": "projects"})["items"][0]["note"], "Тест")
            goal = c.operation("i2_planning_write", "goal_create", title="Time", kind="minutes",
                               dueDate="2099-01-01", targetValue="600")["id"]
            batch = {"batchId": "19db5c52-f56a-406b-b09b-801a6addb4a9", "apiVersion": 1,
                     "entries": [{"clientRowId": "r", "taskDate": PERIOD["fromDate"],
                                  "durationMinutes": 90, "categoryId": "logic", "goalIds": [goal],
                                  "projectId": project["id"], "sourceRefs": [
                                      {"provider": "test", "scope": "local", "eventId": "1"}]}]}
            preview = c.call("i2_import_preview", {"batch": batch})
            self.assertTrue(preview["readyToCommit"], preview)
            self.assertEqual(c.call("i2_get_totals", PERIOD)["totalMinutes"], 0)
            packet = {"batch": batch, "planToken": preview["planToken"]}
            receipt = c.call("i2_import_commit", packet)
            self.assertEqual(receipt["createdMinutes"], 90)
        with self.server(write=True) as c:
            self.assertEqual(c.call("i2_import_commit", packet), receipt)
            self.assertEqual(c.call("i2_import_status", {"batchId": batch["batchId"]}), receipt)
            [row] = c.call("i2_list_records", PERIOD)["items"]
            self.assertEqual(row["goalIds"], [goal])
            self.assertFalse(row["isProjectClosingTask"])
            self.assertEqual(c.operation("i2_manage", "dashboard", **PERIOD)["totalMinutes"], 90)
            c.operation("i2_manage", "record_update", taskId=row["taskId"], categoryId="logic",
                        projectId=project["id"], taskDate=row["taskDate"], durationMinutes=60,
                        note="Edited", isProjectClosingTask=False)
            self.assertEqual(c.call("i2_get_totals", PERIOD)["totalMinutes"], 60)
            details = c.operation("i2_planning_read", "goal", goalId=goal)
            self.assertEqual(details["progressPercent"], 10)
            c.operation("i2_manage", "records_batch_delete", "INVALID_INPUT",
                        taskIds=[row["taskId"], row["taskId"]])
            self.assertEqual(c.call("i2_get_totals", PERIOD)["totalMinutes"], 60)
            c.operation("i2_manage", "records_batch_delete", taskIds=[row["taskId"]])
            updated = c.operation("i2_planning_read", "goal", goalId=goal)
            self.assertEqual(updated["linkedMinutes"], 0)
            self.assertEqual(updated["revision"], details["revision"] + 1)
            self.assertTrue(any(h["eventKind"] == "record_deleted" and h["author"] == "agent"
                                for h in updated["history"]))
        with self.server(write=True, legacy=True) as c:
            self.assertEqual(c.call("i2_get_totals", PERIOD)["recordCount"], 0)

    def test_report_versions_are_signed_by_the_channel(self):
        with self.server(write=True) as c:
            period = c.operation("i2_planning_write", "period_create", title="Test",
                                 startDate=PERIOD["fromDate"], endDate=PERIOD["toDate"])["id"]
            draft = c.operation("i2_planning_write", "report_draft_save", periodId=period,
                                successes="Done", author="user")
            self.assertEqual(draft["author"], "agent")
            report = c.operation("i2_planning_read", "report", periodId=period)
            saved = c.operation("i2_planning_write", "report_finalize", periodId=period,
                                previewToken=report["previewToken"])
            self.assertEqual(saved["author"], "agent")
            c.operation("i2_planning_write", "report_reopen", periodId=period)
            c.operation("i2_planning_write", "period_archive", periodId=period, archived=True)
            with closing(sqlite3.connect(self.db)) as db:
                authors = db.execute("SELECT DISTINCT author FROM planning_revisions").fetchall()
                self.assertEqual(authors, [("agent",)])

    def test_planning_errors_and_atomic_replacement(self):
        with self.server(write=True) as c:
            goal = c.operation("i2_planning_write", "goal_create", title="Budget", kind="number",
                               dueDate="2099-01-01", unit="₽", scale=2, startValue="0", targetValue="100")["id"]
            item = c.operation("i2_planning_write", "result_add", goalId=goal, operation="set",
                               value="30", factDate=PERIOD["fromDate"])
            c.operation("i2_planning_write", "result_void", "INVALID_INPUT", goalId=goal,
                        resultId=item["results"][0]["id"], reason="fix",
                        replacement={"operation": "set", "value": "-1"})
            current = c.operation("i2_planning_read", "goal", goalId=goal)
            self.assertEqual(current, item)
            c.operation("i2_planning_write", "goal_update", "STALE_REVISION",
                        goalId=goal, expectedRevision=0, title="Stale")
            comment = c.operation("i2_planning_write", "comment_add", goalId=goal,
                                  section="goal", author="user", body="test")
            self.assertEqual(comment["author"], "agent")
            self.assertEqual(c.operation("i2_planning_read", "comments", goalId=goal)["items"], [comment])


if __name__ == "__main__":
    unittest.main(verbosity=2)
