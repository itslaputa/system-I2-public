import { describe, expect, it } from "vitest";
import {
  NO_PROJECT_CATEGORY_LABEL,
  PROJECT_CATEGORY_FILTER_ALL,
  PROJECT_CATEGORY_FILTER_NONE,
  buildProjectCategoryLabelMap,
  buildProjectCategoryOptions,
  getCloseWithoutSavingNoteLabel,
  getProjectCategoryLabel,
  getProjectNoteLabel,
  normalizeProjectNoteForSave,
  projectNoteHasChanges,
  shouldSyncProjectNoteDraft,
} from "../../../src/features/task-manager/projectCatalogUi";

describe("projectCatalogUi", () => {
  const categories = [
    { id: "film", label: "Фильм", order: 1 },
    { id: "book", label: "Книга", order: 0 },
  ];

  it("builds sorted options with the system no-type fallback first", () => {
    expect(buildProjectCategoryOptions(categories)).toEqual([
      { id: null, label: NO_PROJECT_CATEGORY_LABEL },
      { id: "book", label: "Книга" },
      { id: "film", label: "Фильм" },
    ]);
  });

  it("resolves category labels and falls back to no type", () => {
    expect(getProjectCategoryLabel("book", categories)).toBe("Книга");
    expect(getProjectCategoryLabel(null, categories)).toBe(NO_PROJECT_CATEGORY_LABEL);
    expect(getProjectCategoryLabel("missing", categories)).toBe(
      NO_PROJECT_CATEGORY_LABEL,
    );
  });

  it("builds a label map and keeps filter sentinels stable", () => {
    expect(Array.from(buildProjectCategoryLabelMap(categories).entries())).toEqual([
      ["film", "Фильм"],
      ["book", "Книга"],
    ]);
    expect(PROJECT_CATEGORY_FILTER_ALL).toBe("__all__");
    expect(PROJECT_CATEGORY_FILTER_NONE).toBe("__none__");
  });

  it("normalizes project note drafts before saving", () => {
    expect(normalizeProjectNoteForSave("  chapter 3  ")).toBe("chapter 3");
    expect(normalizeProjectNoteForSave("   ")).toBeNull();
    expect(projectNoteHasChanges(" chapter 3 ", "chapter 3")).toBe(false);
    expect(projectNoteHasChanges("new context", null)).toBe(true);
    expect(getProjectNoteLabel(false)).toBe("Заметка о проекте");
    expect(getProjectNoteLabel(true)).toBe("Причина закрытия");
  });

  it("keeps unsaved project note drafts stable on same-project reloads", () => {
    expect(shouldSyncProjectNoteDraft("12", "7", "draft", "stored")).toBe(true);
    expect(shouldSyncProjectNoteDraft("12", "12", "stored", "stored")).toBe(true);
    expect(shouldSyncProjectNoteDraft("12", "12", "draft", "stored")).toBe(false);
  });

  it("labels close-without-saving according to existing note state", () => {
    expect(getCloseWithoutSavingNoteLabel("", null)).toBe("Закрыть без заметки");
    expect(getCloseWithoutSavingNoteLabel(" pause reason ", null)).toBe(
      "Закрыть без сохранения заметки",
    );
    expect(getCloseWithoutSavingNoteLabel("", "old note")).toBe(
      "Закрыть без сохранения заметки",
    );
  });
});
