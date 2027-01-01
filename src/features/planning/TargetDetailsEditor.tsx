import { For, Show, createMemo, createSignal } from "solid-js";
import type { ExclusionItem, TargetInput, WeightItem } from "../../services/tauri/planning";
import { formatMinutesCompact } from "./planningModel";

const WEEKDAYS: ReadonlyArray<{ key: string; label: string }> = [
  { key: "1", label: "Пн" },
  { key: "2", label: "Вт" },
  { key: "3", label: "Ср" },
  { key: "4", label: "Чт" },
  { key: "5", label: "Пт" },
  { key: "6", label: "Сб" },
  { key: "7", label: "Вс" },
];

function hoursToMinutes(raw: string): number {
  const value = Number(raw.replace(",", "."));
  if (!Number.isFinite(value) || value < 0) return 0;
  return Math.round(Math.min(24, value) * 60);
}

function minutesToHoursInput(minutes: number): string {
  if (!minutes) return "0";
  return String(Math.round((minutes / 60) * 100) / 100);
}

type TargetDetailsEditorProps = {
  target: TargetInput;
  periodStart: string;
  periodEnd: string;
  categories: Array<{ id: string; label: string }>;
  projects: Array<{ id: string; label: string }>;
  onChange: (patch: Partial<TargetInput>) => void;
};

/**
 * Editor for one norm row: category/exclusions and the per-day weight profile.
 * Weights are entered in hours; the profile normalizes to targetMinutes on the
 * server. Sum of entered hours vs the target is shown before applying.
 */
export function TargetDetailsEditor(props: TargetDetailsEditorProps) {
  const [showWeights, setShowWeights] = createSignal(false);
  const weights = () => props.target.weights ?? [];
  const exclusions = () => props.target.exclusions ?? [];

  const weekdayWeights = createMemo(() => {
    const map = new Map<string, number>();
    for (const item of weights()) {
      if (item.kind === "weekday") map.set(item.dayKey, item.weight);
    }
    return map;
  });
  const dateWeights = createMemo(() =>
    weights().filter((item) => item.kind === "date"),
  );
  const hasWeekdaySchedule = () => weights().some((item) => item.kind === "weekday");

  function setWeekday(key: string, minutes: number) {
    const existing = weights().filter((item) => item.kind !== "weekday");
    const map = new Map<string, number>();
    for (const item of weights()) {
      if (item.kind === "weekday") map.set(item.dayKey, item.weight);
    }
    map.set(key, Math.max(0, Math.min(1440, minutes)));
    const next: WeightItem[] = [...existing];
    for (const day of WEEKDAYS) {
      next.push({ kind: "weekday", dayKey: day.key, weight: map.get(day.key) ?? 0 });
    }
    props.onChange({ weights: next });
  }

  function enableWeekdaySchedule() {
    const next: WeightItem[] = [...weights().filter((item) => item.kind !== "weekday")];
    for (const day of WEEKDAYS) {
      next.push({ kind: "weekday", dayKey: day.key, weight: 1440 });
    }
    props.onChange({ weights: next });
  }

  function disableWeekdaySchedule() {
    props.onChange({
      weights: weights().filter((item) => item.kind !== "weekday"),
    });
  }

  function setDateWeight(dateKey: string, minutes: number) {
    const others = weights().filter(
      (item) => !(item.kind === "date" && item.dayKey === dateKey),
    );
    props.onChange({
      weights: [...others, { kind: "date", dayKey: dateKey, weight: Math.max(0, Math.min(1440, minutes)) }],
    });
  }

  function removeDateWeight(dateKey: string) {
    props.onChange({
      weights: weights().filter((item) => !(item.kind === "date" && item.dayKey === dateKey)),
    });
  }

  const weekdaySum = createMemo(() => {
    const map = weekdayWeights();
    if (!hasWeekdaySchedule()) return 0;
    let total = 0;
    for (const day of WEEKDAYS) total += map.get(day.key) ?? 0;
    return total;
  });
  const allZero = createMemo(() => {
    const relevant = weights().filter((item) => item.kind === "weekday");
    if (relevant.length === 0) return false;
    const dates = dateWeights();
    if (dates.length > 0) return false;
    return relevant.every((item) => item.weight === 0);
  });

  function addExclusion() {
    props.onChange({
      exclusions: [...exclusions(), { kind: "project", referenceId: "" }],
    });
  }

  function updateExclusion(index: number, patch: Partial<ExclusionItem>) {
    props.onChange({
      exclusions: exclusions().map((item, i) => (i === index ? { ...item, ...patch } : item)),
    });
  }

  function removeExclusion(index: number) {
    props.onChange({
      exclusions: exclusions().filter((_, i) => i !== index),
    });
  }

  const isGroup = () => !props.target.categoryId;

  return (
    <div class="planning-target-details">
      <Show when={!isGroup()}>
        <div class="planning-target-subsection">
          <span class="planning-target-subtitle">Исключения из нормы</span>
          <ul class="planning-target-chips">
            <For each={exclusions()}>
              {(exclusion, index) => (
                <li class="planning-exclusion-row">
                  <select class="input-field" aria-label="Тип исключения"
                    value={exclusion.kind}
                    onChange={(e) =>
                      updateExclusion(index(), {
                        kind: e.currentTarget.value as ExclusionItem["kind"],
                        referenceId: "",
                      })}>
                    <option value="category">Ветка категории</option>
                    <option value="project">Проект</option>
                  </select>
                  <Show
                    when={exclusion.kind === "category"}
                    fallback={
                      <select class="input-field" aria-label="Проект-исключение"
                        value={exclusion.referenceId}
                        onChange={(e) =>
                          updateExclusion(index(), { referenceId: e.currentTarget.value })}>
                        <option value="">Выбрать проект…</option>
                        <For each={props.projects}>
                          {(project) => <option value={project.id}>{project.label}</option>}
                        </For>
                        <Show when={exclusion.referenceId && !props.projects.some((p) => p.id === exclusion.referenceId)}>
                          <option value={exclusion.referenceId}>
                            Проект {exclusion.referenceId} (не найден)
                          </option>
                        </Show>
                      </select>
                    }
                  >
                    <select class="input-field" aria-label="Категория-исключение"
                      value={exclusion.referenceId}
                      onChange={(e) =>
                        updateExclusion(index(), { referenceId: e.currentTarget.value })}>
                      <option value="">Выбрать ветку…</option>
                      <For each={props.categories}>
                        {(category) => <option value={category.id}>{category.label}</option>}
                      </For>
                      <Show
                        when={
                          exclusion.referenceId &&
                          !props.categories.some((c) => c.id === exclusion.referenceId)
                        }
                      >
                        <option value={exclusion.referenceId}>
                          Ветка {exclusion.referenceId} (не найдена)
                        </option>
                      </Show>
                    </select>
                  </Show>
                  <button type="button" class="record-edit-button"
                    onClick={() => removeExclusion(index())}>Убрать</button>
                </li>
              )}
            </For>
          </ul>
          <button type="button" class="record-edit-button" onClick={addExclusion}>
            + Исключение
          </button>
          <p class="planning-muted">
            Исключения убирают записи только из этой нормы; журнал и другие нормы не меняются.
          </p>
        </div>
      </Show>

      <div class="planning-target-subsection">
        <div class="planning-target-subtitle-row">
          <span class="planning-target-subtitle">Распределение по дням</span>
          <button type="button" class="record-edit-button"
            onClick={() => setShowWeights(!showWeights())}>
            {showWeights() ? "Скрыть" : "Веса дней"}
          </button>
        </div>
        <Show when={hasWeekdaySchedule() || dateWeights().length > 0}>
          <p class="planning-muted">
            {hasWeekdaySchedule()
              ? `Будни/выходные: сумма ${formatMinutesCompact(weekdaySum())} за неделю`
              : "Заданы исключения по датам"}
            {dateWeights().length > 0 ? ` · дат-исключений: ${dateWeights().length}` : ""}
          </p>
        </Show>
        <Show when={allZero()}>
          <p class="planning-warning-text">
            Все веса нулевые — расписание не применяется, прогноз строиться не будет. Исправьте веса.
          </p>
        </Show>
        <Show when={showWeights()}>
          <div class="planning-weight-editor">
            <Show
              when={hasWeekdaySchedule()}
              fallback={
                <button type="button" class="record-edit-button" onClick={enableWeekdaySchedule}>
                  Задать веса по дням недели (часы)
                </button>
              }
            >
              <div class="planning-weekday-grid">
                <For each={WEEKDAYS}>
                  {(day) => (
                    <label class="field planning-weekday-cell">
                      <span>{day.label}</span>
                      <input
                        class="input-field"
                        type="number"
                        min="0"
                        max="24"
                        step="0.25"
                        value={minutesToHoursInput(weekdayWeights().get(day.key) ?? 0)}
                        onInput={(e) => setWeekday(day.key, hoursToMinutes(e.currentTarget.value))}
                      />
                    </label>
                  )}
                </For>
              </div>
              <p class="planning-muted">
                Введено за неделю: {formatMinutesCompact(weekdaySum())}. Веса нормируются на итог нормы
                {" "}({formatMinutesCompact(props.target.targetMinutes)}); это профиль распределения, а не второй план.
              </p>
              <button type="button" class="record-edit-button" onClick={disableWeekdaySchedule}>
                Сбросить расписание (равные веса)
              </button>
            </Show>

            <div class="planning-date-weights">
              <span class="planning-target-subtitle">Исключения по дате (часы)</span>
              <For each={dateWeights()}>
                {(item) => (
                  <div class="planning-date-weight-row">
                    <input class="input-field" type="date"
                      min={props.periodStart} max={props.periodEnd}
                      value={item.dayKey}
                      aria-label="Дата исключения"
                      onChange={(e) => {
                        const nextDate = e.currentTarget.value;
                        if (!nextDate) return;
                        const others = weights().filter(
                          (w) => !(w.kind === "date" && w.dayKey === item.dayKey),
                        );
                        props.onChange({
                          weights: [...others, { kind: "date", dayKey: nextDate, weight: item.weight }],
                        });
                      }}
                    />
                    <input class="input-field" type="number" min="0" max="24" step="0.25"
                      value={minutesToHoursInput(item.weight)}
                      aria-label="Часы в дату"
                      onInput={(e) => setDateWeight(item.dayKey, hoursToMinutes(e.currentTarget.value))}
                    />
                    <button type="button" class="record-edit-button"
                      onClick={() => removeDateWeight(item.dayKey)}>Убрать</button>
                  </div>
                )}
              </For>
              <DateWeightAdder
                periodStart={props.periodStart}
                periodEnd={props.periodEnd}
                existing={dateWeights().map((item) => item.dayKey)}
                onAdd={(dateKey, minutes) => setDateWeight(dateKey, minutes)}
              />
            </div>
          </div>
        </Show>
      </div>
    </div>
  );
}

function DateWeightAdder(props: {
  periodStart: string;
  periodEnd: string;
  existing: string[];
  onAdd: (dateKey: string, minutes: number) => void;
}) {
  const [date, setDate] = createSignal("");
  const [hours, setHours] = createSignal("0");
  const duplicate = () => props.existing.includes(date());
  return (
    <div class="planning-inline-row">
      <input class="input-field" type="date" min={props.periodStart} max={props.periodEnd}
        value={date()} aria-label="Новая дата исключения"
        onInput={(e) => setDate(e.currentTarget.value)} />
      <input class="input-field" type="number" min="0" max="24" step="0.25"
        value={hours()} aria-label="Часы на дату"
        onInput={(e) => setHours(e.currentTarget.value)} />
      <button type="button" class="record-edit-button"
        disabled={!date() || duplicate()}
        onClick={() => {
          props.onAdd(date(), hoursToMinutes(hours()));
          setDate("");
          setHours("0");
        }}>
        {duplicate() ? "Дата уже задана" : "Добавить дату"}
      </button>
    </div>
  );
}
