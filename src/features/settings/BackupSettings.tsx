import { For, Show, createResource, createSignal } from "solid-js";
import { open } from "@tauri-apps/plugin-dialog";
import { listBackups, restoreBackup, saveBackup } from "../../services/tauri/runtime";
import "./backupSettings.css";

export default function BackupSettings(props: { setup?: boolean }) {
  const [files, { refetch }] = createResource(listBackups);
  const [selected, setSelected] = createSignal("");
  const [message, setMessage] = createSignal("");
  const [busy, setBusy] = createSignal(false);

  async function run(action: () => Promise<void>) {
    if (busy()) return;
    setBusy(true);
    setMessage("");
    try {
      await action();
    } catch (error) {
      setMessage(String(error));
    } finally {
      setBusy(false);
    }
  }

  return (
    <section class="panel backup-settings">
      <h2>Резервные копии</h2>
      <p>Перед обновлением схемы базы приложение сохраняет и проверяет ZIP всей папки данных. Если проверка не пройдёт, обновление остановится.</p>
      <div class="backup-actions">
        <Show when={!props.setup}>
          <button type="button" class="action-button" disabled={busy()} onClick={() => void run(async () => {
            const path = await saveBackup();
            setMessage("Копия проверена и сохранена. " + path);
            await refetch();
          })}>Создать копию</button>
        </Show>
        <button type="button" class="record-edit-button" disabled={busy()} onClick={() => void run(async () => {
          const path = await open({ multiple: false, directory: false, filters: [{ name: "System-I2 ZIP", extensions: ["zip"] }] });
          if (typeof path === "string") setSelected(path);
        })}>Выбрать ZIP…</button>
      </div>
      <Show when={selected()}>
        <div class="backup-confirm">
          <strong>Переключиться на данные из этой копии?</strong>
          <code>{selected()}</code>
          <p>Будет создана новая папка. Текущие файлы сохранятся. Несохранённые изменения формы пропадут. После переключения перезапустите подключённые клиенты MCP.</p>
          <div class="backup-actions">
            <button type="button" class="action-button" disabled={busy()} onClick={() => void run(async () => {
              await restoreBackup(selected());
              window.location.reload();
            })}>Восстановить и открыть</button>
            <button type="button" class="record-edit-button" disabled={busy()} onClick={() => setSelected("")}>Отмена</button>
          </div>
        </div>
      </Show>
      <p role="status">{busy() ? "Проверка файлов…" : message()}</p>
      <Show when={files.error}><p role="alert">{String(files.error)}</p></Show>
      <Show when={!files.loading && !files.error}>
        <For each={files()} fallback={<p>В папке приложения пока нет копий.</p>}>
          {file => (
            <div class="backup-item">
              <div>
                <strong>{file.path.includes("-before-v") ? "Перед миграцией" : "Ручная копия"}</strong>
                <p>{new Date(file.modified * 1000).toLocaleString("ru-RU")} · {Math.ceil(file.bytes / 1024)} КБ</p>
                <code>{file.path}</code>
              </div>
              <button type="button" class="record-edit-button" disabled={busy()}
                onClick={() => { setSelected(file.path); setMessage(""); }}>Восстановить…</button>
            </div>
          )}
        </For>
      </Show>
    </section>
  );
}
