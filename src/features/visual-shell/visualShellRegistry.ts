import { createSignal } from "solid-js";
import {
  loadCustomVisualShells,
  type CustomVisualShell,
  type CustomVisualShellLoadResult,
  type CustomVisualShellValidationError,
} from "../../services/tauri/customVisualShells";

type VisualShellStorage = Pick<Storage, "getItem" | "setItem">;
type VisualShellRoot = {
  dataset: DOMStringMap;
  style?: Pick<CSSStyleDeclaration, "removeProperty" | "setProperty">;
};
type VisualShellDocument = {
  documentElement: VisualShellRoot;
};

export type VisualShellMedia =
  | {
      kind: "image";
      src: string;
      alt?: string;
    }
  | {
      kind: "video";
      src: string;
      poster?: string;
    };

export type BuiltInVisualShellId =
  | "system"
  | "obsidian"
  | "media-sample"
  | "pixel-pastel"
  | "pixel-dark";

export type BuiltInVisualShellDefinition = {
  id: BuiltInVisualShellId;
  label: string;
  assetDirectory: string;
  media?: VisualShellMedia;
  source: "built-in";
};

export type VisualShellDefinition = BuiltInVisualShellDefinition;

export type CustomVisualShellDefinition = {
  id: `custom:${string}`;
  customId: string;
  label: string;
  author: string | null;
  description: string | null;
  baseShellId: Exclude<BuiltInVisualShellId, "media-sample">;
  source: "custom";
  tokenVariables: Record<string, string>;
};

export type SelectableVisualShellDefinition =
  | BuiltInVisualShellDefinition
  | CustomVisualShellDefinition;

export type CustomVisualShellRegistryState = {
  themes: CustomVisualShellDefinition[];
  errors: CustomVisualShellValidationError[];
};

export type CustomVisualShellLoader = () => Promise<CustomVisualShellLoadResult>;

export const VISUAL_SHELL_STORAGE_KEY = "system-i2.visual-shell";
export const VISUAL_SHELL_PUBLIC_ASSET_ROOT = "/visual-shells";
export const CUSTOM_VISUAL_SHELL_PREFIX = "custom:";
export const DEFAULT_VISUAL_SHELL_ID: BuiltInVisualShellId = "system";
export const CUSTOM_VISUAL_SHELL_BASE_IDS = [
  "system",
  "obsidian",
  "pixel-pastel",
  "pixel-dark",
] as const satisfies readonly BuiltInVisualShellId[];

const CUSTOM_THEME_VARIABLE_NAMES = [
  "--shell-text",
  "--shell-text-muted",
  "--shell-accent",
  "--shell-accent-strong",
  "--shell-page-background",
  "--shell-surface",
  "--shell-surface-soft",
  "--shell-surface-muted",
  "--shell-border-soft",
  "--shell-border-strong",
  "--shell-focus",
  "--shell-success",
  "--shell-warm",
  "--shell-danger",
  "--shell-radius-xs",
  "--shell-radius-sm",
  "--shell-radius-md",
  "--shell-radius-lg",
  "--shell-radius-nav",
  "--shell-shadow-soft",
  "--shell-shadow-strong",
  "--shell-chart-label",
  "--shell-chart-label-strong",
  "--shell-chart-grid",
  "--shell-chart-primary",
  "--shell-chart-primary-bar",
  "--shell-chart-current-point",
  "--shell-chart-current-point-border",
] as const;

const CUSTOM_THEME_VARIABLE_NAME_SET = new Set<string>(CUSTOM_THEME_VARIABLE_NAMES);

export const VISUAL_SHELLS: BuiltInVisualShellDefinition[] = [
  {
    id: DEFAULT_VISUAL_SHELL_ID,
    label: "System",
    assetDirectory: `${VISUAL_SHELL_PUBLIC_ASSET_ROOT}/system`,
    source: "built-in",
  },
  {
    id: "obsidian",
    label: "Obsidian",
    assetDirectory: `${VISUAL_SHELL_PUBLIC_ASSET_ROOT}/obsidian`,
    source: "built-in",
  },
  {
    id: "media-sample",
    label: "Media sample",
    assetDirectory: `${VISUAL_SHELL_PUBLIC_ASSET_ROOT}/media-sample`,
    source: "built-in",
  },
  {
    id: "pixel-pastel",
    label: "Pixel Pastel",
    assetDirectory: `${VISUAL_SHELL_PUBLIC_ASSET_ROOT}/pixel-pastel`,
    source: "built-in",
  },
  {
    id: "pixel-dark",
    label: "Pixel Dark",
    assetDirectory: `${VISUAL_SHELL_PUBLIC_ASSET_ROOT}/pixel-dark`,
    source: "built-in",
  },
];

export const [activeVisualShellId, setActiveVisualShellId] = createSignal<
  BuiltInVisualShellId | `custom:${string}`
>(DEFAULT_VISUAL_SHELL_ID, { equals: false });

export const [customVisualShells, setCustomVisualShells] = createSignal<
  CustomVisualShellDefinition[]
>([]);
export const [customVisualShellErrors, setCustomVisualShellErrors] =
  createSignal<CustomVisualShellValidationError[]>([]);
export const [customVisualShellFatalError, setCustomVisualShellFatalError] =
  createSignal<string | null>(null);
export const [
  isCustomVisualShellRegistryLoading,
  setIsCustomVisualShellRegistryLoading,
] = createSignal(false);

export function isBuiltInVisualShellId(
  shellId: string | null | undefined,
): shellId is BuiltInVisualShellId {
  return VISUAL_SHELLS.some((shell) => shell.id === shellId);
}

export function isCustomVisualShellSelectionId(
  shellId: string | null | undefined,
): shellId is `custom:${string}` {
  return (
    typeof shellId === "string" &&
    shellId.startsWith(CUSTOM_VISUAL_SHELL_PREFIX) &&
    shellId.length > CUSTOM_VISUAL_SHELL_PREFIX.length
  );
}

function isCustomVisualShellBaseId(
  shellId: string,
): shellId is CustomVisualShellDefinition["baseShellId"] {
  return CUSTOM_VISUAL_SHELL_BASE_IDS.some((baseId) => baseId === shellId);
}

function normalizeBuiltInVisualShellId(shellId: unknown): BuiltInVisualShellId {
  if (typeof shellId === "string" && isBuiltInVisualShellId(shellId)) {
    return shellId;
  }

  return DEFAULT_VISUAL_SHELL_ID;
}

function getBrowserStorage() {
  if (typeof window === "undefined") {
    return null;
  }

  try {
    return window.localStorage;
  } catch {
    return null;
  }
}

function getBrowserDocument() {
  if (typeof document === "undefined") {
    return null;
  }

  return document;
}

function normalizeErrorMessage(error: unknown) {
  if (error instanceof Error) {
    return error.message;
  }

  if (typeof error === "string") {
    return error;
  }

  return "Failed to load custom themes.";
}

export function getPersistedVisualShellSelection(
  storage: VisualShellStorage | null = getBrowserStorage(),
) {
  try {
    return storage?.getItem(VISUAL_SHELL_STORAGE_KEY) ?? null;
  } catch {
    return null;
  }
}

export function getInitialVisualShellId(
  storage: VisualShellStorage | null = getBrowserStorage(),
) {
  return normalizeBuiltInVisualShellId(getPersistedVisualShellSelection(storage));
}

export function getVisualShell(shellId: string) {
  const baseShellId = getVisualShellBaseId(shellId);

  return (
    VISUAL_SHELLS.find((shell) => shell.id === baseShellId) ?? VISUAL_SHELLS[0]
  );
}

export function getVisualShellAssetPath(shellId: string, fileName: string) {
  const normalizedFileName = fileName.replace(/^\/+/, "");

  return `${getVisualShell(shellId).assetDirectory}/${normalizedFileName}`;
}

export function getCustomVisualShell(shellId: string) {
  if (!isCustomVisualShellSelectionId(shellId)) {
    return undefined;
  }

  return customVisualShells().find((shell) => shell.id === shellId);
}

export function getVisualShellBaseId(shellId: string): BuiltInVisualShellId {
  const customShell = getCustomVisualShell(shellId);

  return customShell?.baseShellId ?? normalizeBuiltInVisualShellId(shellId);
}

export function getSelectableVisualShells(
  customShells: CustomVisualShellDefinition[] = customVisualShells(),
): SelectableVisualShellDefinition[] {
  return [...VISUAL_SHELLS, ...customShells];
}

export function replaceCustomVisualShellRegistry(
  result: CustomVisualShellLoadResult,
): CustomVisualShellRegistryState {
  const themes = result.themes
    .map(toCustomVisualShellDefinition)
    .filter((theme): theme is CustomVisualShellDefinition => theme !== null);

  setCustomVisualShells(themes);
  setCustomVisualShellErrors(result.errors);
  setCustomVisualShellFatalError(null);

  return {
    themes,
    errors: result.errors,
  };
}

export async function reloadCustomVisualShellRegistry(
  options: {
    document?: VisualShellDocument | null;
    loader?: CustomVisualShellLoader;
    storage?: VisualShellStorage | null;
  } = {},
) {
  const loader = options.loader ?? loadCustomVisualShells;
  const previousActiveShellId = activeVisualShellId();

  setIsCustomVisualShellRegistryLoading(true);

  try {
    const result = await loader();
    replaceCustomVisualShellRegistry(result);

    if (isCustomVisualShellSelectionId(previousActiveShellId)) {
      if (getCustomVisualShell(previousActiveShellId)) {
        applyVisualShell(previousActiveShellId, {
          document: options.document,
          storage: options.storage,
        });
      } else {
        applyVisualShell(DEFAULT_VISUAL_SHELL_ID, {
          document: options.document,
          storage: options.storage,
        });
      }
    } else {
      applyVisualShell(previousActiveShellId, {
        document: options.document,
        persist: false,
        storage: options.storage,
      });
    }

    return { ok: true as const, result };
  } catch (error) {
    const message = normalizeErrorMessage(error);
    setCustomVisualShellFatalError(message);
    return { ok: false as const, error: message };
  } finally {
    setIsCustomVisualShellRegistryLoading(false);
  }
}

export async function initializeVisualShellSelection(
  options: {
    document?: VisualShellDocument | null;
    loader?: CustomVisualShellLoader;
    storage?: VisualShellStorage | null;
  } = {},
) {
  const targetStorage =
    options.storage === undefined ? getBrowserStorage() : options.storage;
  const persistedSelection = getPersistedVisualShellSelection(targetStorage);

  if (isCustomVisualShellSelectionId(persistedSelection)) {
    applyVisualShell(DEFAULT_VISUAL_SHELL_ID, {
      document: options.document,
      persist: false,
      storage: targetStorage,
    });

    const loader = options.loader ?? loadCustomVisualShells;
    setIsCustomVisualShellRegistryLoading(true);

    try {
      const result = await loader();
      replaceCustomVisualShellRegistry(result);

      if (getCustomVisualShell(persistedSelection)) {
        applyVisualShell(persistedSelection, {
          document: options.document,
          storage: targetStorage,
        });
      } else {
        applyVisualShell(DEFAULT_VISUAL_SHELL_ID, {
          document: options.document,
          storage: targetStorage,
        });
      }

      return { ok: true as const, result };
    } catch (error) {
      const message = normalizeErrorMessage(error);
      setCustomVisualShellFatalError(message);
      return { ok: false as const, error: message };
    } finally {
      setIsCustomVisualShellRegistryLoading(false);
    }
  }

  applyVisualShell(persistedSelection ?? DEFAULT_VISUAL_SHELL_ID, {
    document: options.document,
    storage: targetStorage,
  });

  return { ok: true as const, result: null };
}

export function applyVisualShell(
  shellId: string,
  options: {
    document?: VisualShellDocument | null;
    persist?: boolean;
    storage?: VisualShellStorage | null;
  } = {},
) {
  const targetDocument =
    options.document === undefined ? getBrowserDocument() : options.document;
  const targetStorage =
    options.storage === undefined ? getBrowserStorage() : options.storage;
  const shouldPersist = options.persist !== false;
  const customShell = getCustomVisualShell(shellId);
  const builtInShellId = normalizeBuiltInVisualShellId(shellId);
  const nextShellId = customShell?.id ?? builtInShellId;

  if (targetDocument) {
    if (customShell) {
      applyCustomVisualShellToRoot(targetDocument.documentElement, customShell);
    } else {
      applyBuiltInVisualShellToRoot(targetDocument.documentElement, builtInShellId);
    }
  }

  setActiveVisualShellId(nextShellId);

  if (shouldPersist) {
    try {
      targetStorage?.setItem(VISUAL_SHELL_STORAGE_KEY, nextShellId);
    } catch {
      // Theme selection is cosmetic; localStorage failures should not block app load.
    }
  }

  return nextShellId;
}

function applyBuiltInVisualShellToRoot(
  root: VisualShellRoot,
  shellId: BuiltInVisualShellId,
) {
  clearCustomVisualShellVariables(root);
  root.dataset.visualShell = shellId;
  delete root.dataset.customVisualShell;
}

function applyCustomVisualShellToRoot(
  root: VisualShellRoot,
  shell: CustomVisualShellDefinition,
) {
  clearCustomVisualShellVariables(root);
  root.dataset.visualShell = shell.baseShellId;
  root.dataset.customVisualShell = shell.id;

  for (const [variableName, variableValue] of Object.entries(shell.tokenVariables)) {
    if (CUSTOM_THEME_VARIABLE_NAME_SET.has(variableName)) {
      root.style?.setProperty(variableName, variableValue);
    }
  }
}

function clearCustomVisualShellVariables(root: VisualShellRoot) {
  for (const variableName of CUSTOM_THEME_VARIABLE_NAMES) {
    root.style?.removeProperty(variableName);
  }
}

function toCustomVisualShellDefinition(
  theme: CustomVisualShell,
): CustomVisualShellDefinition | null {
  if (!theme.runtimeId.startsWith(CUSTOM_VISUAL_SHELL_PREFIX)) {
    return null;
  }

  if (!isCustomVisualShellBaseId(theme.base)) {
    return null;
  }

  return {
    id: theme.runtimeId as `custom:${string}`,
    customId: theme.id,
    label: theme.name,
    author: theme.author,
    description: theme.description,
    baseShellId: theme.base,
    source: "custom",
    tokenVariables: filterCustomThemeVariables(theme.tokenVariables),
  };
}

function filterCustomThemeVariables(tokenVariables: Record<string, string>) {
  return Object.fromEntries(
    Object.entries(tokenVariables).filter(([variableName]) =>
      CUSTOM_THEME_VARIABLE_NAME_SET.has(variableName),
    ),
  );
}
