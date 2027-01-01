import { describe, expect, it } from "vitest";
import {
  applyTaskCategorySelection,
  applyTaskProjectSelection,
  resetTaskDraftAfterSuccessfulSave,
  type TaskDraftState,
} from "../../../src/features/task-manager/taskDraftState";

const logicCategory = {
  id: "logic-books",
  pathIds: ["logic", "logic-books"],
  pathLabels: ["Логика", "Книги"],
  displayPath: "Логика / Книги",
};

const foodCategory = {
  id: "health-food",
  pathIds: ["health", "health-food"],
  pathLabels: ["Здоровье", "Еда"],
  displayPath: "Здоровье / Еда",
};

const bookProject = {
  id: "42",
  label: "Some book",
  projectCategoryId: "book",
};

function createDraftState(): TaskDraftState {
  return {
    categorySelection: logicCategory,
    projectSelection: bookProject,
    shouldEndProject: true,
    durationInput: "45",
    noteInput: "read chapter",
    goalDraft: { manual: [], auto: [], dismissedByProject: {}, autoProjectId: null },
  };
}

describe("taskDraftState", () => {
  it("preserves a project when switching between its two allowed roots", () => {
    const state = { ...createDraftState(), projectSelection: {
      ...bookProject, allowedCategoryIds: ["logic", "health"],
    }};
    const next = applyTaskCategorySelection(state, foodCategory);
    expect(next.projectSelection).toBe(state.projectSelection);
  });

  it("clears project state when the task category changes", () => {
    const nextState = applyTaskCategorySelection(createDraftState(), foodCategory);

    expect(nextState).toMatchObject({
      categorySelection: foodCategory,
      projectSelection: null,
      shouldEndProject: false,
      durationInput: "45",
      noteInput: "read chapter",
    });
    expect(nextState.goalDraft.auto).toEqual([]);
  });

  it("clears the closing flag when a project is changed or cleared", () => {
    const nextProject = {
      id: "7",
      label: "Course",
      projectCategoryId: null,
    };

    expect(
      applyTaskProjectSelection(createDraftState(), nextProject).shouldEndProject,
    ).toBe(false);
    expect(applyTaskProjectSelection(createDraftState(), null)).toMatchObject({
      projectSelection: null,
      shouldEndProject: false,
    });
  });

  it("clears project state after a successful task save", () => {
    const nextState = resetTaskDraftAfterSuccessfulSave(createDraftState());

    expect(nextState).toMatchObject({
      categorySelection: logicCategory,
      projectSelection: null,
      durationInput: "",
      noteInput: "",
      shouldEndProject: false,
    });
  });
});
