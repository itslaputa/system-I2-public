"""Isolated checks for the proposed DDL. No application profile or user data."""
import sqlite3
import unittest
from contextlib import closing
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BASE = (ROOT / "src-tauri/src/storage/schema.sql").read_text(encoding="utf-8")
DESIGN = (ROOT / "docs/PLANNING_SCHEMA.sql").read_text(encoding="utf-8")
SEED = """
INSERT INTO projects(name) VALUES ('P');
INSERT INTO tasks(category_id,time_length,date,project_id)
VALUES ('a',120,'2026-04-10',1),('a',120,'2026-04-12',NULL);
INSERT INTO goals(title,due_date,kind,start_value,target_value,unit,created_at,updated_at)
VALUES ('N','2028-02-29','number',0,100,'u','t','t'),
       ('S','2027-01-01','steps',NULL,NULL,NULL,'t','t'),
       ('T','2027-01-01','minutes',0,600,NULL,'t','t');
INSERT INTO goal_steps(goal_id,title,position) VALUES(2,'s',1);
INSERT INTO goal_results(goal_id,fact_date,operation,amount,project_id,author,created_at)
VALUES(1,'2026-04-15','add',10,1,'user','t');
INSERT INTO project_goals VALUES(1,1),(1,3);
INSERT INTO task_goals VALUES(1,1),(1,3);
INSERT INTO planning_periods(title,start_date,end_exclusive,created_at,updated_at)
VALUES('Month','2026-04-01','2026-05-01','t','t'),('Quarter','2026-04-01','2026-07-01','t','t');
INSERT INTO planning_items(period_id,kind,title,due_date,position)
VALUES(1,'task','last','2026-04-30',1);
INSERT INTO planning_targets(period_id,title,mode,target_minutes,category_id,position)
VALUES(1,'a','minimum',600,'a',1),(1,'b','minimum',300,'b',2),
      (1,'ab','minimum',900,NULL,3),(1,'ab2','reference',900,NULL,4),
      (2,'c','maximum',0,'c',1);
INSERT INTO planning_members VALUES(1,3,1),(1,3,2);
INSERT INTO planning_weights VALUES(1,'date','2026-04-02',0);
INSERT INTO planning_revisions VALUES(1,1,'user','t','{}');
INSERT INTO planning_reports VALUES(1,1,1,'t','agent',1,'{"minutes":240}');
"""

# All must raise a constraint error, not a syntax error or unexpected exception.
REJECT = [
    "UPDATE goals SET due_date='2026-02-31'",
    "UPDATE goals SET due_date=NULL",
    "UPDATE goals SET target_value=0 WHERE id=1",
    "UPDATE goals SET kind='steps',unit=NULL,start_value=NULL,target_value=NULL WHERE id=1",
    "UPDATE planning_periods SET end_exclusive='2027-04-31'",
    "UPDATE planning_periods SET reserved_minutes=90000 WHERE id=1",
    "UPDATE planning_periods SET available_minutes=43201 WHERE id=1",
    "UPDATE planning_periods SET end_exclusive='2026-04-30' WHERE id=1",
    "UPDATE planning_items SET due_date='2026-05-01'",
    "INSERT INTO planning_items(period_id,kind,title,due_date,position) VALUES(1,'task','x','2026-03-31',1)",
    "INSERT INTO planning_weights VALUES(1,'date','2026-04-32',5)",
    "INSERT INTO goal_steps(goal_id,title,position) VALUES(1,'wrong',0)",
    "UPDATE goal_results SET goal_id=2",
    "UPDATE goal_results SET fact_date='2026-02-29'",
    "INSERT INTO task_goals VALUES(1,1)",
    "INSERT INTO task_goals VALUES(99,1)",
    "INSERT INTO planning_members VALUES(1,1,2)",
    "INSERT INTO planning_members VALUES(1,4,3)",
    "INSERT INTO planning_members VALUES(1,4,5)",
    "UPDATE planning_targets SET category_id=NULL WHERE id=1",
    "UPDATE planning_reports SET snapshot_json='[]'",
    "DELETE FROM planning_reports",
    "INSERT OR REPLACE INTO planning_reports VALUES(1,1,1,'t','user',1,'{}')",
    "INSERT INTO goal_history VALUES(1,1,1,'update','user','t','bad')",
    "INSERT INTO planning_sources VALUES('x','hi',1,NULL,'t')",
    "INSERT INTO planning_comments VALUES(1,1,1,'plan','user','x','t')",
]


class PlanningDesign(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:", isolation_level=None)
        self.addCleanup(self.db.close)
        self.db.executescript("PRAGMA foreign_keys=ON;" + BASE + DESIGN + SEED)

    def rows(self, sql):
        return self.db.execute(sql).fetchall()

    def test_constraints(self):
        for sql in REJECT:
            with self.subTest(sql=sql):
                self.db.execute("SAVEPOINT negative")
                try:
                    with self.assertRaises(sqlite3.IntegrityError):
                        self.db.execute(sql)
                finally:
                    self.db.execute("ROLLBACK TO negative")
                    self.db.execute("RELEASE negative")

    def test_time_by_identity_and_frozen_totals(self):
        query = """SELECT p.id,SUM(t.time_length) FROM planning_periods p
                   JOIN tasks t ON t.date>=p.start_date AND t.date<p.end_exclusive
                   GROUP BY p.id ORDER BY p.id"""
        self.assertEqual(self.rows(query), [(1, 240), (2, 240)])
        self.assertEqual(self.rows("""SELECT goal_id,SUM(time_length) FROM tasks t
                        JOIN task_goals g ON g.task_id=t.id GROUP BY goal_id ORDER BY goal_id"""),
                         [(1, 120), (3, 120)])
        self.db.execute("UPDATE tasks SET date='2026-05-01',time_length=90 WHERE id=1")
        self.assertEqual(self.rows(query), [(1, 120), (2, 210)])
        self.assertEqual(self.rows("SELECT json_extract(snapshot_json,'$.minutes') FROM planning_reports"),
                         [(240,)])

    def test_detach_and_restore(self):
        self.db.execute("DELETE FROM projects WHERE id=1")
        self.assertEqual(self.rows("SELECT project_id,amount FROM goal_results"), [(None, 10)])
        self.assertEqual(self.rows("SELECT * FROM project_goals"), [])
        self.assertEqual(self.rows("SELECT count(*) FROM task_goals"), [(2,)])
        self.db.execute("DELETE FROM tasks WHERE id=1")
        self.assertEqual(self.rows("SELECT * FROM task_goals"), [])
        self.db.execute("DELETE FROM planning_targets WHERE id=3")
        self.assertEqual(self.rows("SELECT * FROM planning_members"), [])
        with closing(sqlite3.connect(":memory:")) as restored:
            self.db.backup(restored)
            self.assertEqual(restored.execute("PRAGMA integrity_check").fetchall(), [("ok",)])
            self.assertEqual(restored.execute("PRAGMA foreign_key_check").fetchall(), [])
            self.assertEqual(restored.execute("SELECT * FROM planning_reports").fetchall(),
                             self.rows("SELECT * FROM planning_reports"))

    def test_ddl_rollback(self):
        with closing(sqlite3.connect(":memory:", isolation_level=None)) as db:
            db.executescript("PRAGMA foreign_keys=ON;" + BASE + "PRAGMA user_version=2;")
            with self.assertRaisesRegex(sqlite3.OperationalError, "already exists"):
                db.executescript("BEGIN IMMEDIATE;" + DESIGN + "CREATE TABLE goals(id INTEGER);")
            db.rollback()
            self.assertEqual(db.execute("PRAGMA user_version").fetchone(), (2,))
            self.assertEqual(db.execute("SELECT count(*) FROM sqlite_master WHERE name='goals'").fetchone(), (0,))


if __name__ == "__main__":
    print(f"SQLite {sqlite3.sqlite_version}, {len(REJECT)} negative cases")
    unittest.main(verbosity=2)
