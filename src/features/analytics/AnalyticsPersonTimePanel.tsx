import { For, Show, createMemo } from "solid-js";
import type { AnalyticsRelationshipPersonEngagement } from "../../services/tauri/analytics";
import { formatHoursMinutes } from "./analyticsFormatting";
import { formatCountPlural, formatSharePercent, shareBarWidth } from "./analyticsRelationship";

type AnalyticsPersonTimePanelProps = {
  people: AnalyticsRelationshipPersonEngagement[];
};

function AnalyticsPersonTimePanel(props: AnalyticsPersonTimePanelProps) {  const sortedPeople = createMemo(() =>
    [...props.people].sort(
      (left, right) =>
        right.totalMinutes - left.totalMinutes || left.name.localeCompare(right.name),
    ),
  );

  return (
    <article class="panel analytics-block-panel">
      <div class="analytics-block-header">
        <div class="analytics-block-heading">
          <div>
            <p class="section-label">Люди</p>
            <h2>Время с людьми</h2>
          </div>
        </div>
        <Show when={props.people.length > 0}>
          <span class="stat-pill">{props.people.length} чел.</span>
        </Show>
      </div>

      <Show
        when={props.people.length > 0}
        fallback={
          <p class="analytics-empty-state">
            За выбранный период встреч с людьми не было.
          </p>
        }
      >
        <p class="analytics-person-note">
          Записи с несколькими людьми засчитываются полностью каждому участнику,
          поэтому сумма по людям может быть больше общего времени. На общие
          итоги аналитики это не влияет.
        </p>

        <div class="analytics-person-grid">
          <For each={sortedPeople()}>
            {(person) => (
              <div class="analytics-person-card">
                <div class="analytics-person-card-head">
                  <span class="analytics-person-card-name">
                    {person.name}
                    <span class="analytics-person-card-role">
                      {" "}
                      · {person.relationshipTypeLabel}
                    </span>
                  </span>
                  <span class="analytics-person-card-sessions">
                    {person.sessions}{" "}
                    {formatCountPlural(person.sessions, ["встреча", "встречи", "встреч"])}
                  </span>
                </div>

                <p class="analytics-person-card-minutes">
                  {formatHoursMinutes(person.totalMinutes)}
                </p>

                <Show
                  when={person.interactionBreakdown.length > 0}
                  fallback={<p class="analytics-person-card-empty">Без типа времяпровождения</p>}
                >
                  <div class="analytics-person-card-bars">
                    <For each={person.interactionBreakdown}>
                      {(slice) => (
                        <div class="analytics-relationship-bar-row">
                          <div class="analytics-relationship-bar-head">
                            <span>{slice.label}</span>
                            <span>
                              {formatHoursMinutes(slice.totalMinutes)} ·{" "}
                              {formatSharePercent(slice.totalMinutes, person.totalMinutes)}
                            </span>
                          </div>
                          <div class="analytics-relationship-bar">
                            <div
                              class="analytics-relationship-bar-fill"
                              style={{
                                width: `${shareBarWidth(slice.totalMinutes, person.totalMinutes)}%`,
                              }}
                            />
                          </div>
                        </div>
                      )}
                    </For>
                  </div>
                </Show>
              </div>
            )}
          </For>
        </div>
      </Show>
    </article>
  );
}

export default AnalyticsPersonTimePanel;
