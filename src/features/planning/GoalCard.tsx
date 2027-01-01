import { For, Show, createSignal } from "solid-js";
import {
  GOAL_DIRECTIONS,
  clampPercent,
  deadlineWarning,
  directionAccent,
  directionLabel,
  formatDeadline,
  formatGoalValue,
  formatMinutesCompact,
  goalKindLabel,
  goalStatusLabel,
  goalStatusSign,
} from "./planningModel";
import type { GoalCard } from "../../services/tauri/goals";

type GoalCardViewProps = {
  goal: GoalCard;
  onOpen: (goalId: string) => void;
};

export function GoalCardView(props: GoalCardViewProps) {
  const accent = () => directionAccent(props.goal.directionId);
  const warning = () => deadlineWarning(props.goal.daysLeft);
  return (
    <article
      class="planning-goal-card"
      classList={{ "is-overdue": props.goal.status === "overdue" }}
      style={{ "--goal-accent": accent() }}
      tabIndex={0}
      role="button"
      aria-label={`Цель: ${props.goal.title}`}
      onClick={() => props.onOpen(props.goal.id)}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          props.onOpen(props.goal.id);
        }
      }}
    >
      <header class="planning-goal-card-head">
        <span class="planning-direction-chip">
          <span class="planning-direction-dot" aria-hidden="true" />
          {directionLabel(props.goal.directionId)}
        </span>
        <span class="planning-status-badge" data-status={props.goal.status}>
          <span aria-hidden="true">{goalStatusSign(props.goal.status)}</span>{" "}
          {goalStatusLabel(props.goal.status)}
        </span>
      </header>
      <h3 class="planning-goal-title">{props.goal.title}</h3>
      <p class="planning-goal-deadline">
        До {props.goal.dueDate} · {formatDeadline(props.goal.daysLeft)}
      </p>
      <Show when={warning()}>
        <p class="planning-goal-warning" role="note">{warning()}</p>
      </Show>

      <div class="planning-goal-progress">
        <div class="planning-progress-track" role="progressbar"
          aria-valuemin={0} aria-valuemax={100}
          aria-valuenow={clampPercent(props.goal.progressPercent)}
          aria-label={`Прогресс цели ${props.goal.title}`}>
          <span class="planning-progress-fill"
            style={{ width: `${clampPercent(props.goal.progressPercent)}%` }} />
        </div>
        <span class="planning-progress-value">{props.goal.progressPercent}%</span>
      </div>

      <dl class="planning-goal-stats">
        <Show when={props.goal.kind === "number"}>
          <div>
            <dt>Результат</dt>
            <dd>
              {formatGoalValue(props.goal.currentValue, props.goal.unit)} из{" "}
              {formatGoalValue(props.goal.targetValue, props.goal.unit)}
            </dd>
          </div>
        </Show>
        <Show when={props.goal.kind === "steps"}>
          <div>
            <dt>Шаги</dt>
            <dd>{props.goal.stepsDone} из {props.goal.stepsTotal}</dd>
          </div>
        </Show>
        <Show when={props.goal.kind === "minutes"}>
          <div>
            <dt>Время</dt>
            <dd>
              {formatMinutesCompact(props.goal.linkedMinutes)} из{" "}
              {formatMinutesCompact(Number(props.goal.targetValue ?? 0))}
            </dd>
          </div>
        </Show>
        <div>
          <dt>Вложено</dt>
          <dd>{formatMinutesCompact(props.goal.linkedMinutes)} · записей {props.goal.linkedRecordCount}</dd>
        </div>
        <div>
          <dt>Способ</dt>
          <dd>{goalKindLabel(props.goal.kind)}</dd>
        </div>
      </dl>
    </article>
  );
}

type GoalCreateFormProps = {
  onCancel: () => void;
  onCreate: (input: {
    title: string;
    directionId: string | null;
    motivation: string | null;
    notes: string | null;
    dueDate: string;
    kind: "number" | "steps" | "minutes";
    unit: string | null;
    scale: number;
    startValue: string | null;
    targetValue: string | null;
    steps: Array<{ title: string; done: boolean }>;
  }) => Promise<void>;
};

export function GoalCreateForm(props: GoalCreateFormProps) {
  const [title, setTitle] = createSignal("");
  const [directionId, setDirectionId] = createSignal<string>("");
  const [motivation, setMotivation] = createSignal("");
  const [notes, setNotes] = createSignal("");
  const [dueDate, setDueDate] = createSignal("");
  const [kind, setKind] = createSignal<"number" | "steps" | "minutes">("number");
  const [unit, setUnit] = createSignal("");
  const [scale, setScale] = createSignal(0);
  const [startValue, setStartValue] = createSignal("0");
  const [targetValue, setTargetValue] = createSignal("");
  const [steps, setSteps] = createSignal<string[]>([]);
  const [stepDraft, setStepDraft] = createSignal("");
  const [error, setError] = createSignal<string | null>(null);
  const [saving, setSaving] = createSignal(false);

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (saving()) return;
    if (!title().trim()) {
      setError("Укажи название цели.");
      return;
    }
    if (!dueDate()) {
      setError("Укажи реальную дату «Достичь до».");
      return;
    }
    if (kind() === "number") {
      if (!unit().trim()) {
        setError("Укажи единицу измерения.");
        return;
      }
      if (!targetValue().trim()) {
        setError("Укажи целевое значение.");
        return;
      }
    }
    if (kind() === "minutes" && !targetValue().trim()) {
      setError("Укажи целевое время в минутах.");
      return;
    }
    setSaving(true);
    setError(null);
    try {
      await props.onCreate({
        title: title().trim(),
        directionId: directionId() || null,
        motivation: motivation().trim() || null,
        notes: notes().trim() || null,
        dueDate: dueDate(),
        kind: kind(),
        unit: kind() === "number" ? unit().trim() : null,
        scale: kind() === "number" ? scale() : 0,
        startValue: kind() === "number" ? startValue().trim() || "0" : null,
        targetValue: kind() === "steps" ? null : targetValue().trim(),
        steps: kind() === "steps"
          ? steps().filter((item) => item.trim()).map((item) => ({ title: item.trim(), done: false }))
          : [],
      });
    } catch (submitError) {
      setError(
        submitError instanceof Error ? submitError.message : String(submitError),
      );
    } finally {
      setSaving(false);
    }
  }

  return (
    <form class="planning-form" onSubmit={submit} aria-label="Создать цель">
      <h3>Новая цель</h3>
      <div class="planning-form-grid">
        <label class="field">
          <span>Название</span>
          <input class="input-field" value={title()}
            onInput={(event) => setTitle(event.currentTarget.value)} />
        </label>
        <label class="field">
          <span>Достичь до (включительно)</span>
          <input class="input-field" type="date" value={dueDate()}
            onInput={(event) => setDueDate(event.currentTarget.value)} />
        </label>
        <label class="field">
          <span>Направление</span>
          <select class="input-field" value={directionId()}
            onChange={(event) => setDirectionId(event.currentTarget.value)}>
            <option value="">Без направления</option>
            <For each={GOAL_DIRECTIONS}>
              {(direction) => <option value={direction.id}>{direction.label}</option>}
            </For>
          </select>
        </label>
        <label class="field">
          <span>Способ измерения</span>
          <select class="input-field" value={kind()}
            onChange={(event) => setKind(event.currentTarget.value as "number" | "steps" | "minutes")}>
            <option value="number">Число</option>
            <option value="steps">Шаги</option>
            <option value="minutes">Время (минуты из журнала)</option>
          </select>
        </label>
        <Show when={kind() === "number"}>
          <label class="field">
            <span>Единица</span>
            <input class="input-field" placeholder="₽, кг, шт." value={unit()}
              onInput={(event) => setUnit(event.currentTarget.value)} />
          </label>
          <label class="field">
            <span>Точность (знаков после запятой)</span>
            <select class="input-field" value={String(scale())}
              onChange={(event) => setScale(Number(event.currentTarget.value))}>
            <option value="0">0</option>
            <option value="2">2</option>
          </select>
          </label>
          <label class="field">
            <span>Старт</span>
            <input class="input-field" inputMode="decimal" value={startValue()}
              onInput={(event) => setStartValue(event.currentTarget.value)} />
          </label>
        </Show>
        <Show when={kind() !== "steps"}>
          <label class="field">
            <span>{kind() === "minutes" ? "Цель, минут" : "Цель"}</span>
            <input class="input-field" inputMode="decimal" value={targetValue()}
              onInput={(event) => setTargetValue(event.currentTarget.value)} />
          </label>
        </Show>
      </div>
      <Show when={kind() === "steps"}>
        <div class="field">
          <span>Шаги</span>
          <div class="planning-step-list">
            <For each={steps()}>
              {(step, index) => (
                <div class="planning-step-row">
                  <span>{step}</span>
                  <button type="button" class="record-edit-button"
                    onClick={() => setSteps(steps().filter((_, i) => i !== index()))}>
                    Убрать
                  </button>
                </div>
              )}
            </For>
          </div>
          <div class="planning-inline-row">
            <input class="input-field" placeholder="Новый шаг" value={stepDraft()}
              onInput={(event) => setStepDraft(event.currentTarget.value)} />
            <button type="button" class="record-edit-button" onClick={() => {
              if (stepDraft().trim()) {
                setSteps([...steps(), stepDraft().trim()]);
                setStepDraft("");
              }
            }}>Добавить шаг</button>
          </div>
        </div>
      </Show>
      <label class="field">
        <span>Зачем <small>необязательно</small></span>
        <textarea class="input-field textarea-field" rows="2" value={motivation()}
          onInput={(event) => setMotivation(event.currentTarget.value)} />
      </label>
      <label class="field">
        <span>Заметки <small>необязательно</small></span>
        <textarea class="input-field textarea-field" rows="2" value={notes()}
          onInput={(event) => setNotes(event.currentTarget.value)} />
      </label>
      <Show when={error()}>
        <p class="planning-error" role="alert">{error()}</p>
      </Show>
      <div class="planning-form-actions">
        <button type="submit" class="action-button" disabled={saving()}>
          {saving() ? "Сохраняю…" : "Создать цель"}
        </button>
        <button type="button" class="record-edit-button" disabled={saving()} onClick={props.onCancel}>
          Отмена
        </button>
      </div>
    </form>
  );
}
