import type { TaskCategorySelection } from "./TaskCategoryField";
import type { TaskProjectSelection } from "./TaskProjectField";
import type { GoalDraftState } from "./GoalPicker";

export type TaskDraftState = {
  categorySelection: TaskCategorySelection | null;
  projectSelection: TaskProjectSelection | null;
  shouldEndProject: boolean;
  durationInput: string;
  noteInput: string;
  goalDraft: GoalDraftState;
};

export function applyTaskCategorySelection(
  state: TaskDraftState,
  selection: TaskCategorySelection,
): TaskDraftState {
  const keepProject = state.projectSelection?.allowedCategoryIds?.includes(selection.pathIds[0]);
  if (keepProject) {
    return { ...state, categorySelection: selection };
  }
  // Changing the category clears the project and its auto-suggested goals.
  // Manual goal labels stay visible until save or explicit reset.
  return {
    ...state,
    categorySelection: selection,
    projectSelection: null,
    shouldEndProject: false,
    goalDraft: { ...state.goalDraft, auto: [], autoProjectId: null },
  };
}

export function applyTaskProjectSelection(
  state: TaskDraftState,
  selection: TaskProjectSelection | null,
): TaskDraftState {
  return {
    ...state,
    projectSelection: selection,
    shouldEndProject: false,
  };
}

export function resetTaskDraftAfterSuccessfulSave(
  state: TaskDraftState,
): TaskDraftState {
  return {
    ...state,
    projectSelection: null,
    durationInput: "",
    noteInput: "",
    shouldEndProject: false,
    goalDraft: { manual: [], auto: [], dismissedByProject: {}, autoProjectId: null },
  };
}
