import { beforeEach, describe, expect, it, vi } from "vitest";
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import {
  VISUAL_SHELL_PUBLIC_ASSET_ROOT,
  VISUAL_SHELLS,
  VISUAL_SHELL_STORAGE_KEY,
  activeVisualShellId,
  applyVisualShell,
  customVisualShells,
  getCustomVisualShell,
  getInitialVisualShellId,
  getPersistedVisualShellSelection,
  getSelectableVisualShells,
  getVisualShell,
  getVisualShellAssetPath,
  getVisualShellBaseId,
  initializeVisualShellSelection,
  reloadCustomVisualShellRegistry,
  replaceCustomVisualShellRegistry,
} from "../../../src/features/visual-shell/visualShellRegistry";
import type { CustomVisualShellLoadResult } from "../../../src/services/tauri/customVisualShells";

function createStorage(initialValue: string | null = null) {
  let savedValue = initialValue;

  return {
    getItem: vi.fn((key: string) => {
      expect(key).toBe(VISUAL_SHELL_STORAGE_KEY);
      return savedValue;
    }),
    setItem: vi.fn((key: string, value: string) => {
      expect(key).toBe(VISUAL_SHELL_STORAGE_KEY);
      savedValue = value;
    }),
    getSavedValue: () => savedValue,
  };
}

function createDocument() {
  const properties = new Map<string, string>();

  return {
    documentElement: {
      dataset: {} as DOMStringMap,
      style: {
        removeProperty: vi.fn((name: string) => {
          properties.delete(name);
        }),
        setProperty: vi.fn((name: string, value: string) => {
          properties.set(name, value);
        }),
      },
    },
    properties,
  };
}

function createCustomThemeResult(
  tokenVariables: Record<string, string> = {
    "--shell-accent": "#F078B8",
    "--shell-chart-primary": "#F078B8",
    "--shell-shadow-strong": "3px 3px 0px 0px #0B0911",
    "--untrusted-variable": "rejected",
  },
): CustomVisualShellLoadResult {
  return {
    themes: [
      {
        id: "rose-terminal",
        runtimeId: "custom:rose-terminal",
        name: "Rose Terminal",
        author: "Tester",
        description: "Compact rose terminal colors.",
        base: "pixel-dark",
        tokenVariables,
      },
    ],
    errors: [],
  };
}

function collectSourceFiles(dir: string): string[] {
  return readdirSync(dir).flatMap((entry) => {
    const path = join(dir, entry);
    const stat = statSync(path);

    if (stat.isDirectory()) {
      return collectSourceFiles(path);
    }

    return path.endsWith(".ts") || path.endsWith(".tsx") ? [path] : [];
  });
}

describe("visual shell registry", () => {
  beforeEach(() => {
    replaceCustomVisualShellRegistry({ themes: [], errors: [] });
    applyVisualShell("system", { document: null, storage: null });
  });

  it("uses a saved known shell id during startup", () => {
    const storage = createStorage("pixel-pastel");

    expect(getInitialVisualShellId(storage)).toBe("pixel-pastel");
  });

  it("can read a raw custom selection without normalizing it before scan", () => {
    const storage = createStorage("custom:rose-terminal");

    expect(getPersistedVisualShellSelection(storage)).toBe(
      "custom:rose-terminal",
    );
    expect(getInitialVisualShellId(storage)).toBe("system");
  });

  it("falls back to system when storage is missing, throws, or contains an unknown shell", () => {
    expect(getInitialVisualShellId(null)).toBe("system");
    expect(getInitialVisualShellId(createStorage("missing-shell"))).toBe(
      "system",
    );
    expect(
      getInitialVisualShellId({
        getItem: () => {
          throw new Error("blocked storage");
        },
        setItem: () => undefined,
      }),
    ).toBe("system");
  });

  it("applies a valid shell to the document, storage, and reactive shell state", () => {
    const storage = createStorage();
    const document = createDocument();

    expect(applyVisualShell("pixel-pastel", { document, storage })).toBe(
      "pixel-pastel",
    );

    expect(document.documentElement.dataset.visualShell).toBe("pixel-pastel");
    expect(storage.setItem).toHaveBeenCalledWith(
      VISUAL_SHELL_STORAGE_KEY,
      "pixel-pastel",
    );
    expect(activeVisualShellId()).toBe("pixel-pastel");
    expect(document.documentElement.dataset.customVisualShell).toBeUndefined();
  });

  it("normalizes unknown shell ids before applying them", () => {
    const storage = createStorage("obsidian");
    const document = createDocument();

    expect(applyVisualShell("unknown", { document, storage })).toBe("system");

    expect(document.documentElement.dataset.visualShell).toBe("system");
    expect(activeVisualShellId()).toBe("system");
  });

  it("does not register sample media that points at missing public assets", () => {
    expect(getVisualShell("media-sample").media).toBeUndefined();
  });

  it("registers Pixel Pastel without media side effects", () => {
    expect(getVisualShell("pixel-pastel")).toMatchObject({
      id: "pixel-pastel",
      label: "Pixel Pastel",
      assetDirectory: "/visual-shells/pixel-pastel",
    });
    expect(getVisualShell("pixel-pastel").media).toBeUndefined();
  });

  it("registers Pixel Dark without media side effects", () => {
    expect(getVisualShell("pixel-dark")).toMatchObject({
      id: "pixel-dark",
      label: "Pixel Dark",
      assetDirectory: "/visual-shells/pixel-dark",
    });
    expect(getVisualShell("pixel-dark").media).toBeUndefined();
  });

  it("keeps the Pixel Pastel stylesheet out of the fixed journal theme", () => {
    const indexCss = readFileSync(
      join(process.cwd(), "src", "styles", "index.css"),
      "utf8",
    );
    const pixelPastelCssPath = join(
      process.cwd(),
      "src",
      "styles",
      "themes",
      "shell-pixel-pastel.css",
    );
    const pixelPastelCss = readFileSync(pixelPastelCssPath, "utf8");

    expect(indexCss).not.toContain('@import "./themes/shell-pixel-pastel.css";');
    expect(pixelPastelCss).toContain(
      ':root[data-visual-shell="pixel-pastel"]',
    );
    expect(pixelPastelCss).not.toContain("!important");
  });

  it("loads the fixed journal theme without activating Pixel Dark", () => {
    const indexCss = readFileSync(
      join(process.cwd(), "src", "styles", "index.css"),
      "utf8",
    );
    const pixelDarkCssPath = join(
      process.cwd(),
      "src",
      "styles",
      "themes",
      "shell-pixel-dark.css",
    );
    const pixelDarkCss = readFileSync(pixelDarkCssPath, "utf8");

    expect(indexCss).not.toContain('@import "./themes/shell-pixel-dark.css";');
    expect(indexCss).toContain('@import "./journal.css";');
    expect(pixelDarkCss).toContain(':root[data-visual-shell="pixel-dark"]');
    expect(pixelDarkCss).toContain("color-scheme: dark");
    expect(pixelDarkCss).not.toContain("!important");
  });

  it("keeps theme asset directories under the build-shipped public root", () => {
    expect(VISUAL_SHELL_PUBLIC_ASSET_ROOT).toBe("/visual-shells");
    expect(
      VISUAL_SHELLS.every((shell) =>
        shell.assetDirectory.startsWith(`${VISUAL_SHELL_PUBLIC_ASSET_ROOT}/`),
      ),
    ).toBe(true);
  });

  it("has public asset directories for every registered shell", () => {
    const projectRoot = process.cwd();

    for (const shell of VISUAL_SHELLS) {
      const shellAssetDirectory = join(
        projectRoot,
        "public",
        shell.assetDirectory.replace(/^\/+/, ""),
      );

      expect(existsSync(shellAssetDirectory)).toBe(true);
      expect(
        readdirSync(shellAssetDirectory).some((fileName) =>
          !fileName.startsWith("."),
        ),
      ).toBe(true);
    }
  });

  it("builds normalized public asset paths for a shell", () => {
    expect(getVisualShellAssetPath("obsidian", "/background.webm")).toBe(
      "/visual-shells/obsidian/background.webm",
    );
    expect(getVisualShellAssetPath("missing", "poster.jpg")).toBe(
      "/visual-shells/system/poster.jpg",
    );
    expect(getVisualShellAssetPath("pixel-pastel", "README.md")).toBe(
      "/visual-shells/pixel-pastel/README.md",
    );
    expect(getVisualShellAssetPath("pixel-dark", "README.md")).toBe(
      "/visual-shells/pixel-dark/README.md",
    );
  });

  it("bundles visual shell assets as editable app resources", () => {
    const tauriConfig = JSON.parse(
      readFileSync(join(process.cwd(), "src-tauri", "tauri.conf.json"), "utf8"),
    ) as {
      bundle?: {
        resources?: Record<string, string>;
      };
    };

    expect(tauriConfig.bundle?.resources?.["../public/visual-shells/"]).toBe(
      "visual-shells/",
    );
  });

  it("merges built-in and custom shells for selection", () => {
    replaceCustomVisualShellRegistry(createCustomThemeResult());

    expect(getSelectableVisualShells().map((shell) => shell.id)).toContain(
      "custom:rose-terminal",
    );
    expect(getSelectableVisualShells().map((shell) => shell.id)).toContain(
      "pixel-dark",
    );
  });

  it("resolves a custom shell to its built-in base", () => {
    replaceCustomVisualShellRegistry(createCustomThemeResult());

    expect(getCustomVisualShell("custom:rose-terminal")?.baseShellId).toBe(
      "pixel-dark",
    );
    expect(getVisualShellBaseId("custom:rose-terminal")).toBe("pixel-dark");
    expect(getVisualShell("custom:rose-terminal").id).toBe("pixel-dark");
  });

  it("applies a custom shell through base data attributes and allowlisted variables", () => {
    replaceCustomVisualShellRegistry(createCustomThemeResult());
    const storage = createStorage();
    const document = createDocument();

    expect(applyVisualShell("custom:rose-terminal", { document, storage })).toBe(
      "custom:rose-terminal",
    );

    expect(document.documentElement.dataset.visualShell).toBe("pixel-dark");
    expect(document.documentElement.dataset.customVisualShell).toBe(
      "custom:rose-terminal",
    );
    expect(document.properties.get("--shell-accent")).toBe("#F078B8");
    expect(document.properties.get("--shell-chart-primary")).toBe("#F078B8");
    expect(document.properties.has("--untrusted-variable")).toBe(false);
    expect(storage.setItem).toHaveBeenCalledWith(
      VISUAL_SHELL_STORAGE_KEY,
      "custom:rose-terminal",
    );
    expect(activeVisualShellId()).toBe("custom:rose-terminal");
  });

  it("clears custom variables when switching from custom to built-in", () => {
    replaceCustomVisualShellRegistry(createCustomThemeResult());
    const document = createDocument();
    const storage = createStorage();

    applyVisualShell("custom:rose-terminal", { document, storage });
    expect(document.properties.get("--shell-accent")).toBe("#F078B8");

    applyVisualShell("pixel-pastel", { document, storage });

    expect(document.documentElement.dataset.visualShell).toBe("pixel-pastel");
    expect(document.documentElement.dataset.customVisualShell).toBeUndefined();
    expect(document.properties.has("--shell-accent")).toBe(false);
    expect(activeVisualShellId()).toBe("pixel-pastel");
  });

  it("applies a persisted custom shell after startup scan", async () => {
    const storage = createStorage("custom:rose-terminal");
    const document = createDocument();
    const loader = vi.fn(async () => createCustomThemeResult());

    const result = await initializeVisualShellSelection({
      document,
      loader,
      storage,
    });

    expect(result.ok).toBe(true);
    expect(loader).toHaveBeenCalledTimes(1);
    expect(document.documentElement.dataset.visualShell).toBe("pixel-dark");
    expect(document.documentElement.dataset.customVisualShell).toBe(
      "custom:rose-terminal",
    );
    expect(storage.getSavedValue()).toBe("custom:rose-terminal");
  });

  it("falls back to system when a persisted custom shell is missing after scan", async () => {
    const storage = createStorage("custom:missing-theme");
    const document = createDocument();
    const loader = vi.fn(async () => ({ themes: [], errors: [] }));

    await initializeVisualShellSelection({ document, loader, storage });

    expect(document.documentElement.dataset.visualShell).toBe("system");
    expect(document.documentElement.dataset.customVisualShell).toBeUndefined();
    expect(storage.getSavedValue()).toBe("system");
  });

  it("reapplies the active custom shell on reload", async () => {
    replaceCustomVisualShellRegistry(createCustomThemeResult());
    const document = createDocument();
    const storage = createStorage();
    applyVisualShell("custom:rose-terminal", { document, storage });

    await reloadCustomVisualShellRegistry({
      document,
      loader: async () =>
        createCustomThemeResult({
          "--shell-accent": "#65D2DF",
        }),
      storage,
    });

    expect(document.documentElement.dataset.visualShell).toBe("pixel-dark");
    expect(document.documentElement.dataset.customVisualShell).toBe(
      "custom:rose-terminal",
    );
    expect(document.properties.get("--shell-accent")).toBe("#65D2DF");
    expect(activeVisualShellId()).toBe("custom:rose-terminal");
  });

  it("falls back to system when reload removes the active custom shell", async () => {
    replaceCustomVisualShellRegistry(createCustomThemeResult());
    const document = createDocument();
    const storage = createStorage();
    applyVisualShell("custom:rose-terminal", { document, storage });

    await reloadCustomVisualShellRegistry({
      document,
      loader: async () => ({ themes: [], errors: [] }),
      storage,
    });

    expect(document.documentElement.dataset.visualShell).toBe("system");
    expect(document.documentElement.dataset.customVisualShell).toBeUndefined();
    expect(document.properties.has("--shell-accent")).toBe(false);
    expect(storage.getSavedValue()).toBe("system");
  });

  it("preserves the previous runtime registry and active theme on fatal reload failure", async () => {
    replaceCustomVisualShellRegistry(createCustomThemeResult());
    const document = createDocument();
    const storage = createStorage();
    applyVisualShell("custom:rose-terminal", { document, storage });

    const result = await reloadCustomVisualShellRegistry({
      document,
      loader: async () => {
        throw new Error("scan failed");
      },
      storage,
    });

    expect(result.ok).toBe(false);
    expect(customVisualShells().map((shell) => shell.id)).toEqual([
      "custom:rose-terminal",
    ]);
    expect(activeVisualShellId()).toBe("custom:rose-terminal");
    expect(document.documentElement.dataset.visualShell).toBe("pixel-dark");
    expect(storage.getSavedValue()).toBe("custom:rose-terminal");
  });

  it("uses active shell updates as the generic Chart.js trigger", () => {
    const registrySource = readFileSync(
      join(
        process.cwd(),
        "src",
        "features",
        "visual-shell",
        "visualShellRegistry.ts",
      ),
      "utf8",
    );
    const chartSources = [
      "AnalyticsTimeSeriesChart.tsx",
      "AnalyticsTrendLineChart.tsx",
    ].map((fileName) =>
      readFileSync(
        join(process.cwd(), "src", "features", "analytics", fileName),
        "utf8",
      ),
    );

    expect(registrySource).toContain("{ equals: false }");
    for (const chartSource of chartSources) {
      expect(chartSource).toContain("activeVisualShellId();");
      expect(chartSource).toContain("readVisualShellChartPalette()");
    }
  });

  it("does not branch components on the Pixel Dark theme id", () => {
    const sourceFiles = collectSourceFiles(join(process.cwd(), "src")).filter(
      (filePath) => !filePath.endsWith("visualShellRegistry.ts"),
    );
    const branchingMatches = sourceFiles.flatMap((filePath) => {
      const source = readFileSync(filePath, "utf8");
      return /[!=]==\s*["']pixel-dark["']|["']pixel-dark["']\s*[!=]==/.test(
        source,
      )
        ? [filePath]
        : [];
    });

    expect(branchingMatches).toEqual([]);
  });
});
