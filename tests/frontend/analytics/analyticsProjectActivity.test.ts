import { describe, expect, it } from "vitest";
import type {
  AnalyticsCommentedTaskItem,
  AnalyticsProjectSummaryItem,
} from "../../../src/services/tauri/analytics";
import {
  filterAndSortProjectSummaries,
  getProjectCategoryComments,
  getProjectlessBranchComments,
  getProjectlessCategoryComments,
  groupProjectActivityComments,
} from "../../../src/features/analytics/analyticsProjectActivity";

function project(
  overrides: Partial<AnalyticsProjectSummaryItem>,
): AnalyticsProjectSummaryItem {
  return {
    projectId: "1",
    label: "System-I2",
    totalMinutes: 120,
    taskCount: 2,
    startDate: "2026-03-10",
    endDate: "2026-03-12",
    isDone: false,
    finishedInPeriod: false,
    note: null,
    categoryBreakdown: [
      {
        categoryId: "logic",
        label: "Логика",
        totalMinutes: 120,
        taskCount: 2,
      },
    ],
    ...overrides,
  };
}

function comment(
  overrides: Partial<AnalyticsCommentedTaskItem>,
): AnalyticsCommentedTaskItem {
  return {
    taskId: "1",
    date: "2026-03-12",
    categoryId: "logic",
    categoryLabel: "Логика",
    projectLabel: "System-I2",
    timeLength: 45,
    note: "Kept working through project view",
    ...overrides,
  };
}

describe("analytics project activity helpers", () => {
  it("retains historical relationship notes when the legacy branches are hidden", () => {
    const comments = [
      comment({ taskId: "4", projectLabel: null, categoryId: "old-meeting" }),
      comment({ taskId: "5", projectLabel: null, categoryId: "10036" }),
      comment({ taskId: "6", projectLabel: null, categoryId: "unrelated" }),
    ];
    const { projectlessCommentsByCategoryId } = groupProjectActivityComments(comments);
    const root = {
      categoryId: "10036", label: "Отношения", totalMinutes: 90, taskCount: 2, projects: [],
      children: [{
        categoryId: "old-meeting", label: "Старая встреча", totalMinutes: 45, taskCount: 1,
        projects: [], children: [],
      }],
    };
    expect(getProjectlessBranchComments(projectlessCommentsByCategoryId, root).map((item) => item.taskId))
      .toEqual(["5", "4"]);
  });

  it("filters projects by title, note, category, and status", () => {
    const projects = [
      project({ projectId: "1", label: "System-I2", note: "Desktop analytics" }),
      project({
        projectId: "2",
        label: "Book",
        isDone: true,
        finishedInPeriod: true,
        categoryBreakdown: [
          {
            categoryId: "routine",
            label: "Рутина",
            totalMinutes: 30,
            taskCount: 1,
          },
        ],
      }),
    ];

    expect(
      filterAndSortProjectSummaries(projects, {
        searchQuery: "analytics",
        statusFilter: "all",
        sortMode: "time-desc",
      }).map((item) => item.projectId),
    ).toEqual(["1"]);
    expect(
      filterAndSortProjectSummaries(projects, {
        searchQuery: "рутина",
        statusFilter: "finished",
        sortMode: "time-desc",
      }).map((item) => item.projectId),
    ).toEqual(["2"]);
  });

  it("sorts projects by time, task count, and recent activity", () => {
    const projects = [
      project({ projectId: "1", label: "Alpha", totalMinutes: 30, taskCount: 6 }),
      project({
        projectId: "2",
        label: "Beta",
        totalMinutes: 90,
        taskCount: 1,
        endDate: "2026-03-18",
      }),
    ];

    expect(
      filterAndSortProjectSummaries(projects, {
        searchQuery: "",
        statusFilter: "all",
        sortMode: "time-desc",
      }).map((item) => item.projectId),
    ).toEqual(["2", "1"]);
    expect(
      filterAndSortProjectSummaries(projects, {
        searchQuery: "",
        statusFilter: "all",
        sortMode: "tasks-desc",
      }).map((item) => item.projectId),
    ).toEqual(["1", "2"]);
    expect(
      filterAndSortProjectSummaries(projects, {
        searchQuery: "",
        statusFilter: "all",
        sortMode: "recent",
      }).map((item) => item.projectId),
    ).toEqual(["2", "1"]);
  });

  it("groups project comments by project label and projectless comments by category id", () => {
    const grouped = groupProjectActivityComments([
      comment({ taskId: "10", projectLabel: "System-I2", categoryLabel: "Логика" }),
      comment({
        taskId: "11",
        date: "2026-03-13",
        projectLabel: null,
        categoryId: "routine",
        categoryLabel: "Рутина",
      }),
      comment({
        taskId: "12",
        date: "2026-03-12",
        projectLabel: null,
        categoryId: "routine",
        categoryLabel: "Рутина",
      }),
    ]);

    expect(
      getProjectCategoryComments(
        grouped.projectCommentsByLabel,
        "System-I2",
        "logic",
      ).map((item) => item.taskId),
    ).toEqual(["10"]);
    expect(
      getProjectlessCategoryComments(
        grouped.projectlessCommentsByCategoryId,
        "routine",
      ).map((item) => item.taskId),
    ).toEqual(["11", "12"]);
  });
});
