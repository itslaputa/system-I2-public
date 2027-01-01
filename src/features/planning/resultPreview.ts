import type { ResultAddInput, ResultPreview } from "../../services/tauri/goals";

export function localFactDate(date = new Date()) {
  const part = (n: number) => String(n).padStart(2, "0");
  return `${date.getFullYear()}-${part(date.getMonth() + 1)}-${part(date.getDate())}`;
}

export function previewError(error: unknown) {
  const text = String(error);
  if (text.includes("STALE_REVISION")) return "Цель изменилась. Обновите данные и проверьте итог.";
  if (text.includes("fractional digit")) return "Слишком много знаков после запятой для этой цели.";
  if (text.includes("negative")) return "Установленное значение не может быть отрицательным.";
  if (text.includes("future")) return "Дата факта не может быть в будущем.";
  if (text.includes("invalid decimal") || text.includes("value cannot be empty")) return "Введите число с точкой или запятой.";
  if (text.includes("overflow") || text.includes("out of range")) return "Число или сумма выходит за допустимые пределы.";
  return text;
}

export type PreviewState = {
  input: ResultAddInput;
  preview?: ResultPreview;
  error?: string;
};

// Invalidate outstanding requests as soon as the draft changes, including on clear.
export function latestPreview(
  load: (input: ResultAddInput) => Promise<ResultPreview>,
  publish: (state: PreviewState | null) => void,
) {
  let generation = 0;
  return async (input: ResultAddInput | null) => {
    const current = ++generation;
    publish(null);
    if (!input) return;
    try {
      const preview = await load(input);
      if (current === generation) publish({ input, preview });
    } catch (error) {
      if (current === generation) publish({ input, error: previewError(error) });
    }
  };
}
