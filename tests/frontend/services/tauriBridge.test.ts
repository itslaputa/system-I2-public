import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  addTaskProject,
  setTaskProjectCategory,
  setTaskProjectNote,
} from "../../../src/services/tauri/taskProjects";
import {
  loadProjectCategoryList,
  saveProjectCategoryList,
} from "../../../src/services/tauri/projectCategories";
import {
  createRuntimeBundleBackup,
  createRuntimeBundleBackupAtPath,
  exportRuntimeExcelToDesktop,
  exportRuntimeExcelToPath,
} from "../../../src/services/tauri/runtime";
import { updateTaskRecord } from "../../../src/services/tauri/taskRecords";
import {
  addRelationshipPerson,
  addRelationshipType,
  deleteRelationshipPerson,
  deleteRelationshipType,
  loadActiveInteractionTypes,
  loadActiveRelationshipPeople,
  loadRelationshipPeopleList,
  loadRelationshipTypeList,
  setRelationshipPersonArchived,
  setRelationshipTypeArchived,
  updateRelationshipPerson,
  updateRelationshipType,
} from "../../../src/services/tauri/relationships";
import { loadStorageInspectorSnapshot } from "../../../src/services/tauri/storageInspector";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

describe("Tauri service bridge", () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
  });

  it("sends project category id when creating a project", async () => {
    vi.mocked(invoke).mockResolvedValue({
      id: "1",
      label: "Project",
      project_category_id: "book",
      sum_time_length: 0,
      start_date: null,
      end_date: null,
      is_done: false,
      note: null,
      tasks: [],
    });

    await addTaskProject({ label: "Project", projectCategoryId: "book" });

    expect(invoke).toHaveBeenCalledWith("add_task_project", {
      input: { label: "Project", projectCategoryId: "book" },
    });
  });

  it("bridges project category updates including no-type fallback", async () => {
    vi.mocked(invoke).mockResolvedValue(undefined);

    await setTaskProjectCategory("12", null);

    expect(invoke).toHaveBeenCalledWith("set_task_project_category", {
      projectId: "12",
      projectCategoryId: null,
    });
  });

  it("bridges project note updates with nullable notes", async () => {
    vi.mocked(invoke).mockResolvedValue(undefined);

    await setTaskProjectNote("12", "Stopped after chapter 3");

    expect(invoke).toHaveBeenCalledWith("set_task_project_note", {
      projectId: "12",
      note: "Stopped after chapter 3",
    });
  });

  it("bridges project category list load and save commands", async () => {
    const categories = [{ id: "book", label: "Книга", order: 0 }];
    vi.mocked(invoke).mockResolvedValueOnce(categories).mockResolvedValueOnce(undefined);

    await expect(loadProjectCategoryList()).resolves.toEqual(categories);
    await saveProjectCategoryList(categories);

    expect(invoke).toHaveBeenNthCalledWith(1, "load_project_category_list");
    expect(invoke).toHaveBeenNthCalledWith(2, "save_project_category_list", {
      categories,
    });
  });

  it("bridges runtime backup creation command", async () => {
    vi.mocked(invoke).mockResolvedValue({
      backupPath: "System-I2-runtime-backup.zip",
    });

    await expect(createRuntimeBundleBackup()).resolves.toEqual({
      backupPath: "System-I2-runtime-backup.zip",
    });

    expect(invoke).toHaveBeenCalledWith("create_runtime_bundle_backup");
  });

  it("bridges runtime backup creation to a selected path", async () => {
    vi.mocked(invoke).mockResolvedValue({
      backupPath: "/tmp/System-I2-runtime-backup.zip",
    });

    await expect(
      createRuntimeBundleBackupAtPath({
        targetPath: "/tmp/System-I2-runtime-backup.zip",
      }),
    ).resolves.toEqual({
      backupPath: "/tmp/System-I2-runtime-backup.zip",
    });

    expect(invoke).toHaveBeenCalledWith("create_runtime_bundle_backup_at_path", {
      input: { targetPath: "/tmp/System-I2-runtime-backup.zip" },
    });
  });

  it("bridges runtime Excel export command", async () => {
    vi.mocked(invoke).mockResolvedValue({
      exportPath: "System-I2-runtime-export.xlsx",
    });

    await expect(exportRuntimeExcelToDesktop()).resolves.toEqual({
      exportPath: "System-I2-runtime-export.xlsx",
    });

    expect(invoke).toHaveBeenCalledWith("export_runtime_excel_to_desktop");
  });

  it("bridges runtime Excel export to a selected path", async () => {
    vi.mocked(invoke).mockResolvedValue({
      exportPath: "/tmp/System-I2-runtime-export.xlsx",
    });

    await expect(
      exportRuntimeExcelToPath({
        targetPath: "/tmp/System-I2-runtime-export.xlsx",
      }),
    ).resolves.toEqual({
      exportPath: "/tmp/System-I2-runtime-export.xlsx",
    });

    expect(invoke).toHaveBeenCalledWith("export_runtime_excel_to_path", {
      input: { targetPath: "/tmp/System-I2-runtime-export.xlsx" },
    });
  });

  it("bridges task record updates through the update command", async () => {
    vi.mocked(invoke).mockResolvedValue({
      id: "7",
      category_id: "logic-math",
      time_length: 65,
      date: "2026-03-14",
      note: "Corrected",
      project_id: null,
      project_label: null,
      is_project_closing_task: false,
      relationship: null,
    });

    await updateTaskRecord({
      taskId: "7",
      categoryId: "logic-math",
      projectId: null,
      taskDate: "2026-03-14",
      durationMinutes: 65,
      isProjectClosingTask: false,
      note: "Corrected",
    });

    expect(invoke).toHaveBeenCalledWith("update_task_record", {
      input: {
        taskId: "7",
        categoryId: "logic-math",
        projectId: null,
        taskDate: "2026-03-14",
        durationMinutes: 65,
        isProjectClosingTask: false,
        note: "Corrected",
      },
    });
  });

  it("bridges relationship lookup commands", async () => {
    vi.mocked(invoke)
      .mockResolvedValueOnce([{ id: "1", name: "Мама" }])
      .mockResolvedValueOnce([{ id: "phone-call", label: "Телефонный разговор" }]);

    await loadActiveRelationshipPeople();
    await loadActiveInteractionTypes();

    expect(invoke).toHaveBeenNthCalledWith(1, "load_active_relationship_people");
    expect(invoke).toHaveBeenNthCalledWith(2, "load_active_interaction_types");
  });

  it("bridges the relationship people catalog commands", async () => {
    vi.mocked(invoke).mockResolvedValue(undefined);

    await addRelationshipPerson({
      name: "Мама",
      relationshipTypeId: "family",
    });
    await updateRelationshipPerson({
      personId: "7",
      name: "Папа",
      relationshipTypeId: "family",
    });
    await setRelationshipPersonArchived({ personId: "7", archived: true });
    await deleteRelationshipPerson({ personId: "7" });

    expect(invoke).toHaveBeenNthCalledWith(1, "add_relationship_person", {
      input: { name: "Мама", relationshipTypeId: "family" },
    });
    expect(invoke).toHaveBeenNthCalledWith(2, "update_relationship_person", {
      input: { personId: "7", name: "Папа", relationshipTypeId: "family" },
    });
    expect(invoke).toHaveBeenNthCalledWith(
      3,
      "set_relationship_person_archived",
      { input: { personId: "7", archived: true } },
    );
    expect(invoke).toHaveBeenNthCalledWith(4, "delete_relationship_person", {
      input: { personId: "7" },
    });
  });

  it("bridges the relationship type catalog commands", async () => {
    vi.mocked(invoke).mockResolvedValue(undefined);

    await addRelationshipType({ label: "Коллега" });
    await updateRelationshipType({ typeId: "colleague", label: "Друг" });
    await setRelationshipTypeArchived({ typeId: "colleague", archived: true });
    await deleteRelationshipType({ typeId: "colleague" });

    expect(invoke).toHaveBeenNthCalledWith(1, "add_relationship_type", {
      input: { label: "Коллега" },
    });
    expect(invoke).toHaveBeenNthCalledWith(2, "update_relationship_type", {
      input: { typeId: "colleague", label: "Друг" },
    });
    expect(invoke).toHaveBeenNthCalledWith(3, "set_relationship_type_archived", {
      input: { typeId: "colleague", archived: true },
    });
    expect(invoke).toHaveBeenNthCalledWith(4, "delete_relationship_type", {
      input: { typeId: "colleague" },
    });
  });

  it("bridges the relationship catalog list commands", async () => {
    vi.mocked(invoke)
      .mockResolvedValueOnce([
        {
          personId: "7",
          name: "Мама",
          relationshipTypeId: "family",
          relationshipTypeLabel: "Семья",
          isArchived: false,
          taskCount: 3,
        },
      ])
      .mockResolvedValueOnce([
        { typeId: "family", label: "Семья", isArchived: false, peopleCount: 1 },
      ]);

    await loadRelationshipPeopleList();
    await loadRelationshipTypeList();

    expect(invoke).toHaveBeenNthCalledWith(1, "load_relationship_people_list");
    expect(invoke).toHaveBeenNthCalledWith(2, "load_relationship_type_list");
  });

  it("bridges the read-only storage inspector snapshot command", async () => {
    vi.mocked(invoke).mockResolvedValue({
      tasks: [],
      relationship_people: [],
      relationship_types: [],
      interaction_types: [],
      participant_links: [],
    });

    await loadStorageInspectorSnapshot();

    expect(invoke).toHaveBeenCalledWith("load_storage_inspector_snapshot");
  });

  it("preserves explicit relationship update actions in the task bridge", async () => {
    vi.mocked(invoke).mockResolvedValue({});

    await updateTaskRecord({
      taskId: "7",
      categoryId: "10036",
      projectId: null,
      taskDate: "2026-03-14",
      durationMinutes: 65,
      isProjectClosingTask: false,
      note: null,
      relationship: {
        action: "set",
        interactionTypeId: "walk",
        personIds: ["1", "2"],
      },
    });

    expect(invoke).toHaveBeenCalledWith("update_task_record", {
      input: expect.objectContaining({
        relationship: {
          action: "set",
          interactionTypeId: "walk",
          personIds: ["1", "2"],
        },
      }),
    });
  });
});

describe("Planning bridge", () => {
  it("sends planning goal and period commands with camelCase inputs", async () => {
    vi.mocked(invoke).mockResolvedValue({ items: [], today: "2026-12-20" });
    const { loadPlanningGoals, createPlanningGoal, addPlanningGoalResult } = await import(
      "../../../src/services/tauri/goals"
    );
    await loadPlanningGoals({ includeArchived: true });
    expect(invoke).toHaveBeenCalledWith("load_planning_goals", {
      input: { includeArchived: true },
    });
    vi.mocked(invoke).mockResolvedValue({ card: { id: "1" } });
    await createPlanningGoal({
      title: "Goal",
      dueDate: "2027-02-01",
      kind: "number",
      unit: "₽",
      scale: 2,
      startValue: "0",
      targetValue: "100.00",
    });
    expect(invoke).toHaveBeenCalledWith("create_planning_goal", {
      input: expect.objectContaining({ title: "Goal", targetValue: "100.00" }),
    });
    vi.mocked(invoke).mockResolvedValue({ card: { id: "1" } });
    await addPlanningGoalResult({
      requestId: "pay-1",
      goalId: "1",
      operation: "add",
      value: "10.00",
      factDate: "2026-12-15",
    });
    expect(invoke).toHaveBeenCalledWith("add_planning_goal_result", {
      input: expect.objectContaining({ requestId: "pay-1", value: "10.00" }),
    });
  });

  it("sends planning period, progress and report commands", async () => {
    vi.mocked(invoke).mockResolvedValue([]);
    const {
      loadPlanningPeriods,
      loadPlanningProgress,
      finalizePlanningReport,
      addPlanningComment,
    } = await import("../../../src/services/tauri/planning");
    await loadPlanningPeriods({ includeArchived: true });
    expect(invoke).toHaveBeenCalledWith("load_planning_periods", {
      input: { includeArchived: true },
    });
    vi.mocked(invoke).mockResolvedValue({ rows: [] });
    await loadPlanningProgress({ periodId: "7", throughDate: "2027-01-04", includeToday: true });
    expect(invoke).toHaveBeenCalledWith("load_planning_progress", {
      input: { periodId: "7", throughDate: "2027-01-04", includeToday: true },
    });
    vi.mocked(invoke).mockResolvedValue({ version: 1 });
    await finalizePlanningReport({ periodId: "7", previewToken: "abc" });
    expect(invoke).toHaveBeenCalledWith("finalize_planning_report", {
      input: { periodId: "7", previewToken: "abc" },
    });
    vi.mocked(invoke).mockResolvedValue({ id: "1" });
    await addPlanningComment({ goalId: "9", section: "goal", body: "note" });
    expect(invoke).toHaveBeenCalledWith("add_planning_comment", {
      input: { goalId: "9", section: "goal", body: "note" },
    });
  });
});
