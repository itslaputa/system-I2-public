import type { TaskCategoryNode } from "../../services/tauri/taskCategories";

export const RELATIONSHIP_ROOT_CATEGORY_ID = "10036";

export function isRelationshipRootCategory(categoryId: string | null | undefined) {
  return categoryId === RELATIONSHIP_ROOT_CATEGORY_ID;
}

export function collectLegacyRelationshipCategoryIds(
  tree: TaskCategoryNode[],
): Set<string> {
  const root = tree.find((node) => node.id === RELATIONSHIP_ROOT_CATEGORY_ID);
  const ids = new Set<string>();
  collectNodeIds(root?.children ?? [], ids);
  return ids;
}

export function isProtectedRelationshipCategory(
  categoryId: string | null | undefined,
  legacyIds: Set<string>,
) {
  return isRelationshipRootCategory(categoryId) || Boolean(categoryId && legacyIds.has(categoryId));
}

// This is a view-only filter. The canonical tree must retain legacy nodes for
// history and analytics, so callers must never write this filtered result back.
export function excludeLegacyRelationshipCategories<T extends { id: string }>(
  nodes: T[],
  legacyIds: Set<string>,
) {
  return nodes.filter((node) => !legacyIds.has(node.id));
}

function collectNodeIds(nodes: TaskCategoryNode[], ids: Set<string>) {
  for (const node of nodes) {
    ids.add(node.id);
    collectNodeIds(node.children ?? [], ids);
  }
}
