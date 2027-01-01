import { describe, expect, it } from "vitest";
import {
  formatSelectedPeopleLabel,
  isRelationshipReferenceDataUnavailable,
  mergeReferenceOptions,
  sameIds,
} from "../../../src/features/task-manager/relationshipReferenceState";

const readyState = {
  peopleLoading: false,
  interactionTypesLoading: false,
  peopleError: null,
  interactionTypesError: null,
  peopleCount: 1,
  interactionTypeCount: 1,
};

describe("relationship reference state", () => {
  it("permits saving only when both active reference lists are ready and non-empty", () => {
    expect(isRelationshipReferenceDataUnavailable(readyState)).toBe(false);
    expect(
      isRelationshipReferenceDataUnavailable({ ...readyState, peopleLoading: true }),
    ).toBe(true);
    expect(
      isRelationshipReferenceDataUnavailable({
        ...readyState,
        interactionTypesError: new Error("lookup failed"),
      }),
    ).toBe(true);
    expect(
      isRelationshipReferenceDataUnavailable({ ...readyState, peopleCount: 0 }),
    ).toBe(true);
    expect(
      isRelationshipReferenceDataUnavailable({ ...readyState, interactionTypeCount: 0 }),
    ).toBe(true);
  });
});

describe("mergeReferenceOptions", () => {
  const activePeople = [
    { id: "1", name: "Мама", relationship_type_id: "family", relationship_type_label: "Семья" },
    { id: "4", name: "Участник А", relationship_type_id: "best-friend", relationship_type_label: "Лучший друг" },
  ];

  it("appends record participants missing from the active list (archived retention)", () => {
    const archivedParticipant = {
      id: "9",
      name: "Участник Г",
      relationship_type_id: "friend",
      relationship_type_label: "Друг",
    };

    const merged = mergeReferenceOptions(activePeople, [archivedParticipant]);

    expect(merged).toHaveLength(3);
    expect(merged[0]).toBe(activePeople[0]);
    expect(merged[1]).toBe(activePeople[1]);
    expect(merged[2]).toEqual(archivedParticipant);
  });

  it("does not duplicate active options already present in the record", () => {
    const merged = mergeReferenceOptions(activePeople, [
      { id: "1", name: "Мама", relationship_type_id: "family", relationship_type_label: "Семья" },
    ]);

    expect(merged).toHaveLength(2);
    expect(merged).toEqual(activePeople);
  });

  it("keeps the active list untouched when the record has no participants", () => {
    expect(mergeReferenceOptions(activePeople, [])).toEqual(activePeople);
  });
});

describe("sameIds", () => {
  it("compares id sets regardless of order", () => {
    expect(sameIds(["1", "4"], ["4", "1"])).toBe(true);
    expect(sameIds([], [])).toBe(true);
  });

  it("rejects different lengths and missing members", () => {
    expect(sameIds(["1"], ["1", "4"])).toBe(false);
    expect(sameIds(["1", "4"], ["1", "9"])).toBe(false);
  });
});

describe("formatSelectedPeopleLabel", () => {
  const person = (name: string, type: string) => ({
    name,
    relationship_type_label: type,
  });

  it("returns null for an empty selection", () => {
    expect(formatSelectedPeopleLabel([])).toBeNull();
  });

  it("joins unique names without type suffixes", () => {
    expect(formatSelectedPeopleLabel([person("Мама", "Семья"), person("Участник В", "Друг")])).toBe(
      "Мама, Участник В",
    );
  });

  it("disambiguates duplicate names with the relationship type", () => {
    expect(
      formatSelectedPeopleLabel([
        person("Участник А", "Лучший друг"),
        person("Участник Б", "Девушка"),
        person("Участник А", "Друг"),
      ]),
    ).toBe("Участник А (Лучший друг), Участник Б, Участник А (Друг)");
  });
});
