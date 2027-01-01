import { describe, expect, it } from "vitest";
import { newTaskDurationError } from "../../../src/utils/dailyTime";
import {
  formatTaskEntryDate,
  parseTaskDurationToMinutes,
} from "../../../src/features/task-manager/taskManagerFormatting";

describe("taskManagerFormatting", () => {
  it("formats task entry dates into compact russian form", () => {
    expect(formatTaskEntryDate("2026-03-13")).toBe("13мар 2026");
    expect(formatTaskEntryDate("bad-date")).toBe("bad-date");
  });

  it("parses plain minutes and hours.minutes inputs", () => {
    expect(parseTaskDurationToMinutes("90")).toBe(90);
    expect(parseTaskDurationToMinutes("1.30")).toBe(90);
    expect(parseTaskDurationToMinutes(" 2.05 ")).toBe(125);
  });

  it("rejects invalid duration strings", () => {
    expect(parseTaskDurationToMinutes("")).toBeNull();
    expect(parseTaskDurationToMinutes("1.")).toBeNull();
    expect(parseTaskDurationToMinutes("1.2.3")).toBeNull();
    expect(parseTaskDurationToMinutes("abc")).toBeNull();
  });

  it("reports the remaining capacity of the selected day", () => {
    expect(newTaskDurationError(30, 1410)).toBeNull();
    expect(newTaskDurationError(31, 1410)).toContain("0ч 30мин");
    expect(newTaskDurationError(1, 4665)).toContain("0ч 00мин");
    expect(newTaskDurationError(1440, 0)).toBeNull();
    expect(newTaskDurationError(0, 0)).toContain("больше нуля");
  });
});
