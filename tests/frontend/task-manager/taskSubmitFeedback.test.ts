import { describe, expect, it } from "vitest";
import { describeTaskSaveError, isRepeatedEmptySubmit } from "../../../src/features/task-manager/taskSubmitFeedback";

describe("task submission feedback", () => {
  it("keeps the success message on a rapid second empty submit without blocking a new draft", () => {
    expect(isRepeatedEmptySubmit(1000, 1050, false)).toBe(true);
    expect(isRepeatedEmptySubmit(1000, 1050, true)).toBe(false);
    expect(isRepeatedEmptySubmit(1000, 1500, false)).toBe(false);
    expect(isRepeatedEmptySubmit(null, 50, false)).toBe(false);
  });

  it("explains a damaged catalog without exposing a file path and preserves domain errors", () => {
    const detail = describeTaskSaveError("failed to parse task category file at /private/path: invalid JSON");
    expect(detail).toContain("справочник");
    expect(detail).not.toContain("/private/path");
    expect(describeTaskSaveError("Доступно 10 минут")).toBe("Доступно 10 минут");
  });
});
