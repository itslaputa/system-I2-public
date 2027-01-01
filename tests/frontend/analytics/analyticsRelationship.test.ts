import { describe, expect, it } from "vitest";
import {
  engagementBarWidth,
  groupRelationshipRecords,
  formatCountPlural,
  formatSharePercent,
  shareBarWidth,
} from "../../../src/features/analytics/analyticsRelationship";

describe("relationship analytics formatting", () => {
  it("formats shares as rounded percents and guards zero totals", () => {
    expect(formatSharePercent(90, 150)).toBe("60%");
    expect(formatSharePercent(30, 150)).toBe("20%");
    expect(formatSharePercent(0, 0)).toBe("0%");
    expect(formatSharePercent(10, 0)).toBe("0%");
  });

  it("maps bars to bounded widths", () => {
    expect(shareBarWidth(75, 150)).toBe(50);
    expect(shareBarWidth(300, 150)).toBe(100);
    expect(shareBarWidth(0, 150)).toBe(0);
    expect(shareBarWidth(10, 0)).toBe(0);
    expect(engagementBarWidth(3, 6)).toBe(50);
    expect(engagementBarWidth(9, 6)).toBe(100);
    expect(engagementBarWidth(2, 0)).toBe(0);
  });

  it("picks the right Russian plural form", () => {
    expect(formatCountPlural(1, ["запись", "записи", "записей"])).toBe("запись");
    expect(formatCountPlural(2, ["запись", "записи", "записей"])).toBe("записи");
    expect(formatCountPlural(5, ["запись", "записи", "записей"])).toBe("записей");
    expect(formatCountPlural(11, ["запись", "записи", "записей"])).toBe("записей");
    expect(formatCountPlural(21, ["встреча", "встречи", "встреч"])).toBe("встреча");
    expect(formatCountPlural(4, ["встреча", "встречи", "встреч"])).toBe("встречи");
    expect(formatCountPlural(12, ["встреча", "встречи", "встреч"])).toBe("встреч");
  });
});

it("counts every meeting once across individual, shared and historical records", () => {
  const people = ["Тест 1", "Тест 2", "Тест 3"].map((name, i) => ({
    name, personId: String(i + 1), relationshipTypeLabel: "Друг",
  }));
  const record = (taskId: string, minutes: number, ...personIds: string[]) =>
    ({ taskId, minutes, personIds, date: "2026-03-01", interactionLabel: null });
  const groups = groupRelationshipRecords([
    record("1", 60, "1"), record("2", 5, "2"), record("3", 40, "1", "3"),
    record("4", 30, "3", "1"), record("5", 10),
  ], people);
  expect(groups.map(g => [g.label, g.minutes, g.records.length])).toEqual([
    ["Тест 1 + Тест 3", 70, 2], ["Тест 1", 60, 1], ["Без указанных участников", 10, 1], ["Тест 2", 5, 1],
  ]);
  expect(groups.reduce((total, g) => total + g.minutes, 0)).toBe(145);
});
