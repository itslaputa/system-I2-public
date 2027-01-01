import { describe, expect, it } from "vitest";
import {
  GOAL_DIRECTIONS,
  budgetPreview,
  clampPercent,
  deadlineWarning,
  directionAccent,
  directionLabel,
  formatDeadline,
  formatMinutesCompact,
  periodGroup,
  periodGroupLabel,
  reportStatusLabel,
  resolveDayWeights,
  splitHoursMinutes,
  statusTone,
  targetModeLabel,
} from "../../../src/features/planning/planningModel";

describe("planning model", () => {
  it("maps the seven directions by stable category id", () => {
    expect(GOAL_DIRECTIONS).toHaveLength(7);
    expect(directionAccent("10000")).toBe("#D96151");
    expect(directionAccent("10030")).toBe("#D8B455");
    expect(directionAccent("unknown")).toBe("#999FA8");
    expect(directionAccent(null)).toBe("#999FA8");
    expect(directionLabel("10044")).toBe("Логика");
    expect(directionLabel(null)).toBe("Без направления");
  });

  it("formats deadlines, warnings and percentages", () => {
    expect(formatDeadline(0)).toBe("Сегодня");
    expect(formatDeadline(1)).toBe("Остался 1 день");
    expect(formatDeadline(5)).toBe("Осталось 5 дн.");
    expect(formatDeadline(-2)).toBe("Просрочена на 2 дн.");
    expect(deadlineWarning(7)).not.toBeNull();
    expect(deadlineWarning(8)).toBeNull();
    expect(deadlineWarning(0)).toContain("Последний день");
    expect(clampPercent(150)).toBe(100);
    expect(clampPercent(-5)).toBe(0);
    expect(clampPercent(Number.NaN)).toBe(0);
  });

  it("computes budget preview with groups excluded and deficit reported", () => {
    const preview = budgetPreview({
      calendarDays: 47,
      availableMinutes: 1113 * 60,
      reservedMinutes: 376 * 60,
      baseTargets: [
        { mode: "reference", targetMinutes: 200 * 60 },
        { mode: "minimum", targetMinutes: 25 * 60 },
      ],
    });
    expect(preview.calendarMinutes).toBe(47 * 1440);
    expect(preview.committed).toBe(225 * 60);
    expect(preview.free).toBe((1113 - 376 - 225) * 60);
    expect(preview.deficit).toBe(0);
    expect(preview.partialFirstDay).toBe(true);

    const deficit = budgetPreview({
      calendarDays: 1,
      availableMinutes: 600,
      reservedMinutes: 0,
      baseTargets: [{ mode: "minimum", targetMinutes: 900 }],
    });
    expect(deficit.deficit).toBe(300);
  });

  it("resolves weekday and date weights with date overrides", () => {
    const days = [
      { date: "2026-04-01", isoWeekday: 3 },
      { date: "2026-04-02", isoWeekday: 4 },
      { date: "2026-04-03", isoWeekday: 5 },
    ];
    const weights = resolveDayWeights(days, [
      { kind: "weekday", dayKey: "3", weight: 2 },
      { kind: "weekday", dayKey: "4", weight: 0 },
      { kind: "weekday", dayKey: "5", weight: 1 },
      { kind: "date", dayKey: "2026-04-02", weight: 3 },
    ]);
    expect(weights).toEqual([2, 3, 1]);
    expect(resolveDayWeights(days, [])).toEqual([1, 1, 1]);
  });

  it("formats helper labels", () => {
    expect(formatMinutesCompact(90)).toBe("1 ч 30 мин");
    expect(formatMinutesCompact(120)).toBe("2 ч");
    expect(splitHoursMinutes(150)).toEqual({ hours: 2, minutes: 30 });
    expect(periodGroup("active")).toBe("now");
    expect(periodGroup("ended")).toBe("past");
    expect(periodGroupLabel("upcoming")).toBe("Предстоящие");
    expect(reportStatusLabel("needs_report")).toBe("Нужен отчёт");
    expect(targetModeLabel("maximum")).toBe("максимум");
    expect(statusTone("exceeded")).toBe("bad");
    expect(statusTone("ahead")).toBe("good");
  });
});
