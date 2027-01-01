#!/usr/bin/env python3
"""Exercise the actual schema/migration and hierarchy SQL, without GTK or Rust."""
import json
import re
import sqlite3
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
source = (ROOT / "crates/library/src/playlist_folders.rs").read_text(encoding="utf-8")
steps = (ROOT / "crates/library/src/migration/steps.rs").read_text(encoding="utf-8")
cols = "folder_key,object_id,name,parent_object"
db = sqlite3.connect(":memory:")
db.executescript("""CREATE TABLE playlist_folders(
folder_key INTEGER PRIMARY KEY,object_id TEXT NOT NULL UNIQUE,name TEXT NOT NULL) STRICT;
INSERT INTO playlist_folders VALUES(1,'A','Alpha'),(2,'B','Beta'),(3,'C','Gamma');""")
migration = re.search(r'async fn to_80.*?sqlx::query\("([^"]+)"\)', steps, re.S).group(1)
db.execute(migration)
assert db.execute("SELECT parent_object FROM playlist_folders").fetchall() == [("",), ("",), ("",)]
sync = re.search(r'"(INSERT INTO playlist_folders\(object_id,name,parent_object\)\s+SELECT value.*?RETURNING \{FOLDER_COLUMNS\})"', source, re.S).group(1).replace("{FOLDER_COLUMNS}", cols)
repair = re.search(r'"(WITH RECURSIVE ancestry\(origin,ancestor\).*?RETURNING \{FOLDER_COLUMNS\})"', source, re.S).group(1).replace("{FOLDER_COLUMNS}", cols)

def merge(rows):
    db.execute(sync, (json.dumps(rows),)).fetchall()
    db.execute(repair).fetchall()

merge([("B", "Beta", "A"), ("C", "Gamma", "B")])
assert db.execute("SELECT parent_object FROM playlist_folders WHERE object_id='C'").fetchone() == ("B",)
# Old peers omit hierarchy, which must not erase a persisted parent.
merge([("B", "Renamed", None)])
assert db.execute("SELECT name,parent_object FROM playlist_folders WHERE object_id='B'").fetchone() == ("Renamed", "A")
cycle = re.search(r'"(WITH RECURSIVE ancestors\(id\).*?)"', source, re.S).group(1)
assert db.execute(cycle, ("A", "C")).fetchone() == (1,)
assert db.execute(cycle, ("C", "A")).fetchone() == (0,)
assert db.execute(cycle, ("A", "A")).fetchone() == (1,)
merge([("A", "Alpha", "C")])
assert all(row[0] == "" for row in db.execute("SELECT parent_object FROM playlist_folders"))
# Out-of-order parent arrival retains the identity without orphaning a visible folder.
merge([("C", "Gamma", "unknown")])
assert db.execute("SELECT parent_object FROM playlist_folders WHERE object_id='C'").fetchone() == ("unknown",)
merge([("unknown", "Parent", "")])
assert db.execute("SELECT parent_object FROM playlist_folders WHERE object_id='C'").fetchone() == ("unknown",)
merge([("C", "Gamma", "")])
assert db.execute("SELECT parent_object FROM playlist_folders WHERE object_id='C'").fetchone() == ("",)
print("PASS: playlist hierarchy migration, legacy peer, reparenting, cycle guard/repair and out-of-order identity (SQLite).")
