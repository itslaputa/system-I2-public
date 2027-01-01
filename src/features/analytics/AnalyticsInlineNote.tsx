import { Show } from "solid-js";
import type { AnalyticsCommentedTaskItem } from "../../services/tauri/analytics";
import { formatHoursMinutes, formatRangeDate } from "./analyticsFormatting";

type AnalyticsInlineNoteProps = {
  comment: AnalyticsCommentedTaskItem;
  showProject?: boolean;
  projectLabelFallback?: string;
  hideCategory?: boolean;
};

function AnalyticsInlineNote(props: AnalyticsInlineNoteProps) {
  const projectLabel = () => props.comment.projectLabel ?? props.projectLabelFallback;

  return (
    <div class="analytics-inline-note">
      <div class="analytics-inline-note-meta">
        <span>{formatRangeDate(props.comment.date)}</span>
        <Show when={!props.hideCategory}>
          <span>·</span>
          <span>{props.comment.categoryLabel}</span>
        </Show>
        <Show when={props.showProject && projectLabel()}>
          <span>·</span>
          <span>{projectLabel()}</span>
        </Show>
        <span>·</span>
        <span>{formatHoursMinutes(props.comment.timeLength)}</span>
      </div>
      <p>{props.comment.note}</p>
    </div>
  );
}

export default AnalyticsInlineNote;
