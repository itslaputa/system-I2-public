import { invoke } from "@tauri-apps/api/core";
import type { InteractionTypeOption, RelationshipPersonOption } from "./taskRecords";

export function loadActiveRelationshipPeople() {
  return invoke<RelationshipPersonOption[]>("load_active_relationship_people");
}

export function loadActiveInteractionTypes() {
  return invoke<InteractionTypeOption[]>("load_active_interaction_types");
}

export type RelationshipPersonItem = {
  personId: string;
  name: string;
  relationshipTypeId: string;
  relationshipTypeLabel: string;
  isArchived: boolean;
  taskCount: number;
};

export type RelationshipTypeItem = {
  typeId: string;
  label: string;
  isArchived: boolean;
  peopleCount: number;
};

export type AddRelationshipPersonInput = {
  name: string;
  relationshipLabel: string;
};

export type UpdateRelationshipPersonInput = {
  personId: string;
  name: string;
  relationshipLabel: string;
};

export type SetRelationshipPersonArchivedInput = {
  personId: string;
  archived: boolean;
};

export type DeleteRelationshipPersonInput = {
  personId: string;
};

export type AddRelationshipTypeInput = {
  label: string;
};

export type UpdateRelationshipTypeInput = {
  typeId: string;
  label: string;
};

export type SetRelationshipTypeArchivedInput = {
  typeId: string;
  archived: boolean;
};

export type DeleteRelationshipTypeInput = {
  typeId: string;
};

export function loadRelationshipPeopleList() {
  return invoke<RelationshipPersonItem[]>("load_relationship_people_list");
}

export function addRelationshipPerson(input: AddRelationshipPersonInput) {
  return invoke<RelationshipPersonItem>("add_relationship_person", { input });
}

export function updateRelationshipPerson(input: UpdateRelationshipPersonInput) {
  return invoke<RelationshipPersonItem>("update_relationship_person", { input });
}

export function setRelationshipPersonArchived(
  input: SetRelationshipPersonArchivedInput,
) {
  return invoke<RelationshipPersonItem>("set_relationship_person_archived", { input });
}

export function deleteRelationshipPerson(input: DeleteRelationshipPersonInput) {
  return invoke<void>("delete_relationship_person", { input });
}

export function loadRelationshipTypeList() {
  return invoke<RelationshipTypeItem[]>("load_relationship_type_list");
}

export function addRelationshipType(input: AddRelationshipTypeInput) {
  return invoke<RelationshipTypeItem>("add_relationship_type", { input });
}

export function updateRelationshipType(input: UpdateRelationshipTypeInput) {
  return invoke<RelationshipTypeItem>("update_relationship_type", { input });
}

export function setRelationshipTypeArchived(
  input: SetRelationshipTypeArchivedInput,
) {
  return invoke<RelationshipTypeItem>("set_relationship_type_archived", { input });
}

export function deleteRelationshipType(input: DeleteRelationshipTypeInput) {
  return invoke<void>("delete_relationship_type", { input });
}

export function loadInteractionTypeList() {
  return invoke<RelationshipTypeItem[]>("load_interaction_type_list");
}

export function addInteractionType(input: AddRelationshipTypeInput) {
  return invoke<RelationshipTypeItem>("add_interaction_type", { input });
}

export function updateInteractionType(input: UpdateRelationshipTypeInput) {
  return invoke<RelationshipTypeItem>("update_interaction_type", { input });
}
