import { describe, expect, it } from "vitest";
import {
  createSelection,
  excludeArchivedCategoriesForNewTasks,
  getNewTaskCategoryTree,
  isNodeOnSelectedPath,
  resolveNodesByPath,
} from "../../../src/features/task-manager/taskCategorySelection";
import type { TaskCategoryNode } from "../../../src/services/tauri/taskCategories";

const tree: TaskCategoryNode[] = [
  {
    id: "logic",
    label: "Логика",
    children: [{ id: "logic-math", label: "Числовые головоломки" }],
  },
  {
    id: "rel",
    label: "Отношения",
    children: [{ id: "rel-call", label: "Созвон" }],
  },
];

describe("task category selection helpers", () => {
  it("keeps only routine subcategories available in new capture", () => {
    const source = [...tree, { id: "10053", label: "Рутина", children: [{ id: "food", label: "Еда" }] }];
    const result = getNewTaskCategoryTree(source);
    expect(result[0].children).toBeUndefined();
    expect(result[1].children).toBeUndefined();
    expect(result[2].children?.[0].id).toBe("food");
    expect(source[0].children?.[0].id).toBe("logic-math");
  });

  it("resolves a full path of nodes from the tree", () => {
    const path = resolveNodesByPath(["rel", "rel-call"], tree);

    expect(path.map((node) => node.id)).toEqual(["rel", "rel-call"]);
  });

  it("stops resolving at the first missing id instead of throwing", () => {
    expect(resolveNodesByPath(["logic", "gone", "deeper"], tree).map((node) => node.id)).toEqual([
      "logic",
    ]);
    expect(resolveNodesByPath([], tree)).toEqual([]);
    expect(resolveNodesByPath(["missing"], tree)).toEqual([]);
  });

  it("builds a selection with ids, labels and a display path", () => {
    const path = resolveNodesByPath(["rel", "rel-call"], tree);
    const selection = createSelection(path);

    expect(selection).toEqual({
      id: "rel-call",
      pathIds: ["rel", "rel-call"],
      pathLabels: ["Отношения", "Созвон"],
      displayPath: "Отношения / Созвон",
    });
  });

  it("reports whether a node belongs to the selected path", () => {
    const path = resolveNodesByPath(["rel", "rel-call"], tree);
    const pathIds = createSelection(path).pathIds;

    expect(isNodeOnSelectedPath(tree[1], pathIds)).toBe(true);
    expect(isNodeOnSelectedPath(tree[1].children?.[0] ?? tree[0], pathIds)).toBe(true);
    expect(isNodeOnSelectedPath(tree[0], pathIds)).toBe(false);
    expect(isNodeOnSelectedPath(tree[0], undefined)).toBe(false);
  });

  it("hides archived nodes and every descendant from new-task choices", () => {
    const filtered = excludeArchivedCategoriesForNewTasks([
      {
        id: "old-money",
        label: "Old money",
        isArchivedForNewTasks: true,
        children: [{ id: "old-money-child", label: "Old child" }],
      },
      {
        id: "active-money",
        label: "Active money",
        children: [{ id: "phase", label: "Phase" }],
      },
    ]);

    expect(filtered.map((node) => node.id)).toEqual(["active-money"]);
    expect(filtered[0]?.children?.map((node) => node.id)).toEqual(["phase"]);
  });
});
