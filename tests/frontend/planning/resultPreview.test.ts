import { expect, it } from "vitest";
import { latestPreview, localFactDate, type PreviewState } from "../../../src/features/planning/resultPreview";
import type { ResultAddInput, ResultPreview } from "../../../src/services/tauri/goals";

it("keeps the latest date and discards late answers after clearing", async () => {
  const input: ResultAddInput = { goalId: "7", value: "5,00", operation: "add", factDate: "2026-03-09" };
  const pending: Array<(preview: ResultPreview) => void> = [];
  const states: (PreviewState | null)[] = [];
  const request = latestPreview(() => new Promise(resolve => pending.push(resolve)), state => states.push(state));
  const first = request(input);
  const second = request({ ...input, factDate: "2026-03-10" });
  const value = { currentValue: "80.00", normalizedValue: "5.00", nextValue: "85.00", laterSet: false, revision: 1 };
  pending[1](value);
  await second;
  pending[0]({ ...value, nextValue: "80.00", laterSet: true });
  await first;
  expect(states[states.length - 1]?.preview?.nextValue).toBe("85.00");
  const third = request(input);
  await request(null);
  pending[2](value);
  await third;
  expect(states[states.length - 1]).toBeNull();
});

it("uses the local calendar at both ends of a day", () => {
  for (const hour of [0, 23]) expect(localFactDate(new Date(2027, 1, 1, hour, 59))).toBe("2027-02-01");
});
