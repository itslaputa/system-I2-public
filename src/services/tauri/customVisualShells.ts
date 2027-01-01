import { invoke } from "@tauri-apps/api/core";

export type CustomVisualShell = {
  id: string;
  runtimeId: string;
  name: string;
  author: string | null;
  description: string | null;
  base: string;
  tokenVariables: Record<string, string>;
};

export type CustomVisualShellValidationError = {
  folderName: string;
  message: string;
};

export type CustomVisualShellLoadResult = {
  themes: CustomVisualShell[];
  errors: CustomVisualShellValidationError[];
};

export function loadCustomVisualShells() {
  return invoke<CustomVisualShellLoadResult>("load_custom_visual_shells");
}

export function openCustomVisualShellsDirectory() {
  return invoke<void>("open_custom_visual_shells_directory");
}
