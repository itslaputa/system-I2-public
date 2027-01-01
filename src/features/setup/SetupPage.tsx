import BackupSettings from "../settings/BackupSettings";
import { For, Show, createSignal } from "solid-js";
import type { RuntimeStatus } from "../../services/tauri/runtime";
import { pickFolder } from "./setupFolderPicker";

type SetupPageProps = {
  runtimeStatus: RuntimeStatus;
  isWorking: boolean;
  actionError: string | null;
  onAttachExisting: (bundleDir: string) => void;
  onCreateInFolder: (bundleDir: string) => void;
  onCreateInAppDataDir: () => void;
  onRetryStatus: () => void;
};

function SetupPage(props: SetupPageProps) {
  const [existingBundleDir, setExistingBundleDir] = createSignal("");
  const [newBundleDir, setNewBundleDir] = createSignal("");

  async function browseExistingFolder() {
    try {
      const selected = await pickFolder(existingBundleDir());
      if (selected) {
        setExistingBundleDir(selected);
      }
    } catch (error) {
      console.error("Existing bundle folder selection failed", error);
    }
  }

  async function browseNewFolder() {
    try {
      const selected = await pickFolder(newBundleDir());
      if (selected) {
        setNewBundleDir(selected);
      }
    } catch (error) {
      console.error("New bundle folder selection failed", error);
    }
  }

  return (
    <div class="setup-shell">
      <main class="setup-page">
        <section class="setup-hero">
          <p class="eyebrow">Первый запуск</p>
          <h1>Подключите папку с данными</h1>
          <p class="lead">
            Выберите существующую папку System-I2 или создайте новое хранилище.
            В нём будут храниться ваши записи и справочники.
          </p>
        </section>

        <section class="setup-grid">
          <article class="panel setup-panel">
            <div class="panel-copy">
              <div>
                <p class="section-label">Состояние</p>
                <h2>Проверка хранилища</h2>
              </div>
              <span class="stat-pill">{props.runtimeStatus.source === "none" ? "Не подключено" : "Проверено"}</span>
            </div>

            <div class="setup-status-grid">
              <div class="setup-status-card">
                <p class="section-label">Отсутствующие файлы</p>
                <Show
                  when={props.runtimeStatus.missing.length > 0}
                  fallback={<p class="panel-text">Нет.</p>}
                >
                  <ul class="setup-status-list">
                    <For each={props.runtimeStatus.missing}>
                      {(entry) => <li>{entry}</li>}
                    </For>
                  </ul>
                </Show>
              </div>

              <div class="setup-status-card">
                <p class="section-label">Проблемы</p>
                <Show
                  when={props.runtimeStatus.invalid.length > 0}
                  fallback={<p class="panel-text">Нет.</p>}
                >
                  <ul class="setup-status-list">
                    <For each={props.runtimeStatus.invalid}>
                      {(entry) => <li>{entry === "runtime bundle is not configured; complete first-run setup" ? "Папка с данными ещё не выбрана." : entry}</li>}
                    </For>
                  </ul>
                </Show>
              </div>
            </div>

            <Show when={props.runtimeStatus.details.length > 0}>
              <div class="setup-detail-block">
                <p class="section-label">Подробности</p>
                <ul class="setup-status-list">
                  <For each={props.runtimeStatus.details}>
                    {(entry) => <li>{entry}</li>}
                  </For>
                </ul>
              </div>
            </Show>

            <Show when={props.runtimeStatus.bundleDir}>
              <p class="panel-text">
                Последняя выбранная папка: <span class="setup-code">{props.runtimeStatus.bundleDir}</span>
              </p>
            </Show>

            <button
              type="button"
              class="action-button setup-button is-secondary"
              disabled={props.isWorking}
              onClick={props.onRetryStatus}
            >
              Проверить ещё раз
            </button>
          </article>

          <article class="panel setup-panel">
            <div class="panel-copy">
              <div>
                <p class="section-label">Вариант 1</p>
                <h2>Подключить существующие данные</h2>
                <p class="panel-text">
                  Выберите папку, в которой уже находятся данные System-I2.
                </p>
              </div>
            </div>

            <label class="field">
              <span>Папка с данными</span>
              <div class="setup-input-row">
                <input
                  type="text"
                  class="input-field"
                  value={existingBundleDir()}
                  onInput={(event) => setExistingBundleDir(event.currentTarget.value)}
                  placeholder="~/System-I2-data"
                  disabled={props.isWorking}
                />
                <button
                  type="button"
                  class="action-button setup-button is-secondary setup-picker-button"
                  disabled={props.isWorking}
                  onClick={() => void browseExistingFolder()}
                >
                  Выбрать
                </button>
              </div>
            </label>

            <button
              type="button"
              class="action-button setup-button"
              disabled={props.isWorking || !existingBundleDir().trim()}
              onClick={() => props.onAttachExisting(existingBundleDir())}
            >
              Подключить папку
            </button>
          </article>

          <article class="panel setup-panel">
            <div class="panel-copy">
              <div>
                <p class="section-label">Вариант 2</p>
                <h2>Создать в выбранной папке</h2>
                <p class="panel-text">
                  Выберите папку без существующих файлов хранилища System-I2.
                </p>
              </div>
            </div>

            <label class="field">
              <span>Папка для новых данных</span>
              <div class="setup-input-row">
                <input
                  type="text"
                  class="input-field"
                  value={newBundleDir()}
                  onInput={(event) => setNewBundleDir(event.currentTarget.value)}
                  placeholder="~/New-System-I2-data"
                  disabled={props.isWorking}
                />
                <button
                  type="button"
                  class="action-button setup-button is-secondary setup-picker-button"
                  disabled={props.isWorking}
                  onClick={() => void browseNewFolder()}
                >
                  Выбрать
                </button>
              </div>
            </label>

            <button
              type="button"
              class="action-button setup-button"
              disabled={props.isWorking || !newBundleDir().trim()}
              onClick={() => props.onCreateInFolder(newBundleDir())}
            >
              Создать хранилище
            </button>
          </article>

          <article class="panel setup-panel">
            <div class="panel-copy">
              <div>
                <p class="section-label">Вариант 3</p>
                <h2>Использовать папку приложения</h2>
                <p class="panel-text">
                  Приложение создаст хранилище в своей стандартной папке данных.
                </p>
              </div>
            </div>

            <button
              type="button"
              class="action-button setup-button"
              disabled={props.isWorking}
              onClick={props.onCreateInAppDataDir}
            >
              Создать в папке приложения
            </button>
          </article>
        </section>

        <BackupSettings setup />
        <Show when={props.actionError}>
          <section class="setup-feedback">
            <div class="panel setup-panel setup-panel-danger">
              <p class="section-label">Не удалось выполнить действие</p>
              <p class="response">{props.actionError}</p>
            </div>
          </section>
        </Show>
      </main>
    </div>
  );
}

export default SetupPage;
