export const GOAL_DIRECTIONS: ReadonlyArray<{
  id: string;
  label: string;
  accent: string;
}> = [
  { id: "10000", label: "Деньги", accent: "#D96151" },
  { id: "10018", label: "Здоровье", accent: "#79B879" },
  { id: "10044", label: "Логика", accent: "#69B4D4" },
  { id: "10036", label: "Отношения", accent: "#AC83CE" },
  { id: "10059", label: "Система", accent: "#999FA8" },
  { id: "10030", label: "Психика", accent: "#D8B455" },
  { id: "10053", label: "Рутина", accent: "#CC9166" },
];

export const NEUTRAL_DIRECTION_ACCENT = "#999FA8";

export function directionAccent(directionId: string | null | undefined): string {
  if (!directionId) return NEUTRAL_DIRECTION_ACCENT;
  return (
    GOAL_DIRECTIONS.find((direction) => direction.id === directionId)?.accent ??
    NEUTRAL_DIRECTION_ACCENT
  );
}

export function directionLabel(directionId: string | null | undefined): string {
  if (!directionId) return "Без направления";
  return (
    GOAL_DIRECTIONS.find((direction) => direction.id === directionId)?.label ??
    `Направление ${directionId}`
  );
}

export type GoalStatus = "active" | "overdue" | "achieved" | "closed" | "archived";

export function goalStatusLabel(status: GoalStatus): string {
  switch (status) {
    case "active":
      return "Активна";
    case "overdue":
      return "Просрочена";
    case "achieved":
      return "Достигнута";
    case "closed":
      return "Закрыта вручную";
    case "archived":
      return "В архиве";
  }
}

export function goalStatusSign(status: GoalStatus): string {
  switch (status) {
    case "active":
      return "●";
    case "overdue":
      return "▲";
    case "achieved":
      return "✓";
    case "closed":
      return "■";
    case "archived":
      return "▢";
  }
}

export function formatGoalValue(
  value: string | number | null | undefined,
  unit: string | null | undefined,
): string {
  if (value === null || value === undefined || value === "") return "—";
  const text = typeof value === "number" ? String(value) : value;
  return unit ? `${text} ${unit}` : text;
}

export function formatMinutesCompact(minutes: number): string {
  const safe = Number.isFinite(minutes) ? Math.max(0, Math.round(minutes)) : 0;
  if (safe < 60) return `${safe} мин`;
  const hours = Math.floor(safe / 60);
  const rest = safe % 60;
  return rest === 0 ? `${hours} ч` : `${hours} ч ${rest} мин`;
}

export function formatDeadline(daysLeft: number): string {
  if (daysLeft === 0) return "Сегодня";
  if (daysLeft === 1) return "Остался 1 день";
  if (daysLeft > 1) return `Осталось ${daysLeft} дн.`;
  const overdue = Math.abs(daysLeft);
  if (overdue === 1) return "Просрочена на 1 день";
  return `Просрочена на ${overdue} дн.`;
}

export function deadlineWarning(daysLeft: number): string | null {
  if (daysLeft >= 0 && daysLeft <= 7) {
    return daysLeft === 0
      ? "Последний день срока."
      : `До срока ${daysLeft} дн. — успей до конца дня.`;
  }
  return null;
}

export function clampPercent(percent: number): number {
  if (!Number.isFinite(percent)) return 0;
  return Math.max(0, Math.min(100, Math.round(percent)));
}

export function goalKindLabel(kind: string): string {
  switch (kind) {
    case "number":
      return "Число";
    case "steps":
      return "Шаги";
    case "minutes":
      return "Время";
    default:
      return kind;
  }
}

export type PeriodGroup = "now" | "upcoming" | "past" | "archived";

export function periodGroup(
  status: "upcoming" | "active" | "ended" | "archived",
): PeriodGroup {
  switch (status) {
    case "active":
      return "now";
    case "upcoming":
      return "upcoming";
    case "ended":
      return "past";
    case "archived":
      return "archived";
  }
}

export function periodGroupLabel(group: PeriodGroup): string {
  switch (group) {
    case "now":
      return "Сейчас";
    case "upcoming":
      return "Предстоящие";
    case "past":
      return "Прошедшие";
    case "archived":
      return "Архив";
  }
}

export function periodStatusLabel(status: string): string {
  switch (status) {
    case "active":
      return "Идёт";
    case "upcoming":
      return "Запланирован";
    case "ended":
      return "Завершён";
    case "archived":
      return "В архиве";
    default:
      return status;
  }
}

export function reportStatusLabel(status: string): string {
  switch (status) {
    case "needs_report":
      return "Нужен отчёт";
    case "saved":
      return "Отчёт сохранён";
    default:
      return "Черновик";
  }
}

export function targetModeLabel(mode: string): string {
  switch (mode) {
    case "minimum":
      return "минимум";
    case "maximum":
      return "максимум";
    case "reference":
      return "ориентир";
    default:
      return mode;
  }
}

export function formatRange(startDate: string, endDate: string): string {
  const format = (value: string) => {
    const [year, month, day] = value.split("-");
    if (!year || !month || !day) return value;
    return `${day}.${month}.${year}`;
  };
  return `${format(startDate)} — ${format(endDate)}`;
}

export function splitHoursMinutes(minutes: number): { hours: number; minutes: number } {
  const safe = Math.max(0, Math.round(minutes));
  return { hours: Math.floor(safe / 60), minutes: safe % 60 };
}

export function parseHoursMinutesInput(hours: string, minutes: string): number | null {
  const h = hours.trim() === "" ? 0 : Number(hours);
  const m = minutes.trim() === "" ? 0 : Number(minutes);
  if (!Number.isFinite(h) || !Number.isFinite(m) || h < 0 || m < 0 || m >= 60) {
    return null;
  }
  return Math.round(h * 60 + m);
}

/** Budget summary used by the plan editor preview. */
export function budgetPreview(input: {
  calendarDays: number;
  availableMinutes: number | null;
  reservedMinutes: number;
  baseTargets: Array<{ mode: string; targetMinutes: number }>;
}) {
  const calendarMinutes = input.calendarDays * 1440;
  const effectiveAvailable = input.availableMinutes ?? calendarMinutes;
  const committed = input.baseTargets
    .filter((target) => target.mode === "minimum" || target.mode === "reference")
    .reduce((total, target) => total + target.targetMinutes, 0);
  const maximumCeiling = input.baseTargets
    .filter((target) => target.mode === "maximum")
    .reduce((total, target) => total + target.targetMinutes, 0);
  const free = effectiveAvailable - input.reservedMinutes - committed;
  return {
    calendarMinutes,
    effectiveAvailable,
    committed,
    maximumCeiling,
    free,
    deficit: Math.max(0, -free),
    partialFirstDay:
      input.availableMinutes !== null && input.availableMinutes < calendarMinutes,
  };
}

/**
 * Normalizes the distribution weights for a target over the period days.
 * Weekday weights apply to matching ISO weekdays; date weights override them.
 * Returns per-day weights in chronological order.
 */
export function resolveDayWeights(
  days: Array<{ date: string; isoWeekday: number }>,
  weights: Array<{ kind: "weekday" | "date"; dayKey: string; weight: number }>,
): number[] {
  const weekday = new Map<number, number>();
  const date = new Map<string, number>();
  for (const item of weights) {
    if (item.kind === "weekday") weekday.set(Number(item.dayKey), item.weight);
    else date.set(item.dayKey, item.weight);
  }
  return days.map((day) => {
    const explicit = date.get(day.date);
    if (explicit !== undefined) return explicit;
    const weekly = weekday.get(day.isoWeekday);
    return weekly !== undefined ? weekly : 1;
  });
}

export function describeForecastReason(reason: string | null): string {
  switch (reason) {
    case "no_schedule":
      return "Расписание не задано (все веса нулевые).";
    case "no_journal_records":
      return "Нет записей в журнале за срез.";
    case "no_elapsed_weight":
      return "За прошедшие дни нет запланированной нагрузки.";
    case "period_finished":
      return "Период завершён — показан факт без прогноза.";
    default:
      return "";
  }
}

export function statusTone(status: string): "good" | "warn" | "bad" | "neutral" {
  switch (status) {
    case "achieved":
    case "within_limit":
    case "ahead":
    case "above_pace":
      return "good";
    case "behind":
    case "below_pace":
    case "overdue":
    case "no_data":
      return "warn";
    case "exceeded":
      return "bad";
    default:
      return "neutral";
  }
}
