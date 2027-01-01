import { For, Show, createMemo, createSignal, onMount } from "solid-js";
import { openCustomVisualShellsDirectory } from "../../services/tauri/customVisualShells";
import {
  activeVisualShellId,
  applyVisualShell,
  customVisualShellErrors,
  customVisualShellFatalError,
  customVisualShells,
  getSelectableVisualShells,
  isCustomVisualShellRegistryLoading,
  reloadCustomVisualShellRegistry,
  type SelectableVisualShellDefinition,
} from "../visual-shell/visualShellRegistry";
import {
  buildCustomThemesStatusMessage,
  buildCustomVisualShellSwatchStyle,
  buildVisualShellStatusMessage,
  getVisualShellBaseLabel,
  getVisualShellLabel,
  isVisualShellActive,
} from "./visualShellSettingsModel";
import "./visualShellSettings.css";

function VisualShellSettings() {
  const [statusMessage, setStatusMessage] = createSignal("Theme ready.");
  const [isOpeningThemesFolder, setIsOpeningThemesFolder] = createSignal(false);
  const selectableShells = createMemo(() => getSelectableVisualShells());
  const visibleCustomErrors = createMemo(() => customVisualShellErrors().slice(0, 6));
  const customThemesStatus = createMemo(() =>
    buildCustomThemesStatusMessage({
      errorCount: customVisualShellErrors().length,
      fatalError: customVisualShellFatalError(),
      isLoading: isCustomVisualShellRegistryLoading(),
      themeCount: customVisualShells().length,
    }),
  );

  onMount(() => {
    void reloadThemes();
  });

  function selectShell(shellId: string) {
    const appliedShellId = applyVisualShell(shellId);
    setStatusMessage(buildVisualShellStatusMessage(appliedShellId, selectableShells()));
  }

  async function reloadThemes() {
    const result = await reloadCustomVisualShellRegistry();
    setStatusMessage(
      result.ok
        ? buildCustomThemesStatusMessage({
            errorCount: result.result.errors.length,
            fatalError: null,
            isLoading: false,
            themeCount: result.result.themes.length,
          })
        : `Custom themes unavailable: ${result.error}`,
    );
  }

  async function openThemesFolder() {
    setIsOpeningThemesFolder(true);

    try {
      await openCustomVisualShellsDirectory();
      setStatusMessage("Custom themes folder opened.");
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      setStatusMessage(`Custom themes folder unavailable: ${message}`);
    } finally {
      setIsOpeningThemesFolder(false);
    }
  }

  return (
    <div class="visual-shell-settings">
      <article class="panel visual-shell-settings-panel">
        <div class="panel-copy">
          <div>
            <p class="section-label">Appearance</p>
            <h2>Theme</h2>
          </div>
          <span class="stat-pill">
            {getVisualShellLabel(activeVisualShellId(), selectableShells())}
          </span>
        </div>

        <section class="visual-shell-custom-panel" aria-label="Custom themes">
          <div class="visual-shell-custom-copy">
            <div>
              <h3>Custom themes</h3>
              <p>
                Token-based variations for System, Obsidian, Pixel Pastel, and
                Pixel Dark. CSS, scripts, media, fonts, URLs, and layout changes
                are not loaded.
              </p>
            </div>
            <div class="visual-shell-custom-actions">
              <button
                type="button"
                class="field-inline-button"
                disabled={isOpeningThemesFolder()}
                onClick={() => void openThemesFolder()}
              >
                {isOpeningThemesFolder() ? "Opening..." : "Open themes folder"}
              </button>
              <button
                type="button"
                class="field-inline-button"
                disabled={isCustomVisualShellRegistryLoading()}
                onClick={() => void reloadThemes()}
              >
                {isCustomVisualShellRegistryLoading() ? "Reloading..." : "Reload themes"}
              </button>
            </div>
          </div>

          <div class="visual-shell-custom-summary">
            <span>{customThemesStatus()}</span>
            <span>{customVisualShells().length} loaded</span>
            <span>{customVisualShellErrors().length} errors</span>
          </div>

          <Show
            when={
              !isCustomVisualShellRegistryLoading() &&
              customVisualShells().length === 0 &&
              customVisualShellErrors().length === 0 &&
              !customVisualShellFatalError()
            }
          >
            <p class="visual-shell-custom-empty">
              Add a folder with theme.json, then reload themes.
            </p>
          </Show>

          <Show when={customVisualShellFatalError()}>
            {(fatalError) => (
              <p class="visual-shell-custom-error">{fatalError()}</p>
            )}
          </Show>

          <Show when={visibleCustomErrors().length > 0}>
            <ul class="visual-shell-custom-error-list">
              <For each={visibleCustomErrors()}>
                {(error) => (
                  <li>
                    <strong>{error.folderName}</strong>
                    <span>{error.message}</span>
                  </li>
                )}
              </For>
            </ul>
          </Show>
        </section>

        <div class="visual-shell-theme-grid">
          <For each={selectableShells()}>
            {(shell) => (
              <VisualShellCard
                shell={shell}
                isActive={isVisualShellActive(activeVisualShellId(), shell.id)}
                onSelect={() => selectShell(shell.id)}
              />
            )}
          </For>
        </div>

        <p class="visual-shell-settings-status">{statusMessage()}</p>
      </article>
    </div>
  );
}

function VisualShellCard(props: {
  isActive: boolean;
  onSelect: () => void;
  shell: SelectableVisualShellDefinition;
}) {
  const shell = () => props.shell;
  const customShell = createMemo(() =>
    props.shell.source === "custom" ? props.shell : null,
  );

  return (
    <button
      type="button"
      class="visual-shell-theme-card"
      classList={{ "is-active": props.isActive }}
      aria-pressed={props.isActive}
      onClick={props.onSelect}
    >
      <span
        class="visual-shell-theme-swatch"
        classList={{ "is-custom": Boolean(customShell()) }}
        data-shell={customShell() ? undefined : shell().id}
        style={
          customShell()
            ? buildCustomVisualShellSwatchStyle(customShell()!)
            : undefined
        }
        aria-hidden="true"
      />
      <span class="visual-shell-theme-main">
        <span class="visual-shell-theme-title-row">
          <strong>{shell().label}</strong>
          <Show when={customShell()}>
            <span class="visual-shell-theme-badge">Custom</span>
          </Show>
        </span>
        <small>
          {customShell()
            ? getVisualShellBaseLabel(customShell()!.baseShellId)
            : shell().id}
        </small>
        <Show when={customShell()?.author}>
          <small>{customShell()?.author}</small>
        </Show>
        <Show when={customShell()?.description}>
          <small class="visual-shell-theme-description">
            {customShell()?.description}
          </small>
        </Show>
      </span>
      <span class="visual-shell-theme-state">
        {props.isActive ? "Active" : "Select"}
      </span>
    </button>
  );
}

export default VisualShellSettings;
