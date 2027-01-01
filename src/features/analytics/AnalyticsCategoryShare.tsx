import { For, Show, createMemo } from "solid-js";
import type { AnalyticsRootShareItem, AnalyticsRelationshipSummary, AnalyticsCommentedTaskItem } from "../../services/tauri/analytics";
import { formatHoursMinutes, formatRangeDate } from "./analyticsFormatting";
import { getRootCategoryColor } from "./analyticsPalette";
import { isRelationshipRootCategory } from "../task-manager/relationshipCategoryRules";
import { formatCountPlural, groupRelationshipRecords } from "./analyticsRelationship";

function recordCount(count: number) {
  return `${count} ${formatCountPlural(count, ["запись", "записи", "записей"])}`;
}

function AnalyticsCategoryShare(props: {
  items: AnalyticsRootShareItem[];
  relationship?: AnalyticsRelationshipSummary;
  comments: AnalyticsCommentedTaskItem[];
}) {
  const notes = createMemo(() => new Map(props.comments.map(row => [row.taskId, row.note])));
  const totalMinutes = createMemo(() =>
    props.items.reduce((sum, item) => sum + item.totalMinutes, 0),
  );
  const percent = new Intl.NumberFormat("ru", { style: "percent", maximumFractionDigits: 1 });

  return (
    <Show
      when={totalMinutes() > 0}
      fallback={<p class="analytics-empty-state">Нет записанного времени за этот период.</p>}
    >
      <ul class="analytics-share-list">
        <For each={props.items}>
          {(item) => {
            const share = () => item.totalMinutes / totalMinutes();
            return (
              <li>
                <div class="analytics-share-row">
                  <span>{item.label}</span>
                  <strong>{formatHoursMinutes(item.totalMinutes)}</strong>
                  <small>{percent.format(share())}</small>
                </div>
                <div class="analytics-share-track" aria-hidden="true">
                  <span style={{
                    width: `${share() * 100}%`,
                    background: getRootCategoryColor(item.label).backgroundColor,
                  }} />
                </div>
                <Show when={isRelationshipRootCategory(item.categoryId) && props.relationship}>
                  {(summary) => (
                    <details class="relationship-share">
                      <summary>По участникам · {recordCount(summary().taskCount)}</summary>
                      <p>Общие встречи учтены один раз. Раскройте группу, чтобы увидеть записи.</p>
                      <For each={groupRelationshipRecords(summary().records, summary().peopleEngagement)}>
                        {(group) => (
                          <details>
                            <summary>
                              {group.label} · {formatHoursMinutes(group.minutes)} · {recordCount(group.records.length)}
                            </summary>
                            <For each={group.records}>
                              {(record) => (
                                <div class="relationship-share-record">
                                  <time dateTime={record.date}>{formatRangeDate(record.date)}</time>
                                  {" · "}{formatHoursMinutes(record.minutes)}
                                  <div>{record.interactionLabel ?? "Запись старого формата"}</div>
                                  <Show when={notes().get(record.taskId)}>{note => <div>{note()}</div>}</Show>
                                </div>
                              )}
                            </For>
                          </details>
                        )}
                      </For>
                    </details>
                  )}
                </Show>
              </li>
            );
          }}
        </For>
      </ul>
    </Show>
  );
}

export default AnalyticsCategoryShare;
