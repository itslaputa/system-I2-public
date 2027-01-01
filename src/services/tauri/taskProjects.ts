import { invoke } from "@tauri-apps/api/core";

export type TaskProjectNode = {
  id: string;
  label: string;
  project_category_id: string | null;
  sum_time_length: number;
  start_date: string | null;
  end_date: string | null;
  is_done: boolean;
  note: string | null;
  tasks: string[];
  allowed_category_ids?: string[];
  goalIds: string[];
};

export type CreateTaskProjectInput = {
  label: string;
  projectCategoryId?: string | null;
  allowedCategoryIds: string[];
  goalIds?: string[];
};

export function loadTaskProjectList() {
  return invoke<TaskProjectNode[]>("load_task_project_list");
}

export function loadActiveTaskProjectList() {
  return invoke<TaskProjectNode[]>("load_active_task_project_list");
}

export function addTaskProject(input: CreateTaskProjectInput) {
  return invoke<TaskProjectNode>("add_task_project", { input });
}

export function setTaskProjectCategory(
  projectId: string,
  projectCategoryId: string | null,
) {
  return invoke<void>("set_task_project_category", {
    projectId,
    projectCategoryId,
  });
}

export function setTaskProjectNote(projectId: string, note: string | null) {
  return invoke<void>("set_task_project_note", {
    projectId,
    note,
  });
}

export function setTaskProjectAllowedCategories(projectId: string, categoryIds: string[]) {
  return invoke<void>("set_task_project_allowed_categories", { projectId, categoryIds });
}

export function deleteTaskProject(projectId: string) {
  return invoke<void>("delete_task_project", { projectId });
}

export function closeTaskProject(projectId: string) {
  return invoke<void>("close_task_project", { projectId });
}

export function reopenTaskProject(projectId: string) {
  return invoke<void>("reopen_task_project", { projectId });
}
