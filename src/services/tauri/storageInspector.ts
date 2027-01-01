import { invoke } from "@tauri-apps/api/core";

export type StorageInspectorTaskRow = {
  id: string;
  category_id: string;
  time_length: number;
  date: string;
  note: string | null;
  project_id: string | null;
  project_label: string | null;
  is_project_closing_task: boolean;
  interaction_type_id: string | null;
  interaction_type_label: string | null;
};

export type StorageInspectorPersonRow = {
  id: string;
  name: string;
  relationship_type_id: string;
  relationship_type_label: string;
  is_archived: boolean;
};

export type StorageInspectorLookupRow = {
  id: string;
  label: string;
  is_archived: boolean;
};

export type StorageInspectorParticipantLinkRow = {
  task_id: string;
  person_id: string;
  person_name: string;
};

export type StorageInspectorSnapshot = {
  tasks: StorageInspectorTaskRow[];
  relationship_people: StorageInspectorPersonRow[];
  relationship_types: StorageInspectorLookupRow[];
  interaction_types: StorageInspectorLookupRow[];
  participant_links: StorageInspectorParticipantLinkRow[];
};

export function loadStorageInspectorSnapshot() {
  return invoke<StorageInspectorSnapshot>("load_storage_inspector_snapshot");
}
