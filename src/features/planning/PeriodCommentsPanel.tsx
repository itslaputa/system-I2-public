import { For, Show, createResource, createSignal } from "solid-js";
import { addPlanningComment, loadPlanningComments } from "../../services/tauri/planning";

type PeriodCommentsPanelProps = {
  periodId: string;
  section: "plan" | "progress" | "report";
  title: string;
};

/** Independent comment feed for one plan tab. */
export function PeriodCommentsPanel(props: PeriodCommentsPanelProps) {
  const [draft, setDraft] = createSignal("");
  const [error, setError] = createSignal<string | null>(null);
  const [busy, setBusy] = createSignal(false);
  const [comments, { refetch }] = createResource(
    () => ({ periodId: props.periodId, section: props.section }),
    (input) => loadPlanningComments({ periodId: input.periodId, section: input.section, limit: 200 }),
  );

  async function send() {
    if (!draft().trim() || busy()) return;
    setBusy(true);
    setError(null);
    try {
      await addPlanningComment({
        periodId: props.periodId,
        section: props.section,
        body: draft().trim(),
      });
      setDraft("");
      await refetch();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <section class="planning-panel">
      <h3>{props.title}</h3>
      <Show when={comments.loading && !comments()}>
        <p class="planning-muted">Загружаю комментарии…</p>
      </Show>
      <Show when={comments.error}>
        <p class="planning-error" role="alert">Не удалось загрузить комментарии.</p>
      </Show>
      <Show when={(comments() ?? []).length === 0}>
        <p class="planning-muted">Комментариев пока нет.</p>
      </Show>
      <ul class="planning-comments">
        <For each={comments() ?? []}>
          {(comment) => (
            <li class="planning-comment">
              <strong>{comment.author === "agent" ? "Агент" : "Я"}</strong>
              <span>{new Date(comment.createdAt).toLocaleString("ru-RU")}</span>
              <p>{comment.body}</p>
            </li>
          )}
        </For>
      </ul>
      <div class="planning-inline-row">
        <textarea class="input-field textarea-field" rows="2" placeholder="Комментарий…"
          value={draft()} onInput={(e) => setDraft(e.currentTarget.value)} />
        <button type="button" class="action-button" disabled={!draft().trim() || busy()}
          onClick={() => void send()}>Добавить</button>
      </div>
      <Show when={error()}>
        <p class="planning-error" role="alert">{error()}</p>
      </Show>
    </section>
  );
}
