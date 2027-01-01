// Pure helpers for the People catalog workspace. No Tauri calls here: every
// function is a pure transform so the catalog model stays testable in isolation.

import type {
  RelationshipPersonItem,
  RelationshipTypeItem,
} from "../../services/tauri/relationships";

export type PersonStatusFilter = "all" | "active" | "archived";

export function filterPeople(
  people: RelationshipPersonItem[],
  options: { query: string; statusFilter: PersonStatusFilter },
): RelationshipPersonItem[] {
  const normalizedQuery = options.query.trim().toLowerCase();

  return people.filter((person) => {
    const matchesQuery =
      normalizedQuery.length === 0 ||
      person.name.toLowerCase().includes(normalizedQuery) ||
      person.relationshipTypeLabel.toLowerCase().includes(normalizedQuery);
    const matchesStatus =
      options.statusFilter === "all" ||
      (options.statusFilter === "active" && !person.isArchived) ||
      (options.statusFilter === "archived" && person.isArchived);

    return matchesQuery && matchesStatus;
  });
}

export function filterTypes(
  types: RelationshipTypeItem[],
  options: { query: string },
): RelationshipTypeItem[] {
  const normalizedQuery = options.query.trim().toLowerCase();

  return types.filter(
    (type) =>
      normalizedQuery.length === 0 ||
      type.label.toLowerCase().includes(normalizedQuery),
  );
}

export function activeTypeOptions(
  types: RelationshipTypeItem[],
): RelationshipTypeItem[] {
  return types
    .filter((type) => !type.isArchived)
    .slice()
    .sort((left, right) => left.label.localeCompare(right.label));
}

export function formatRecordCount(count: number): string {
  const abs = Math.abs(count);
  const mod100 = abs % 100;
  const mod10 = abs % 10;
  let form: string;

  if (mod100 >= 11 && mod100 <= 14) {
    form = "записей";
  } else if (mod10 === 1) {
    form = "запись";
  } else if (mod10 >= 2 && mod10 <= 4) {
    form = "записи";
  } else {
    form = "записей";
  }

  return `${count} ${form}`;
}
