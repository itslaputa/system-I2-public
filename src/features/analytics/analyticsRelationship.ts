import type { AnalyticsRelationshipRecord, AnalyticsRelationshipPersonEngagement } from "../../services/tauri/analytics";

type Person = Pick<AnalyticsRelationshipPersonEngagement, "personId" | "name" | "relationshipTypeLabel">;

export function groupRelationshipRecords(records: AnalyticsRelationshipRecord[], people: Person[]) {
  const byId = new Map(people.map(person => [person.personId, person]));
  const names = new Set<string>();
  const repeated = new Set<string>();
  for (const person of people) {
    if (names.has(person.name)) repeated.add(person.name);
    names.add(person.name);
  }
  function label(id: string) {
    const person = byId.get(id);
    if (!person) return `Участник №${id}`;
    return repeated.has(person.name)
      ? `${person.name} (${person.relationshipTypeLabel || id})`
      : person.name;
  }
  const groups = new Map<string, { label: string; minutes: number; records: AnalyticsRelationshipRecord[] }>();
  for (const row of records) {
    const ids = [...row.personIds].sort();
    const key = JSON.stringify(ids);
    let group = groups.get(key);
    if (!group) {
      group = { label: ids.map(label).join(" + ") || "Без указанных участников", minutes: 0, records: [] };
      groups.set(key, group);
    }
    group.records.push(row);
    group.minutes += row.minutes;
  }
  return [...groups.values()].sort((a, b) => b.minutes - a.minutes);
}

// Pure formatting helpers for the relationship analytics panel. People never
// multiply time: these helpers only turn backend counts into display values.

export function formatSharePercent(part: number, total: number): string {
  if (total <= 0) {
    return "0%";
  }

  return `${Math.round((part / total) * 100)}%`;
}

export function shareBarWidth(part: number, total: number): number {
  if (total <= 0 || part <= 0) {
    return 0;
  }

  return Math.min(100, Math.round((part / total) * 100));
}

export function engagementBarWidth(sessions: number, maxSessions: number): number {
  if (maxSessions <= 0 || sessions <= 0) {
    return 0;
  }

  return Math.min(100, Math.round((sessions / maxSessions) * 100));
}

export function formatCountPlural(count: number, forms: [string, string, string]): string {
  const abs = Math.abs(count);
  const mod100 = abs % 100;
  const mod10 = abs % 10;

  if (mod100 >= 11 && mod100 <= 14) {
    return forms[2];
  }
  if (mod10 === 1) {
    return forms[0];
  }
  if (mod10 >= 2 && mod10 <= 4) {
    return forms[1];
  }
  return forms[2];
}
