import { Show, createResource, createSignal } from "solid-js";
import { loadPlanningGoals, createPlanningGoal, type GoalCard } from "../services/tauri/goals";
import { loadPlanningPeriods } from "../services/tauri/planning";
import { GoalCardView, GoalCreateForm } from "../features/planning/GoalCard";
import { GoalDetailView } from "../features/planning/GoalDetailView";
import {
  PeriodCreateForm,
  PeriodDetailView,
  PeriodList,
} from "../features/planning/PlanningPeriods";
import "../features/planning/planning.css";

function PlanningPage() {
  const [selectedGoalId, setSelectedGoalId] = createSignal<string | null>(null);
  const [selectedPeriodId, setSelectedPeriodId] = createSignal<string | null>(null);
  const [periodTab, setPeriodTab] = createSignal<"plan" | "progress" | "report">("plan");
  const [showGoalForm, setShowGoalForm] = createSignal(false);
  const [showPeriodForm, setShowPeriodForm] = createSignal(false);
  const [goals, { refetch: refetchGoals }] = createResource(() =>
    loadPlanningGoals({ includeArchived: true }),
  );
  const [periods, { refetch: refetchPeriods }] = createResource(() =>
    loadPlanningPeriods({ includeArchived: true }),
  );
  const [goalError, setGoalError] = createSignal<string | null>(null);

  const activeGoals = () => {
    const items = goals()?.items ?? [];
    return items.filter((goal) => goal.status === "active" || goal.status === "overdue");
  };
  const finishedGoals = () => {
    const items = goals()?.items ?? [];
    return items.filter((goal) => goal.status === "achieved" || goal.status === "closed");
  };

  function openGoal(goal: GoalCard) {
    setSelectedGoalId(goal.id);
    setShowGoalForm(false);
  }

  return (
    <section class="content-page planning-page" aria-label="Планирование">
      <Show when={selectedGoalId()}>
        <GoalDetailView
          goalId={selectedGoalId()!}
          onBack={() => { setSelectedGoalId(null); void refetchGoals(); }}
          onChanged={() => { void refetchGoals(); void refetchPeriods(); }}
        />
      </Show>
      <Show when={selectedPeriodId()}>
        <PeriodDetailView
          periodId={selectedPeriodId()!}
          initialTab={periodTab()}
          onBack={() => { setSelectedPeriodId(null); void refetchPeriods(); void refetchGoals(); }}
          onChanged={() => { void refetchPeriods(); }}
        />
      </Show>
      <Show when={!selectedGoalId() && !selectedPeriodId()}>
        <header class="planning-page-head">
          <h1>Планирование</h1>
        </header>

        <section class="planning-section" aria-labelledby="planning-goals-title">
          <div class="planning-section-head">
            <h2 id="planning-goals-title">Актуальные цели</h2>
            <button type="button" class="action-button"
              onClick={() => setShowGoalForm(!showGoalForm())}>
              {showGoalForm() ? "Скрыть форму" : "Создать цель"}
            </button>
          </div>
          <Show when={showGoalForm()}>
            <GoalCreateForm
              onCancel={() => setShowGoalForm(false)}
              onCreate={async (input) => {
                setGoalError(null);
                try {
                  await createPlanningGoal(input);
                  setShowGoalForm(false);
                  await refetchGoals();
                } catch (error) {
                  setGoalError(error instanceof Error ? error.message : String(error));
                  throw error;
                }
              }}
            />
          </Show>
          <Show when={goals.loading && !goals()}>
            <p class="planning-muted">Загружаю цели…</p>
          </Show>
          <Show when={goals.error}>
            <p class="planning-error" role="alert">
              Не удалось загрузить цели.{" "}
              <button type="button" class="record-edit-button" onClick={() => void refetchGoals()}>
                Повторить
              </button>
            </p>
          </Show>
          <Show when={!goals.loading && !goals.error && activeGoals().length === 0}>
            <div class="planning-empty">
              <p>Актуальных целей пока нет.</p>
              <button type="button" class="action-button" onClick={() => setShowGoalForm(true)}>
                Создать цель
              </button>
            </div>
          </Show>
          <div class="planning-goal-grid">
            {activeGoals().map((goal) => (
              <GoalCardView goal={goal} onOpen={() => openGoal(goal)} />
            ))}
          </div>
          <Show when={finishedGoals().length > 0}>
            <details class="planning-completed">
              <summary>Завершённые и закрытые ({finishedGoals().length})</summary>
              <div class="planning-goal-grid">
                {finishedGoals().map((goal) => (
                  <GoalCardView goal={goal} onOpen={() => openGoal(goal)} />
                ))}
              </div>
            </details>
          </Show>
          <Show when={(goals()?.items ?? []).some((goal) => goal.status === "archived")}>
            <details class="planning-completed">
              <summary>Архив целей</summary>
              <div class="planning-goal-grid">
                {(goals()?.items ?? [])
                  .filter((goal) => goal.status === "archived")
                  .map((goal) => (
                    <GoalCardView goal={goal} onOpen={() => openGoal(goal)} />
                  ))}
              </div>
            </details>
          </Show>
          <Show when={goalError()}>
            <p class="planning-error" role="alert">{goalError()}</p>
          </Show>
        </section>

        <section class="planning-section" aria-labelledby="planning-periods-title">
          <div class="planning-section-head">
            <h2 id="planning-periods-title">Периоды</h2>
            <button type="button" class="action-button"
              onClick={() => setShowPeriodForm(!showPeriodForm())}>
              {showPeriodForm() ? "Скрыть форму" : "Создать план"}
            </button>
          </div>
          <Show when={showPeriodForm()}>
            <PeriodCreateForm
              onCancel={() => setShowPeriodForm(false)}
              onCreated={(created) => {
                setShowPeriodForm(false);
                setPeriodTab("plan");
                setSelectedPeriodId(created.id);
                void refetchPeriods();
              }}
            />
          </Show>
          <PeriodList
            periods={periods() ?? []}
            loading={Boolean(periods.loading)}
            error={periods.error}
            onReload={() => void refetchPeriods()}
            onOpen={(periodId, tab) => {
              setPeriodTab(tab);
              setSelectedPeriodId(periodId);
            }}
            onCreate={() => setShowPeriodForm(true)}
          />
        </section>
      </Show>
    </section>
  );
}

export default PlanningPage;
