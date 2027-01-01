import { describe, expect, it } from "vitest";
import type { CategoryTreeEditorNode } from "../../../src/features/settings/categoryTreeEditorApi";
import {
  canAddNestedCategory,
  hasArchivedCategoryAncestor,
  hasCollapsedAncestor,
  initiallyCollapsedHistoricalRoots,
  isCategoryVisibleInEditor,
  isDescendantPath,
} from "../../../src/features/settings/categoryTreeEditorView";

const tree: CategoryTreeEditorNode[] = [
  {
    id: "10000",
    label: "Деньги",
    children: [
      {
        id: "10001",
        label: "Работа",
        children: [{ id: "10002", label: "Планирование" }],
      },
    ],
  },
];

describe("categoryTreeEditorView", () => {
  it("detects descendant paths correctly", () => {
    expect(isDescendantPath([0, 0, 0], [0])).toBe(true);
    expect(isDescendantPath([0, 0], [0, 0])).toBe(false);
    expect(isDescendantPath([1], [0])).toBe(false);
  });

  it("hides rows that have collapsed ancestors", () => {
    expect(hasCollapsedAncestor(tree, [0, 0, 0], new Set(["10000"]))).toBe(true);
    expect(hasCollapsedAncestor(tree, [0, 0, 0], new Set(["10001"]))).toBe(true);
    expect(hasCollapsedAncestor(tree, [0, 0], new Set(["10002"]))).toBe(false);
  });

  it("starts historical branches collapsed and only permits nested categories in Routine", () => {
    const withRoutine = [...tree, { id: "10053", label: "Рутина", children: [{ id: "clean", label: "Уборка" }] }];
    expect([...initiallyCollapsedHistoricalRoots(withRoutine)]).toEqual(["10000"]);
    expect(canAddNestedCategory(withRoutine, [0])).toBe(false);
    expect(canAddNestedCategory(withRoutine, [0, 0])).toBe(false);
    expect(canAddNestedCategory(withRoutine, [1])).toBe(true);
    expect(canAddNestedCategory(withRoutine, [1, 0])).toBe(true);
    expect(canAddNestedCategory(withRoutine, null)).toBe(false);
    expect(isCategoryVisibleInEditor(withRoutine, [0])).toBe(true);
    expect(isCategoryVisibleInEditor(withRoutine, [0, 0])).toBe(false);
    expect(isCategoryVisibleInEditor(withRoutine, [1, 0])).toBe(true);
  });

  it("detects archived parents without marking an archived node as its own parent", () => {
    const archivedTree = [{ ...tree[0], isArchivedForNewTasks: true }];
    expect(hasArchivedCategoryAncestor(archivedTree, [0, 0])).toBe(true);
    expect(hasArchivedCategoryAncestor(archivedTree, [0])).toBe(false);
    expect(hasArchivedCategoryAncestor(archivedTree, null)).toBe(false);
  });
});
