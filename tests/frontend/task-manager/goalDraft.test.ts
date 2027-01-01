import { describe, expect, it } from "vitest";
import {
  applyProjectToGoalDraft,
  clearGoalDraft,
  emptyGoalDraft,
  goalDraftSelection,
  loadGoalDraft,
  removeGoalFromDraft,
  resetGoalDraft,
  toggleGoalInDraft,
} from "../../../src/features/task-manager/GoalPicker";

describe("goal draft suggestions", () => {
  it("substitutes suggestions when the project changes and keeps manual labels", () => {
    let state = emptyGoalDraft();
    state = toggleGoalInDraft(state, "9"); // manual
    state = applyProjectToGoalDraft(state, "1", ["5", "6"]);
    expect(goalDraftSelection(state)).toEqual(["9", "5", "6"]);
    state = applyProjectToGoalDraft(state, "2", ["7"]);
    expect(goalDraftSelection(state)).toEqual(["9", "7"]);
  });

  it("remembers a dismissed suggestion when the same project is selected again", () => {
    let state = emptyGoalDraft();
    state = applyProjectToGoalDraft(state, "1", ["5", "6"]);
    state = removeGoalFromDraft(state, "5");
    expect(goalDraftSelection(state)).toEqual(["6"]);
    state = applyProjectToGoalDraft(state, "2", ["7"]);
    state = applyProjectToGoalDraft(state, "1", ["5", "6"]);
    expect(goalDraftSelection(state)).toEqual(["6"]);
  });

  it("clears suggestions when the project is cleared", () => {
    let state = emptyGoalDraft();
    state = toggleGoalInDraft(state, "9");
    state = applyProjectToGoalDraft(state, "1", ["5"]);
    state = applyProjectToGoalDraft(state, null, []);
    expect(goalDraftSelection(state)).toEqual(["9"]);
  });

  it("clears all visible goals and marks suggestions dismissed", () => {
    let state = emptyGoalDraft();
    state = toggleGoalInDraft(state, "9");
    state = applyProjectToGoalDraft(state, "1", ["5"]);
    state = clearGoalDraft(state);
    expect(goalDraftSelection(state)).toEqual([]);
    state = applyProjectToGoalDraft(state, "1", ["5"]);
    expect(goalDraftSelection(state)).toEqual([]);
  });

  it("resets everything including remembered refusals", () => {
    let state = applyProjectToGoalDraft(emptyGoalDraft(), "1", ["5"]);
    state = removeGoalFromDraft(state, "5");
    state = resetGoalDraft();
    state = applyProjectToGoalDraft(state, "1", ["5"]);
    expect(goalDraftSelection(state)).toEqual(["5"]);
  });

  it("loads saved links as manual without auto suggestions", () => {
    const state = loadGoalDraft(["3", "4"]);
    expect(goalDraftSelection(state)).toEqual(["3", "4"]);
    expect(state.auto).toEqual([]);
    const afterProject = applyProjectToGoalDraft(state, "1", ["5"]);
    expect(goalDraftSelection(afterProject)).toEqual(["3", "4", "5"]);
  });
});
