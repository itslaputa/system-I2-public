import { invoke } from "@tauri-apps/api/core";

export type GoalStep = {
  id: string;
  title: string;
  position: number;
  done: boolean;
};

export type GoalResult = {
  id: string;
  goalId: string;
  factDate: string;
  operation: "add" | "set";
  amount: string;
  projectId: string | null;
  projectLabel: string | null;
  note: string | null;
  author: string;
  createdAt: string;
  voidedAt: string | null;
  voidReason: string | null;
};

export type GoalHistoryItem = {
  revision: number;
  eventKind: string;
  author: string;
  createdAt: string;
  change: Record<string, unknown>;
};

export type GoalLinkedProject = {
  projectId: string;
  label: string;
  isDone: boolean;
  minutes: number;
  resultContribution: string;
  hasResultContribution: boolean;
};

export type GoalCard = {
  id: string;
  title: string;
  directionId: string | null;
  motivation: string | null;
  notes: string | null;
  dueDate: string;
  kind: "number" | "steps" | "minutes";
  unit: string | null;
  scale: number;
  startValue: string | null;
  targetValue: string | null;
  state: "open" | "closed";
  archivedAt: string | null;
  revision: number;
  createdAt: string;
  updatedAt: string;
  currentValue: string | null;
  currentMinutes: number | null;
  progressPercent: number;
  achieved: boolean;
  status: "active" | "overdue" | "achieved" | "closed" | "archived";
  daysLeft: number;
  linkedMinutes: number;
  linkedRecordCount: number;
  lastActivityDate: string | null;
  projectIds: string[];
  stepsTotal: number;
  stepsDone: number;
  steps: GoalStep[];
};

export type PlanningComment = {
  id: string;
  goalId: string | null;
  periodId: string | null;
  section: "goal" | "plan" | "progress" | "report";
  author: "user" | "agent";
  body: string;
  createdAt: string;
};

export type GoalDetail = GoalCard & {
  results: GoalResult[];
  projects: GoalLinkedProject[];
  comments: PlanningComment[];
  history: GoalHistoryItem[];
};

export type GoalRecordItem = {
  taskId: string;
  taskDate: string;
  durationMinutes: number;
  categoryId: string;
  categoryLabel: string;
  projectId: string | null;
  projectLabel: string | null;
  note: string | null;
};

export type GoalRecordPage = {
  items: GoalRecordItem[];
  totalMinutes: number;
  totalCount: number;
  nextCursor: string | null;
};

export type GoalListResult = {
  items: GoalCard[];
  today: string;
};

export type GoalCreateInput = {
  title: string;
  directionId?: string | null;
  motivation?: string | null;
  notes?: string | null;
  dueDate: string;
  kind: "number" | "steps" | "minutes";
  unit?: string | null;
  scale?: number | null;
  startValue?: string | null;
  targetValue?: string | null;
  steps?: Array<{ title: string; done?: boolean }>;
};

export type GoalUpdateInput = {
  goalId: string;
  expectedRevision?: number;
  title?: string;
  directionId?: string | null;
  motivation?: string | null;
  notes?: string | null;
  dueDate?: string;
};

export type GoalStateInput = {
  goalId: string;
  action: "close" | "reopen" | "archive" | "restore";
  expectedRevision?: number;
};

export type StepSaveItem = {
  id?: string | null;
  title: string;
  done?: boolean;
  removed?: boolean;
};

export type StepsSaveInput = {
  goalId: string;
  expectedRevision?: number;
  steps: StepSaveItem[];
};

export type ResultAddInput = {
  requestId?: string;
  goalId: string;
  expectedRevision?: number;
  operation: "add" | "set";
  value: string;
  factDate: string;
  projectId?: string | null;
  note?: string | null;
  author?: string;
};

export type ResultReplacementInput = {
  operation: "add" | "set";
  value: string;
  factDate?: string;
  projectId?: string | null;
  note?: string | null;
};

export type ResultVoidInput = {
  requestId?: string;
  goalId: string;
  resultId: string;
  reason: string;
  expectedRevision?: number;
  replacement?: ResultReplacementInput;
  author?: string;
};

export type SetGoalLinksInput = {
  requestId?: string;
  targetId: string;
  goalIds: string[];
  previousGoalIds?: string[];
};

export function loadPlanningGoals(input?: { includeArchived?: boolean; status?: string }) {
  return invoke<GoalListResult>("load_planning_goals", { input: input ?? null });
}

export function loadPlanningGoal(input: { goalId: string }) {
  return invoke<GoalDetail>("load_planning_goal", { input });
}

export function loadPlanningGoalRecords(input: {
  goalId: string;
  fromDate?: string | null;
  toDate?: string | null;
  limit?: number;
  cursor?: string | null;
}) {
  return invoke<GoalRecordPage>("load_planning_goal_records", { input });
}

export function loadPlanningGoalHistory(input: { goalId: string; limit?: number; cursor?: string | null }) {
  return invoke<GoalHistoryItem[]>("load_planning_goal_history", { input });
}

export function loadPlanningProjectGoals(input: { projectId: string }) {
  return invoke<string[]>("load_planning_project_goals", { input });
}

export function createPlanningGoal(input: GoalCreateInput) {
  return invoke<GoalDetail>("create_planning_goal", { input });
}

export function updatePlanningGoal(input: GoalUpdateInput) {
  return invoke<GoalDetail>("update_planning_goal", { input });
}

export function setPlanningGoalState(input: GoalStateInput) {
  return invoke<GoalDetail>("set_planning_goal_state", { input });
}

export function savePlanningGoalSteps(input: StepsSaveInput) {
  return invoke<GoalDetail>("save_planning_goal_steps", { input });
}

export function addPlanningGoalResult(input: ResultAddInput) {
  return invoke<GoalDetail>("add_planning_goal_result", { input });
}

export function voidPlanningGoalResult(input: ResultVoidInput) {
  return invoke<GoalDetail>("void_planning_goal_result", { input });
}

export function setPlanningProjectGoals(input: SetGoalLinksInput) {
  return invoke<{ goalIds: string[] }>("set_planning_project_goals", { input });
}

export function setPlanningTaskGoals(input: SetGoalLinksInput) {
  return invoke<{ goalIds: string[] }>("set_planning_task_goals", { input });
}

export type ResultPreview = {
  revision: number;
  currentValue: string;
  nextValue: string;
  normalizedValue: string;
  laterSet: boolean;
};

export function previewPlanningGoalResult(input: ResultAddInput) {
  return invoke<ResultPreview>("preview_planning_goal_result", { input });
}
