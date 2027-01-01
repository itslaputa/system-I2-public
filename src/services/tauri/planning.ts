import { invoke } from "@tauri-apps/api/core";

export type PlanningItem = {
  id: string;
  kind: "priority" | "task";
  title: string;
  dueDate: string | null;
  done: boolean;
  position: number;
};

export type ExclusionItem = { kind: "category" | "project"; referenceId: string };
export type WeightItem = { kind: "weekday" | "date"; dayKey: string; weight: number };

export type PlanningTarget = {
  id: string;
  periodId: string;
  title: string;
  mode: "minimum" | "maximum" | "reference";
  targetMinutes: number;
  categoryId: string | null;
  isGroup: boolean;
  position: number;
  notes: string | null;
  unresolvedRule: string | null;
  members: string[];
  exclusions: ExclusionItem[];
  weights: WeightItem[];
};

export type PlanningPeriodSummary = {
  id: string;
  title: string;
  startDate: string;
  endDateExclusive: string;
  endDate: string;
  calendarDays: number;
  calendarMinutes: number;
  availableMinutes: number | null;
  effectiveAvailableMinutes: number;
  reservedMinutes: number;
  locked: boolean;
  archivedAt: string | null;
  revision: number;
  status: "upcoming" | "active" | "ended" | "archived";
  reportStatus: "draft" | "needs_report" | "saved";
  latestReportVersion: number | null;
  elapsedDays: number;
  progressPercent: number;
  today: string;
};

export type ReportDraft = {
  periodId: string;
  revision: number;
  successes: string | null;
  obstacles: string | null;
  nextSteps: string | null;
  author: string;
  updatedAt: string;
};

export type PlanningPeriodDetail = PlanningPeriodSummary & {
  focus: string | null;
  notes: string | null;
  createdAt: string;
  updatedAt: string;
  items: PlanningItem[];
  targets: PlanningTarget[];
  comments: Array<{
    id: string;
    goalId: string | null;
    periodId: string | null;
    section: string;
    author: string;
    body: string;
    createdAt: string;
  }>;
  draft: ReportDraft | null;
};

export type ItemInput = {
  id?: string | null;
  kind: "priority" | "task";
  title: string;
  dueDate?: string | null;
  done?: boolean;
};

export type TargetInput = {
  id?: string | null;
  title: string;
  mode: "minimum" | "maximum" | "reference";
  targetMinutes: number;
  categoryId?: string | null;
  notes?: string | null;
  unresolvedRule?: string | null;
  members?: string[];
  exclusions?: ExclusionItem[];
  weights?: WeightItem[];
};

export type PeriodCreateInput = {
  title: string;
  startDate: string;
  endDate: string;
  focus?: string | null;
  notes?: string | null;
  availableMinutes?: number | null;
  reservedMinutes?: number | null;
  items?: ItemInput[];
  targets?: TargetInput[];
};

export type PeriodUpdateInput = {
  periodId: string;
  expectedRevision?: number;
  title?: string;
  startDate?: string;
  endDate?: string;
  focus?: string | null;
  notes?: string | null;
  availableMinutes?: number | null;
  reservedMinutes?: number;
  items?: ItemInput[];
  targets?: TargetInput[];
};

export type ProgressRow = {
  targetId: string;
  title: string;
  mode: "minimum" | "maximum" | "reference";
  categoryId: string | null;
  isGroup: boolean;
  members: string[];
  targetMinutes: number;
  factMinutes: number;
  todayFactMinutes: number;
  expectedMinutes: number;
  deviationMinutes: number;
  remainingMinutes: number;
  unusedLimitMinutes: number | null;
  forecastMinutes: number | null;
  forecastAvailable: boolean;
  forecastReason: string | null;
  averageRequiredPerDay: number | null;
  nextDayRequiredMinutes: number | null;
  futurePositiveDays: number;
  weightTotal: number;
  weightElapsed: number;
  weightFuture: number;
  status: string;
  statusText: string;
  percentOfPlan: number | null;
  plannedSharePercent: number | null;
  factSharePercent: number | null;
  lastRecordDate: string | null;
  daysWithoutRecords: number;
  customSchedule: boolean;
  notes: string | null;
  unresolvedRule: string | null;
  includedRule: string | null;
  exclusions: ExclusionItem[];
  incomplete: boolean;
  warnings: Array<{ code: string; message?: string; messages?: string[] }>;
  series: Array<{
    date: string;
    weight: number;
    dailyExpectedMinutes: number;
    expectedCumulativeMinutes: number;
    dailyActualMinutes: number;
    actualCumulativeMinutes: number;
    forecastCumulativeMinutes: number | null;
  }>;
};

export type ProgressDocument = {
  periodId: string;
  title: string;
  startDate: string;
  endDate: string;
  endDateExclusive: string;
  today: string;
  throughDate: string | null;
  includeToday: boolean;
  includesIncompleteDay: boolean;
  sliceDays: number;
  calendarDays: number;
  elapsedDays: number;
  remainingDays: number;
  periodStatus: string;
  reportStatus: string;
  periodRevision: number;
  totalFactMinutes: number;
  todayFactMinutes: number;
  sliceFactMinutes: number;
  sliceRecordCount: number;
  outsideNormMinutes: number;
  outsideNormCount: number;
  budget: {
    calendarMinutes: number;
    availableMinutes: number | null;
    effectiveAvailableMinutes: number;
    reservedMinutes: number;
    committedMinutes: number;
    freeMinutes: number;
    deficitMinutes: number;
    maximumCeilingMinutes: number;
    partialFirstDay: boolean;
    factLabel: string;
  };
  dataProfile: {
    journalMinDate: string | null;
    journalMaxDate: string | null;
    sliceRecordCount: number;
    sliceFactMinutes: number;
    firstDayDate: string;
    firstDayFactMinutes: number;
    firstDayRecordCount: number;
    singleDaySlice: boolean;
  };
  rows: ProgressRow[];
  warnings: Array<{ code: string; message: string }>;
};

export type ProgressRecordItem = {
  taskId: string;
  taskDate: string;
  durationMinutes: number;
  categoryId: string;
  categoryLabel: string;
  projectId: string | null;
  projectLabel: string | null;
  note: string | null;
  goalIds: string[];
  outsideNorms: boolean;
};

export type ProgressRecordsPage = {
  items: ProgressRecordItem[];
  nextCursor: string | null;
  totalMinutes: number;
  totalCount: number;
  throughDate: string | null;
};

export type ReportVersionSummary = {
  version: number;
  createdAt: string;
  author: string;
  periodRevision: number;
  formatVersion: number;
  differsFromCurrent: boolean;
  currentTotalMinutes: number | null;
  snapshotTotalMinutes: number | null;
};

export type ReportDocument = {
  periodId: string;
  version: number | null;
  createdAt: string | null;
  author: string | null;
  periodRevision: number;
  formatVersion: number;
  previewToken: string | null;
  isFrozen: boolean;
  period: Record<string, unknown>;
  snapshot: Record<string, unknown>;
  draft: ReportDraft | null;
};

export function loadPlanningPeriods(input?: { includeArchived?: boolean }) {
  return invoke<PlanningPeriodSummary[]>("load_planning_periods", { input: input ?? null });
}

export function loadPlanningPeriod(input: { periodId: string }) {
  return invoke<PlanningPeriodDetail>("load_planning_period", { input });
}

export function createPlanningPeriod(input: PeriodCreateInput) {
  return invoke<PlanningPeriodDetail>("create_planning_period", { input });
}

export function updatePlanningPeriod(input: PeriodUpdateInput) {
  return invoke<PlanningPeriodDetail>("update_planning_period", { input });
}

export function archivePlanningPeriod(input: { periodId: string; archived: boolean; expectedRevision?: number }) {
  return invoke<PlanningPeriodDetail>("archive_planning_period", { input });
}

export function loadPlanningProgress(input: { periodId: string; throughDate?: string | null; includeToday?: boolean }) {
  return invoke<ProgressDocument>("load_planning_progress", { input });
}

export function loadPlanningProgressRecords(input: {
  periodId: string;
  throughDate?: string | null;
  includeToday?: boolean;
  targetId?: string | null;
  outsideOnly?: boolean;
  limit?: number;
  cursor?: string | null;
}) {
  return invoke<ProgressRecordsPage>("load_planning_progress_records", { input });
}

export function loadPlanningReport(input: { periodId: string; version?: number | null }) {
  return invoke<ReportDocument>("load_planning_report", { input });
}

export function loadPlanningReportVersions(input: { periodId: string }) {
  return invoke<ReportVersionSummary[]>("load_planning_report_versions", { input });
}

export function savePlanningReportDraft(input: {
  periodId: string;
  expectedRevision?: number;
  successes?: string | null;
  obstacles?: string | null;
  nextSteps?: string | null;
  author?: string;
}) {
  return invoke<ReportDraft>("save_planning_report_draft", { input });
}

export function finalizePlanningReport(input: {
  periodId: string;
  expectedRevision?: number;
  previewToken: string;
  author?: string;
}) {
  return invoke<ReportDocument>("finalize_planning_report", { input });
}

export function reopenPlanningReport(input: { periodId: string; expectedRevision?: number }) {
  return invoke<PlanningPeriodDetail>("reopen_planning_report", { input });
}

export function loadPlanningComments(input: {
  goalId?: string | null;
  periodId?: string | null;
  section?: string | null;
  limit?: number;
  cursor?: string | null;
}) {
  return invoke<Array<{
    id: string;
    goalId: string | null;
    periodId: string | null;
    section: string;
    author: string;
    body: string;
    createdAt: string;
  }>>("load_planning_comments", { input });
}

export function addPlanningComment(input: {
  goalId?: string | null;
  periodId?: string | null;
  section: "goal" | "plan" | "progress" | "report";
  body: string;
  author?: string;
}) {
  return invoke<{
    id: string;
    goalId: string | null;
    periodId: string | null;
    section: string;
    author: string;
    body: string;
    createdAt: string;
  }>("add_planning_comment", { input });
}
