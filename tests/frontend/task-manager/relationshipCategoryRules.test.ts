import { describe, expect, it } from "vitest";
import {
  collectLegacyRelationshipCategoryIds,
  excludeLegacyRelationshipCategories,
  isProtectedRelationshipCategory,
  isRelationshipRootCategory,
} from "../../../src/features/task-manager/relationshipCategoryRules";

const tree = [
  { id: "logic", label: "Логика", children: [{ id: "logic-math", label: "Числовые головоломки" }] },
  { id: "10036", label: "Отношения", children: [{ id: "10037", label: "Старое", children: [{ id: "10038", label: "Созвон" }] }] },
];

describe("relationship category rules", () => {
  it("treats only the root as the special terminal capture choice", () => {
    expect(isRelationshipRootCategory("10036")).toBe(true);
    expect(isRelationshipRootCategory("10037")).toBe(false);
  });

  it("keeps legacy descendants in canonical data while marking them protected", () => {
    const legacyIds = collectLegacyRelationshipCategoryIds(tree);
    expect([...legacyIds]).toEqual(["10037", "10038"]);
    expect(isProtectedRelationshipCategory("10036", legacyIds)).toBe(true);
    expect(isProtectedRelationshipCategory("10038", legacyIds)).toBe(true);
    expect(isProtectedRelationshipCategory("logic-math", legacyIds)).toBe(false);
  });

  it("filters legacy categories only from the selector view", () => {
    const legacyIds = collectLegacyRelationshipCategoryIds(tree);
    const legacyChildren = tree[1].children ?? [];

    expect(excludeLegacyRelationshipCategories(legacyChildren, legacyIds)).toEqual([]);
    expect(legacyChildren).toHaveLength(1);
  });
});
