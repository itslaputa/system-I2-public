/** Ignore a second activation after a very fast successful save has cleared the form. */
export function isRepeatedEmptySubmit(lastSuccessAt: number | null, now: number, hasDuration: boolean) {
  return lastSuccessAt !== null && !hasDuration && now - lastSuccessAt < 500;
}

export function describeTaskSaveError(error: unknown): string {
  const message = error instanceof Error ? error.message : typeof error === "string" ? error : "";
  if (/^failed to (read|parse|validate) (task category file|project category list) at /i.test(message)) {
    return "Не удалось прочитать справочник категорий или типов проектов. Проверьте файлы хранилища и попробуйте снова.";
  }
  return message.trim() || "Попробуй сохранить ещё раз.";
}
