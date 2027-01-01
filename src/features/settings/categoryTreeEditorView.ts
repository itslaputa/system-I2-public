import type { CategoryTreeEditorNode } from "./categoryTreeEditorApi";
import { getCategoryNodeAtPath } from "./categoryTreeEditorTree";
import { ROUTINE_CATEGORY_ID } from "../task-manager/taskCategorySelection";

/** Historical branches remain readable, but new nested categories belong to Routine. */
export function canAddNestedCategory(tree: CategoryTreeEditorNode[], path: number[] | null) {
  return Boolean(path?.length && tree[path[0]]?.id === ROUTINE_CATEGORY_ID);
}

/** Retain legacy branches in the saved tree, but only expose Routine children. */
export function isCategoryVisibleInEditor(tree: CategoryTreeEditorNode[], path: number[]) {
  return path.length === 1 || canAddNestedCategory(tree, path);
}

export function initiallyCollapsedHistoricalRoots(tree: CategoryTreeEditorNode[]) {
  return new Set(tree.filter((node) => node.id !== ROUTINE_CATEGORY_ID && node.children?.length).map((node) => node.id));
}

export function hasArchivedCategoryAncestor(tree: CategoryTreeEditorNode[], path: number[] | null) {
  if (!path) return false;
  for (let depth = 1; depth < path.length; depth += 1) {
    if (getCategoryNodeAtPath(tree, path.slice(0, depth))?.isArchivedForNewTasks) return true;
  }
  return false;
}

export function isDescendantPath(path: number[], ancestorPath: number[]) {
  if (path.length <= ancestorPath.length) {
    return false;
  }

  return ancestorPath.every((segment, index) => path[index] === segment);
}

export function hasCollapsedAncestor(
  tree: CategoryTreeEditorNode[],
  path: number[],
  collapsedIds: Set<string>,
) {
  for (let depth = 1; depth < path.length; depth += 1) {
    const ancestorNode = getCategoryNodeAtPath(tree, path.slice(0, depth));
    if (ancestorNode && collapsedIds.has(ancestorNode.id)) {
      return true;
    }
  }

  return false;
}
