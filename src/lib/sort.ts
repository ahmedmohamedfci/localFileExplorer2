import type { FileRecord } from "./types";

/** Client-side sort of already-loaded results (table header clicks / discard-path toggle). */
export function sortFileRecords(
  files: FileRecord[],
  sortField: string,
  sortDir: "asc" | "desc",
  discardPath = false,
): FileRecord[] {
  const out = [...files];
  if (sortField === "random") {
    // Keep current random order; when discardPath is on, cluster same names together.
    return discardPath ? clusterByFileName(out) : out;
  }

  const desc = sortDir === "desc";
  out.sort((a, b) => compare(a, b, sortField, discardPath, desc));
  return out;
}

/**
 * Cluster files that share the same file name, preserving first-seen group order
 * (so a prior random shuffle still looks random across different names).
 */
export function clusterByFileName(files: FileRecord[]): FileRecord[] {
  const groups = new Map<string, FileRecord[]>();
  const order: string[] = [];
  for (const f of files) {
    const key = fileNameOf(f.path);
    if (!groups.has(key)) {
      order.push(key);
      groups.set(key, []);
    }
    groups.get(key)!.push(f);
  }
  const result: FileRecord[] = [];
  for (const key of order) {
    const group = groups.get(key)!;
    group.sort((a, b) => comparePathStrings(a.path, b.path));
    result.push(...group);
  }
  return result;
}

/** Split path into lowercase segments (handles \ and /). */
export function pathSegments(path: string): string[] {
  return path
    .replace(/\\/g, "/")
    .toLowerCase()
    .split("/")
    .filter((s) => s.length > 0);
}

/** File name (last segment), lowercase. */
export function fileNameOf(path: string): string {
  const parts = pathSegments(path);
  return parts.length > 0 ? parts[parts.length - 1]! : "";
}

/** Parent directory segments (everything except the file name). */
export function parentSegments(path: string): string[] {
  const parts = pathSegments(path);
  return parts.length > 1 ? parts.slice(0, -1) : [];
}

/** Hierarchical segment-list compare. */
export function compareSegments(ap: string[], bp: string[]): number {
  const n = Math.min(ap.length, bp.length);
  for (let i = 0; i < n; i++) {
    if (ap[i] !== bp[i]) {
      return ap[i]! < bp[i]! ? -1 : 1;
    }
  }
  return ap.length - bp.length;
}

/** Hierarchical full-path compare — avoids localeCompare ignoring separators. */
export function comparePathStrings(a: string, b: string): number {
  return compareSegments(pathSegments(a), pathSegments(b));
}

function compareNames(a: string, b: string): number {
  const an = fileNameOf(a);
  const bn = fileNameOf(b);
  return an < bn ? -1 : an > bn ? 1 : 0;
}

function compareParents(a: string, b: string): number {
  return compareSegments(parentSegments(a), parentSegments(b));
}

/**
 * Path-aware ordering used as primary for path/name sorts, or as a tiebreak:
 * - discardPath on → file name first (same names cluster), then full path
 * - discardPath off → parent directory first (same folder stays together), then name
 */
export function comparePathAware(
  aPath: string,
  bPath: string,
  discardPath: boolean,
): number {
  if (discardPath) {
    return compareNames(aPath, bPath) || comparePathStrings(aPath, bPath);
  }
  return (
    compareParents(aPath, bPath) ||
    compareNames(aPath, bPath) ||
    comparePathStrings(aPath, bPath)
  );
}

function applyDir(ord: number, desc: boolean): number {
  return desc ? -ord : ord;
}

/**
 * Duration / size / date / ext sorts:
 * - discardPath off → parent folder first (path order), then the field, then name/path
 * - discardPath on → field across all folders, then name/path
 * Folder order is never reversed; only the field follows asc/desc.
 */
function compareMetric(
  a: FileRecord,
  b: FileRecord,
  discardPath: boolean,
  desc: boolean,
  metric: number,
): number {
  if (!discardPath) {
    const folders = compareParents(a.path, b.path);
    if (folders !== 0) return folders;
  }
  return applyDir(metric, desc) || comparePathAware(a.path, b.path, discardPath);
}

function compare(
  a: FileRecord,
  b: FileRecord,
  field: string,
  discardPath: boolean,
  desc: boolean,
): number {
  switch (field) {
    case "name":
    case "path":
      return applyDir(comparePathAware(a.path, b.path, discardPath), desc);
    case "ext": {
      const ae = a.ext.toLowerCase();
      const be = b.ext.toLowerCase();
      const metric = ae < be ? -1 : ae > be ? 1 : 0;
      return compareMetric(a, b, discardPath, desc, metric);
    }
    case "sizeBytes":
      return compareMetric(a, b, discardPath, desc, a.sizeBytes - b.sizeBytes);
    case "durationMs": {
      const ad = a.durationMs ?? 0;
      const bd = b.durationMs ?? 0;
      return compareMetric(a, b, discardPath, desc, ad - bd);
    }
    case "mtime":
    case "atime":
    case "birthtime":
    case "indexedAt": {
      const key = field as "mtime" | "atime" | "birthtime" | "indexedAt";
      return compareMetric(a, b, discardPath, desc, a[key] - b[key]);
    }
    default:
      return applyDir(comparePathAware(a.path, b.path, discardPath), desc);
  }
}
