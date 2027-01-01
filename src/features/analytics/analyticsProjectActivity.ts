import type {
  AnalyticsCategorySummaryNode,
  AnalyticsCommentedTaskItem,
  AnalyticsProjectSummaryItem,
} from "../../services/tauri/analytics";

export type AnalyticsProjectStatusFilter =
  | "all"
  | "active"
  | "done"
  | "finished";

export type AnalyticsProjectSortMode = "time-desc" | "tasks-desc" | "recent";

export type AnalyticsProjectCommentGroup = {
  projectCommentsByLabel: Map<string, AnalyticsCommentedTaskItem[]>;
  projectlessCommentsByCategoryId: Map<string, AnalyticsCommentedTaskItem[]>;
};

export function filterAndSortProjectSummaries(
  projects: AnalyticsProjectSummaryItem[],
  options: {
    searchQuery: string;
    statusFilter: AnalyticsProjectStatusFilter;
    sortMode: AnalyticsProjectSortMode;
  },
) {
  const normalizedQuery = options.searchQuery.trim().toLowerCase();

  return projects
    .filter((project) => {
      const matchesQuery =
        normalizedQuery.length === 0 ||
        project.label.toLowerCase().includes(normalizedQuery) ||
        (project.note ?? "").toLowerCase().includes(normalizedQuery) ||
        project.categoryBreakdown.some((category) =>
          category.label.toLowerCase().includes(normalizedQuery),
        );
      const matchesStatus =
        options.statusFilter === "all" ||
        (options.statusFilter === "active" && !project.isDone) ||
        (options.statusFilter === "done" && project.isDone) ||
        (options.statusFilter === "finished" && project.finishedInPeriod);

      return matchesQuery && matchesStatus;
    })
    .slice()
    .sort((left, right) => {
      if (options.sortMode === "tasks-desc") {
        return right.taskCount - left.taskCount || compareProjectLabels(left, right);
      }

      if (options.sortMode === "recent") {
        return compareNullableDates(right.endDate, left.endDate) || compareProjectLabels(left, right);
      }

      return right.totalMinutes - left.totalMinutes || compareProjectLabels(left, right);
    });
}

export function groupProjectActivityComments(
  comments: AnalyticsCommentedTaskItem[],
): AnalyticsProjectCommentGroup {
  const projectCommentsByLabel = new Map<string, AnalyticsCommentedTaskItem[]>();
  const projectlessCommentsByCategoryId = new Map<
    string,
    AnalyticsCommentedTaskItem[]
  >();

  for (const comment of comments) {
    if (comment.projectLabel) {
      const existing = projectCommentsByLabel.get(comment.projectLabel) ?? [];
      projectCommentsByLabel.set(comment.projectLabel, [...existing, comment]);
      continue;
    }

    const existing = projectlessCommentsByCategoryId.get(comment.categoryId) ?? [];
    projectlessCommentsByCategoryId.set(comment.categoryId, [...existing, comment]);
  }

  for (const [categoryId, categoryComments] of projectlessCommentsByCategoryId) {
    projectlessCommentsByCategoryId.set(
      categoryId,
      categoryComments.slice().sort(compareCommentsNewestFirst),
    );
  }

  return {
    projectCommentsByLabel,
    projectlessCommentsByCategoryId,
  };
}

export function getProjectCategoryComments(
  projectCommentsByLabel: Map<string, AnalyticsCommentedTaskItem[]>,
  projectLabel: string,
  categoryId: string,
) {
  return (projectCommentsByLabel.get(projectLabel) ?? []).filter(
    (comment) => comment.categoryId === categoryId,
  );
}

export function getProjectlessCategoryComments(
  projectlessCommentsByCategoryId: Map<string, AnalyticsCommentedTaskItem[]>,
  categoryId: string,
) {
  return projectlessCommentsByCategoryId.get(categoryId) ?? [];
}

export function getProjectlessBranchComments(
  commentsByCategoryId: Map<string, AnalyticsCommentedTaskItem[]>,
  node: AnalyticsCategorySummaryNode,
): AnalyticsCommentedTaskItem[] {
  const matching = getProjectlessCategoryComments(commentsByCategoryId, node.categoryId);
  const nested = node.children.flatMap((child) => getProjectlessBranchComments(commentsByCategoryId, child));
  return [...matching, ...nested].sort(compareCommentsNewestFirst);
}

function compareProjectLabels(
  left: AnalyticsProjectSummaryItem,
  right: AnalyticsProjectSummaryItem,
) {
  return left.label.localeCompare(right.label);
}

function compareNullableDates(leftDate: string | null, rightDate: string | null) {
  return (leftDate ?? "").localeCompare(rightDate ?? "");
}

function compareCommentsNewestFirst(
  left: AnalyticsCommentedTaskItem,
  right: AnalyticsCommentedTaskItem,
) {
  return right.date.localeCompare(left.date) || Number(right.taskId) - Number(left.taskId);
}
