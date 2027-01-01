// Pure helpers for the TaskCategoryField dropdown. No Tauri calls here: every
// function is a pure transform so the picker logic stays testable in isolation.

import type { TaskCategoryNode } from "../../services/tauri/taskCategories";
import { isRelationshipRootCategory } from "./relationshipCategoryRules";

export const ROUTINE_CATEGORY_ID = "10053";

export function canUseProjectsInCategory(categoryId: string | null | undefined) {
  return Boolean(categoryId && categoryId !== ROUTINE_CATEGORY_ID && !isRelationshipRootCategory(categoryId));
}

export function getNewTaskCategoryTree(tree: TaskCategoryNode[]) {
  return excludeArchivedCategoriesForNewTasks(tree).map((root) =>
    root.id === ROUTINE_CATEGORY_ID ? root : { ...root, children: undefined },
  );
}

// Walks a previously selected id path down the tree, returning every node that
// still exists. Stops at the first missing id so stale paths degrade safely.
export function resolveNodesByPath(
  pathIds: string[],
  tree: TaskCategoryNode[],
): TaskCategoryNode[] {
  const resolvedPath: TaskCategoryNode[] = [];
  let currentLevel = tree;

  for (const pathId of pathIds) {
    const currentNode = currentLevel.find((node) => node.id === pathId);

    if (!currentNode) break;

    resolvedPath.push(currentNode);
    currentLevel = currentNode.children ?? [];
  }

  return resolvedPath;
}

export function createSelection(
  pathNodes: TaskCategoryNode[],
): {
  id: string;
  pathIds: string[];
  pathLabels: string[];
  displayPath: string;
} {
  const pathIds = pathNodes.map((node) => node.id);
  const pathLabels = pathNodes.map((node) => node.label);
  const leafNode = pathNodes[pathNodes.length - 1];

  return {
    id: leafNode.id,
    pathIds,
    pathLabels,
    displayPath: pathLabels.join(" / "),
  };
}

// True when the node is part of the current selection path, so the dropdown
// can highlight every level leading to the selected leaf.
export function isNodeOnSelectedPath(
  node: TaskCategoryNode,
  selectedPathIds: readonly string[] | undefined,
): boolean {
  return Boolean(selectedPathIds?.includes(node.id));
}

// New capture must not descend into an archived node. Keep the source tree
// intact: historical editors and analytics consume that complete tree.
export function excludeArchivedCategoriesForNewTasks(
  nodes: TaskCategoryNode[],
  ancestorIsArchived = false,
): TaskCategoryNode[] {
  return nodes.flatMap((node) => {
    const isArchived = ancestorIsArchived || Boolean(node.isArchivedForNewTasks);

    if (isArchived) {
      return [];
    }

    return [{
      ...node,
      children: node.children
        ? excludeArchivedCategoriesForNewTasks(node.children, isArchived)
        : undefined,
    }];
  });
}
