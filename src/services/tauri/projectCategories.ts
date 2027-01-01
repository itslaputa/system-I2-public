import { invoke } from "@tauri-apps/api/core";

export type ProjectCategoryNode = {
  id: string;
  label: string;
  order: number;
  isArchived?: boolean;
  actions?: ProjectTypeAction[];
};

export type ProjectTypeAction = {
  id: string;
  label: string;
  isArchived?: boolean;
};

export function loadProjectCategoryList() {
  return invoke<ProjectCategoryNode[]>("load_project_category_list");
}

export function saveProjectCategoryList(categories: ProjectCategoryNode[]) {
  return invoke<void>("save_project_category_list", { categories });
}
