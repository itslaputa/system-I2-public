import { For, Show } from "solid-js";
import type { AnalyticsRelationshipSummary } from "../../services/tauri/analytics";
import { formatHoursMinutes } from "./analyticsFormatting";
import {
  engagementBarWidth,
  formatCountPlural,
  formatSharePercent,
  shareBarWidth,
} from "./analyticsRelationship";

type AnalyticsRelationshipPanelProps = {
  summary: AnalyticsRelationshipSummary;
};

function AnalyticsRelationshipPanel(props: AnalyticsRelationshipPanelProps) {
  const maxSessions = () =>
    props.summary.peopleEngagement.reduce((max, person) => Math.max(max, person.sessions), 0);
  const hasAnyActivity = () =>
    props.summary.totalMinutes > 0 || props.summary.peopleEngagement.length > 0;

  return (
    <article class="panel analytics-block-panel analytics-relationship-panel">
      <div class="analytics-block-header">
        <div class="analytics-block-heading">
          <div>
            <p class="section-label">Люди</p>
            <h2>Отношения</h2>
          </div>
        </div>
        <Show when={props.summary.taskCount > 0}>
          <span class="stat-pill">
            {props.summary.taskCount}{" "}
            {formatCountPlural(props.summary.taskCount, ["запись", "записи", "записей"])}
          </span>
        </Show>
      </div>

      <Show
        when={hasAnyActivity()}
        fallback={
          <p class="analytics-empty-state">За выбранный период записей об отношениях нет.</p>
        }
      >
        <div class="analytics-relationship-total">
          <p class="analytics-relationship-total-value">
            {formatHoursMinutes(props.summary.totalMinutes)}
          </p>
          <p class="analytics-relationship-total-note">
            Время считается один раз — участники не удваивают сумму.
          </p>
        </div>

        <Show when={props.summary.interactionBreakdown.length > 0}>
          <div class="analytics-relationship-section">
            <p class="analytics-relationship-section-title">Чем занимались</p>
            <div class="analytics-relationship-bars">
              <For each={props.summary.interactionBreakdown}>
                {(slice) => (
                  <div class="analytics-relationship-bar-row">
                    <div class="analytics-relationship-bar-head">
                      <span>{slice.label}</span>
                      <span>
                        {formatHoursMinutes(slice.totalMinutes)} ·{" "}
                        {formatSharePercent(slice.totalMinutes, props.summary.totalMinutes)}
                      </span>
                    </div>
                    <div class="analytics-relationship-bar">
                      <div
                        class="analytics-relationship-bar-fill"
                        style={{
                          width: `${shareBarWidth(slice.totalMinutes, props.summary.totalMinutes)}%`,
                        }}
                      />
                    </div>
                  </div>
                )}
              </For>
            </div>
          </div>
        </Show>

        <Show when={props.summary.legacyCount > 0}>
          <p class="analytics-relationship-legacy-note">
            История (legacy): {props.summary.legacyCount}{" "}
            {formatCountPlural(props.summary.legacyCount, [
              "запись",
              "записи",
              "записей",
            ])}{" "}
            старого формата.
          </p>
        </Show>

        <Show when={props.summary.peopleEngagement.length > 0}>
          <div class="analytics-relationship-section">
            <div class="analytics-relationship-section-head">
              <p class="analytics-relationship-section-title">Вовлечённость</p>
              <span class="analytics-relationship-section-meta">встречи, не минуты</span>
            </div>
            <div class="analytics-relationship-people">
              <For each={props.summary.peopleEngagement}>
                {(person) => (
                  <div class="analytics-relationship-person">
                    <div class="analytics-relationship-person-head">
                      <span class="analytics-relationship-person-name">
                        {person.name}
                        <span class="analytics-relationship-person-type">
                          {" "}
                          · {person.relationshipTypeLabel}
                        </span>
                      </span>
                      <span class="analytics-relationship-person-sessions">
                        {person.sessions}{" "}
                        {formatCountPlural(person.sessions, ["встреча", "встречи", "встреч"])}
                      </span>
                    </div>
                    <div class="analytics-relationship-bar">
                      <div
                        class="analytics-relationship-bar-fill is-engagement"
                        style={{
                          width: `${engagementBarWidth(person.sessions, maxSessions())}%`,
                        }}
                      />
                    </div>
                  </div>
                )}
              </For>
            </div>
          </div>
        </Show>
      </Show>
    </article>
  );
}

export default AnalyticsRelationshipPanel;
