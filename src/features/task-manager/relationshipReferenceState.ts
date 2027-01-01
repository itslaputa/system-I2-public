type RelationshipReferenceState = {
  peopleLoading: boolean;
  interactionTypesLoading: boolean;
  peopleError: unknown;
  interactionTypesError: unknown;
  peopleCount: number;
  interactionTypeCount: number;
};

export function isRelationshipReferenceDataUnavailable(
  state: RelationshipReferenceState,
) {
  return (
    state.peopleLoading ||
    state.interactionTypesLoading ||
    Boolean(state.peopleError) ||
    Boolean(state.interactionTypesError) ||
    state.peopleCount === 0 ||
    state.interactionTypeCount === 0
  );
}

// A record being edited may reference participants who later became archived.
// They stay visible and selectable for that record, but never appear for new
// capture: active reference lists never include them.
export function mergeReferenceOptions<T extends { id: string }>(
  active: T[],
  current: T[],
): T[] {
  const byId = new Map(active.map((value) => [value.id, value]));
  for (const value of current) {
    if (!byId.has(value.id)) byId.set(value.id, value);
  }
  return [...byId.values()];
}

export function sameIds(first: string[], second: string[]) {
  return first.length === second.length && first.every((id) => second.includes(id));
}

// Trigger label for the people picker. Person names are not unique, so when a
// selection contains the same name twice the relationship type disambiguates
// each occurrence ("Участник А (Лучший друг), Участник А (Друг)").
export function formatSelectedPeopleLabel(
  people: { name: string; relationship_type_label: string }[],
): string | null {
  if (!people.length) return null;
  const nameCounts = new Map<string, number>();
  for (const person of people) {
    nameCounts.set(person.name, (nameCounts.get(person.name) ?? 0) + 1);
  }
  return people
    .map((person) =>
      (nameCounts.get(person.name) ?? 0) > 1
        ? `${person.name} (${person.relationship_type_label})`
        : person.name,
    )
    .join(", ");
}
