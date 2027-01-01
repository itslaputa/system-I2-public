import { invoke } from "@tauri-apps/api/core";

export type TaskRecord = {
  id: string;
  category_id: string;
  time_length: number;
  created_at?: string | null;
  date: string;
  note: string | null;
  project_id: string | null;
  project_label: string | null;
  project_context?: {
    project_type_id: string;
    action_id: string | null;
    recorded_at_capture: boolean;
  };
  is_project_closing_task: boolean;
  relationship: TaskRelationshipMetadata | null;
  relationship_integrity_error: string | null;
  goalIds: string[];
};

export type InteractionTypeOption = { id: string; label: string };
export type RelationshipPersonOption = {
  id: string;
  name: string;
  relationship_type_id: string;
  relationship_type_label: string;
};
export type TaskRelationshipMetadata = {
  interaction_type: InteractionTypeOption;
  participants: RelationshipPersonOption[];
};
export type RelationshipMetadataInput = {
  interactionTypeId: string;
  personIds: string[];
};
export type RelationshipMetadataUpdate =
  | { action: "keep" }
  | { action: "set"; interactionTypeId: string; personIds: string[] }
  | { action: "clear" };

export type CreateTaskRecordInput = {
  categoryId: string;
  projectId: string | null;
  actionId?: string;
  taskDate: string;
  durationMinutes: number;
  isProjectClosingTask: boolean;
  note: string | null;
  relationship?: RelationshipMetadataInput;
  goalIds?: string[];
};

export type UpdateTaskRecordInput = Omit<CreateTaskRecordInput, "relationship"> & {
  taskId: string;
  relationship?: RelationshipMetadataUpdate;
};

export function createTaskRecord(input: CreateTaskRecordInput) {
  return invoke<TaskRecord>("create_task_record", { input });
}

export function loadTaskRecords() {
  return invoke<TaskRecord[]>("load_task_records");
}

export function updateTaskRecord(input: UpdateTaskRecordInput) {
  return invoke<TaskRecord>("update_task_record", { input });
}

export function deleteTaskRecord(taskId: string) {
  return invoke<void>("delete_task_record", { taskId });
}
