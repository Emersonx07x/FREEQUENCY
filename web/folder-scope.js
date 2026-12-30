// Physical folder IDs belong to a source and a music root, not a filter list.
export function physicalFolderPath(route) {
  return Array.isArray(route?.Folders?.path) ? route.Folders.path : null;
}

export function folderScopeMatches(page, source, folder) {
  return Boolean(page?.source && page.source === source &&
    (page.folder ?? null) === (folder ?? null));
}

export function samePhysicalFolderPage(a, b) {
  const left = physicalFolderPath(a?.route), right = physicalFolderPath(b?.route);
  return left !== null && right !== null &&
    folderScopeMatches(a, b.source, b.folder) &&
    left.length === right.length && left.every((entry, i) => entry.id === right[i].id);
}

export function navigationRoute(route) {
  return route === "Folders" ? { Folders: { path: [] } } : route;
}

export function reopenInScope(page, source, folder) {
  const scope = { source: source || undefined, folder: folder || undefined };
  if (physicalFolderPath(page?.route) !== null && !folderScopeMatches(page, source, folder))
    return { route: navigationRoute("Folders"), ...scope };
  return { ...page, ...scope };
}
