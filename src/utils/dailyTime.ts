import { formatHoursMinutes } from "./formatDuration";

export const DAILY_MINUTES_LIMIT = 24 * 60;

export function newTaskDurationError(minutes: number | null, alreadyLogged: number) {
  if (minutes === null) {
    return null;
  }
  if (minutes <= 0) {
    return "Укажи длительность больше нуля.";
  }
  const remaining = Math.max(0, DAILY_MINUTES_LIMIT - alreadyLogged);
  if (minutes > remaining) {
    return `За день уже записано ${formatHoursMinutes(alreadyLogged)}. Можно добавить ещё ${formatHoursMinutes(remaining)}.`;
  }
  return null;
}
