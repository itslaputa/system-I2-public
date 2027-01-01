import type { ProjectCategoryNode } from "../../services/tauri/projectCategories";

export const NO_PROJECT_CATEGORY_LABEL = "Без типа";
export const PROJECT_CATEGORY_FILTER_ALL = "__all__";
export const PROJECT_CATEGORY_FILTER_NONE = "__none__";

export type ProjectCategoryOption = {
  id: string | null;
  label: string;
};

export function buildProjectCategoryOptions(
  categories: ProjectCategoryNode[],
): ProjectCategoryOption[] {
  return [
    { id: null, label: NO_PROJECT_CATEGORY_LABEL },
    ...categories
      .slice()
      .sort((left, right) => left.order - right.order)
      .map((category) => ({
        id: category.id,
        label: category.label,
      })),
  ];
}

export function buildProjectCategoryLabelMap(categories: ProjectCategoryNode[]) {
  const labels = new Map<string, string>();

  for (const category of categories) {
    labels.set(category.id, category.label);
  }

  return labels;
}

export function getProjectCategoryLabel(
  projectCategoryId: string | null | undefined,
  categories: ProjectCategoryNode[],
) {
  if (!projectCategoryId) {
    return NO_PROJECT_CATEGORY_LABEL;
  }

  return (
    categories.find((category) => category.id === projectCategoryId)?.label ??
    NO_PROJECT_CATEGORY_LABEL
  );
}

export function normalizeProjectNoteForSave(note: string) {
  const trimmedNote = note.trim();
  return trimmedNote.length > 0 ? trimmedNote : null;
}

export function projectNoteHasChanges(
  draftNote: string,
  storedNote: string | null | undefined,
) {
  return normalizeProjectNoteForSave(draftNote) !== (storedNote?.trim() || null);
}

export function shouldSyncProjectNoteDraft(
  nextProjectId: string | null,
  currentDraftProjectId: string | null,
  draftNote: string,
  storedNote: string | null | undefined,
) {
  return (
    nextProjectId !== currentDraftProjectId ||
    !projectNoteHasChanges(draftNote, storedNote)
  );
}

export function getProjectNoteLabel(isDone: boolean) {
  return isDone ? "Причина закрытия" : "Заметка о проекте";
}

export function getCloseWithoutSavingNoteLabel(
  draftNote: string,
  storedNote: string | null | undefined,
) {
  if (storedNote || normalizeProjectNoteForSave(draftNote) !== null) {
    return "Закрыть без сохранения заметки";
  }

  return "Закрыть без заметки";
}
