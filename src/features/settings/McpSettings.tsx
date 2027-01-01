import { createResource, createSignal, Match, Switch } from "solid-js";
import { clientConfig, loadMcpConnection } from "../../services/tauri/mcp";
import "./mcpSettings.css";

export default function McpSettings() {
  const [connection, { refetch }] = createResource(loadMcpConnection);
  const [writable, setWritable] = createSignal(false);
  const [notice, setNotice] = createSignal("");
  let field!: HTMLTextAreaElement;

  async function copy() {
    const text = field.value;
    try {
      await navigator.clipboard.writeText(text);
      if (field.value === text) setNotice("Скопировано");
    } catch {
      field.focus();
      field.select();
      setNotice(navigator.platform.startsWith("Mac")
        ? "Нажмите ⌘C, чтобы скопировать"
        : "Нажмите Ctrl+C, чтобы скопировать");
    }
  }

  return (
    <section class="panel mcp-settings" aria-label="Подключение MCP">
      <h2>Подключение к ИИ через MCP</h2>
      <p>Сервер уже встроен. Клиент с поддержкой stdio сам запустит его без окна, даже если System-I2 закрыт.</p>
      <Switch>
        <Match when={connection.loading}>Проверяем хранилище…</Match>
        <Match when={connection.error}>
          <p role="alert">Не удалось открыть хранилище. {String(connection.error)}</p>
          <button type="button" class="action-button" onClick={() => void refetch()}>Повторить</button>
        </Match>
        <Match when={connection()}>
          {(info) => (
            <>
              <div class="mcp-settings-row">
                <label for="mcp-access">Права клиента</label>
                <select id="mcp-access" class="input-field" value={writable() ? "write" : "read"}
                  onChange={(event) => {
                    setWritable(event.currentTarget.value === "write");
                    setNotice("");
                  }}>
                  <option value="read">Только чтение</option>
                  <option value="write">Чтение и запись</option>
                </select>
              </div>
              <p aria-live="polite">
                {writable()
                  ? "Клиент сможет изменять и удалять данные, создавать резервные копии и экспортировать файлы."
                  : "Клиент сможет читать журнал, заметки, сведения о людях, цели, планы и аналитику."}
                {" "}Подключайте только доверенные клиенты.
              </p>
              <textarea ref={field} aria-label="Конфигурация MCP в JSON" readOnly spellcheck={false}
                value={clientConfig(info(), writable())} />
              <div class="mcp-settings-row">
                <button type="button" class="action-button" onClick={() => void copy()}>Скопировать JSON</button>
                <span role="status">{notice()}</span>
              </div>
              <p>Добавьте сервер в настройки MCP клиента и перезапустите подключение. Если раздел mcpServers уже есть, добавьте только запись «{info().name}». Для смены прав замените конфигурацию в клиенте.</p>
              <p>Для проверки вызовите <code>i2_get_status</code>. ID хранилища — <code>{info().runtimeId}</code>.</p>
            </>
          )}
        </Match>
      </Switch>
    </section>
  );
}
