import { invoke } from "@tauri-apps/api/core";

export type AnalyticsDashboardInput = {
  startDate: string;
  endDate: string;
};

export type AnalyticsProjectPeriodItem = {
  projectId: string;
  label: string;
  totalMinutes: number;
  finishedInPeriod: boolean;
};

export type AnalyticsProjectSummaryItem = {
  projectId: string;
  label: string;
  totalMinutes: number;
  taskCount: number;
  startDate: string | null;
  endDate: string | null;
  isDone: boolean;
  finishedInPeriod: boolean;
  note: string | null;
  categoryBreakdown: AnalyticsProjectCategoryBreakdownItem[];
};

export type AnalyticsProjectCategoryBreakdownItem = {
  categoryId: string;
  label: string;
  totalMinutes: number;
  taskCount: number;
};

export type AnalyticsCategorySummaryNode = {
  categoryId: string;
  label: string;
  totalMinutes: number;
  taskCount: number;
  projects: AnalyticsProjectPeriodItem[];
  children: AnalyticsCategorySummaryNode[];
};

export type AnalyticsRootShareItem = {
  categoryId: string;
  label: string;
  totalMinutes: number;
};

export type AnalyticsDailyPoint = {
  date: string;
  totalMinutes: number;
  taskCount: number;
  categoryBreakdown: AnalyticsDailyCategorySlice[];
  projectBreakdown: AnalyticsDailyProjectSlice[];
};

export type AnalyticsDailyCategorySlice = {
  categoryId: string;
  label: string;
  totalMinutes: number;
};

export type AnalyticsDailyProjectSlice = {
  projectId: string | null;
  label: string;
  totalMinutes: number;
  taskCount: number;
};

export type AnalyticsCommentedTaskItem = {
  taskId: string;
  date: string;
  categoryId: string;
  categoryLabel: string;
  projectLabel: string | null;
  timeLength: number;
  note: string;
};

export type AnalyticsDailyChartKind = "bar" | "line";

export type AnalyticsTrendMode = "week" | "month" | "year" | "custom";

export type AnalyticsTrendPoint = {
  label: string;
  startDate: string;
  endDate: string;
  totalMinutes: number;
  isCurrent: boolean;
};

export type AnalyticsTrendSeries = {
  seriesId: string;
  label: string;
  points: AnalyticsTrendPoint[];
};

export type AnalyticsTrendComparison = {
  mode: AnalyticsTrendMode;
  total: AnalyticsTrendSeries;
  categories: AnalyticsTrendSeries[];
};

export type AnalyticsRelationshipInteractionSlice = {
  interactionTypeId: string;
  label: string;
  totalMinutes: number;
  taskCount: number;
};

export type AnalyticsPersonInteractionSlice = {
  interactionTypeId: string;
  label: string;
  totalMinutes: number;
  taskCount: number;
};

export type AnalyticsRelationshipPersonEngagement = {
  personId: string;
  name: string;
  relationshipTypeLabel: string;
  sessions: number;
  lastDate: string | null;
  /** Shared time: every task the person took part in counts fully here. */
  totalMinutes: number;
  interactionBreakdown: AnalyticsPersonInteractionSlice[];
};

export type AnalyticsRelationshipRecord = {
  taskId: string;
  date: string;
  minutes: number;
  personIds: string[];
  interactionLabel: string | null;
};

export type AnalyticsRelationshipSummary = {
  records: AnalyticsRelationshipRecord[];
  totalMinutes: number;
  taskCount: number;
  structuredCount: number;
  legacyCount: number;
  interactionBreakdown: AnalyticsRelationshipInteractionSlice[];
  peopleEngagement: AnalyticsRelationshipPersonEngagement[];
};

export type AnalyticsDashboardData = {
  startDate: string;
  endDate: string;
  totalMinutes: number;
  categorySummaries: AnalyticsCategorySummaryNode[];
  projectSummaries: AnalyticsProjectSummaryItem[];
  rootShareItems: AnalyticsRootShareItem[];
  dailySeries: AnalyticsDailyPoint[];
  commentedTasks: AnalyticsCommentedTaskItem[];
  dailyChartKind: AnalyticsDailyChartKind;
  trendComparison: AnalyticsTrendComparison;
  relationship: AnalyticsRelationshipSummary;
};

export function loadAnalyticsDashboard(input: AnalyticsDashboardInput) {
  return invoke<AnalyticsDashboardData>("load_analytics_dashboard", {
    input,
  });
}

export type TimeGroupBy = "day" | "category" | "project" | "projectType" | "action";
export type TimeFilterBy = "categoryId" | "projectId" | "projectTypeId" | "actionId";

export type TimeBreakdownInput = {
  fromDate: string;
  toDate: string;
  groupBy?: TimeGroupBy;
} & Partial<Record<TimeFilterBy, string>>;

export type TimeBreakdownReport = {
  totalMinutes: number;
  recordCount: number;
  groups: {
    key: string | null;
    label: string;
    totalMinutes: number;
    recordCount: number;
  }[];
  filterOptions: Record<
    "categories" | "projects" | "projectTypes" | "actions",
    Record<string, string>
  >;
  records: {
    taskId: string;
    taskDate: string;
    durationMinutes: number;
    categoryId: string;
    categoryLabel: string;
    projectId: string | null;
    projectLabel: string | null;
    projectTypeId: string | null;
    projectTypeLabel: string | null;
    actionId: string | null;
    actionLabel: string | null;
    recordedAtCapture: boolean | null;
    note: string | null;
  }[];
};

export function loadProjectTimeBreakdown(input: TimeBreakdownInput) {
  return invoke<TimeBreakdownReport>("load_project_time_breakdown", { input });
}
