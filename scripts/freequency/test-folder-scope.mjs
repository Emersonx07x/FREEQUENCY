import { test } from "node:test";
import assert from "node:assert/strict";
import { physicalFolderPath, folderScopeMatches, samePhysicalFolderPage, navigationRoute, reopenInScope } from "../../web/folder-scope.js";

const page = { source: "local", folder: "Music", route: { Folders: { path: [{ id: "album", name: "Album" }] } }, options: { read: "old" } };
test("folder pin uses identity and exact source/root, not its label", () => {
  const renamed = { ...page, route: { Folders: { path: [{ id: "album", name: "Renamed" }] } } };
  assert.ok(samePhysicalFolderPage(page, renamed));
  assert.ok(!samePhysicalFolderPage(page, { ...renamed, source: "remote" }));
  assert.ok(!samePhysicalFolderPage(page, { ...renamed, folder: "Other" }));
  assert.ok(!samePhysicalFolderPage(page, null));
  assert.ok(!samePhysicalFolderPage(page, { ...page, route: "Albums" }));
});
test("source and root switches reset a folder route, including old read options", () => {
  assert.deepEqual(reopenInScope(page, "local", "Music"), page);
  assert.deepEqual(reopenInScope(page, "remote", "Music"), { source: "remote", folder: "Music", route: navigationRoute("Folders") });
  assert.deepEqual(reopenInScope(page, "local", "Other"), { source: "local", folder: "Other", route: navigationRoute("Folders") });
  assert.deepEqual(reopenInScope({ ...page, route: "Albums" }, "remote", "Other"), { ...page, route: "Albums", source: "remote", folder: "Other" });
});
test("root scope is distinct from a selected music folder and root route is tagged", () => {
  assert.deepEqual(navigationRoute("Folders"), { Folders: { path: [] } });
  assert.equal(navigationRoute("Albums"), "Albums");
  assert.deepEqual(physicalFolderPath(navigationRoute("Folders")), []);
  assert.ok(folderScopeMatches({ source: "local" }, "local", null));
  assert.ok(!folderScopeMatches({ source: "local" }, "local", "Music"));
});
