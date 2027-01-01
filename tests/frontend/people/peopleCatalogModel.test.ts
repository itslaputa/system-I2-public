import { describe, expect, it } from "vitest";
import {
  activeTypeOptions,
  filterPeople,
  filterTypes,
  formatRecordCount,
} from "../../../src/features/people/peopleCatalogModel";
import type {
  RelationshipPersonItem,
  RelationshipTypeItem,
} from "../../../src/services/tauri/relationships";

const people: RelationshipPersonItem[] = [
  {
    personId: "1",
    name: "Мама",
    relationshipTypeId: "family",
    relationshipTypeLabel: "Семья",
    isArchived: false,
    taskCount: 3,
  },
  {
    personId: "2",
    name: "Участник А",
    relationshipTypeId: "friend",
    relationshipTypeLabel: "Друг",
    isArchived: true,
    taskCount: 11,
  },
  {
    personId: "3",
    name: "Участник В",
    relationshipTypeId: "best-friend",
    relationshipTypeLabel: "Лучший друг",
    isArchived: false,
    taskCount: 0,
  },
];

const types: RelationshipTypeItem[] = [
  { typeId: "friend", label: "Друг", isArchived: false, peopleCount: 2 },
  { typeId: "family", label: "Семья", isArchived: false, peopleCount: 1 },
  { typeId: "colleague", label: "Коллега", isArchived: true, peopleCount: 0 },
];

describe("peopleCatalogModel", () => {
  it("filters people by case-insensitive name and type label substrings", () => {
    expect(
      filterPeople(people, { query: "мам", statusFilter: "all" }).map(
        (person) => person.personId,
      ),
    ).toEqual(["1"]);
    expect(
      filterPeople(people, { query: "ДРУГ", statusFilter: "all" }).map(
        (person) => person.personId,
      ),
    ).toEqual(["2", "3"]);
    expect(
      filterPeople(people, { query: "  Участник А  ", statusFilter: "all" }).map(
        (person) => person.personId,
      ),
    ).toEqual(["2"]);
    expect(
      filterPeople(people, { query: "нет совпадений", statusFilter: "all" }),
    ).toEqual([]);
  });

  it("filters people by archived status", () => {
    expect(
      filterPeople(people, { query: "", statusFilter: "active" }).map(
        (person) => person.personId,
      ),
    ).toEqual(["1", "3"]);
    expect(
      filterPeople(people, { query: "", statusFilter: "archived" }).map(
        (person) => person.personId,
      ),
    ).toEqual(["2"]);
    expect(
      filterPeople(people, { query: "", statusFilter: "all" }).length,
    ).toBe(3);
  });

  it("combines the search query with the status filter", () => {
    expect(
      filterPeople(people, { query: "друг", statusFilter: "archived" }).map(
        (person) => person.personId,
      ),
    ).toEqual(["2"]);
    expect(
      filterPeople(people, { query: "друг", statusFilter: "active" }).map(
        (person) => person.personId,
      ),
    ).toEqual(["3"]);
  });

  it("filters types by case-insensitive label substrings", () => {
    expect(
      filterTypes(types, { query: "дру" }).map((type) => type.typeId),
    ).toEqual(["friend"]);
    expect(
      filterTypes(types, { query: "СЕМЬ" }).map((type) => type.typeId),
    ).toEqual(["family"]);
    expect(filterTypes(types, { query: "" }).length).toBe(3);
    expect(filterTypes(types, { query: "нет совпадений" })).toEqual([]);
  });

  it("builds active type options excluding archived and sorted by label", () => {
    const options = activeTypeOptions(types);

    expect(options.map((type) => type.typeId)).toEqual(["friend", "family"]);
    expect(options.some((type) => type.typeId === "colleague")).toBe(false);
  });

  it("keeps the original type list untouched while sorting options", () => {
    activeTypeOptions(types);

    expect(types.map((type) => type.typeId)).toEqual([
      "friend",
      "family",
      "colleague",
    ]);
  });

  it("formats record counts with Russian plural forms", () => {
    expect(formatRecordCount(0)).toBe("0 записей");
    expect(formatRecordCount(1)).toBe("1 запись");
    expect(formatRecordCount(2)).toBe("2 записи");
    expect(formatRecordCount(4)).toBe("4 записи");
    expect(formatRecordCount(5)).toBe("5 записей");
    expect(formatRecordCount(11)).toBe("11 записей");
    expect(formatRecordCount(14)).toBe("14 записей");
    expect(formatRecordCount(21)).toBe("21 запись");
    expect(formatRecordCount(22)).toBe("22 записи");
    expect(formatRecordCount(25)).toBe("25 записей");
  });
});
