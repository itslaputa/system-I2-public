import { invoke } from "@tauri-apps/api/core";

export type RuntimeStatusSource = "none" | "user-config";

export type RuntimeStatus = {
  isReady: boolean;
  bundleDir: string | null;
  source: RuntimeStatusSource;
  missing: string[];
  invalid: string[];
  details: string[];
};

export type RuntimeBundleFolderInput = {
  bundleDir: string;
};

export type RuntimeExportFileInput = {
  targetPath: string;
};

export type RuntimeBackupResult = {
  backupPath: string;
};

export type RuntimeExcelExportResult = {
  exportPath: string;
};

export function getRuntimeStatus() {
  return invoke<RuntimeStatus>("get_runtime_status");
}

export function attachExistingRuntimeBundle(input: RuntimeBundleFolderInput) {
  return invoke<RuntimeStatus>("attach_existing_runtime_bundle", { input });
}

export function createRuntimeBundleInFolder(input: RuntimeBundleFolderInput) {
  return invoke<RuntimeStatus>("create_runtime_bundle_in_folder", { input });
}

export function createRuntimeBundleInAppDataDir() {
  return invoke<RuntimeStatus>("create_runtime_bundle_in_app_data_dir");
}

export function createRuntimeBundleBackup() {
  return invoke<RuntimeBackupResult>("create_runtime_bundle_backup");
}

export function createRuntimeBundleBackupAtPath(input: RuntimeExportFileInput) {
  return invoke<RuntimeBackupResult>("create_runtime_bundle_backup_at_path", {
    input,
  });
}

export function exportRuntimeExcelToDesktop() {
  return invoke<RuntimeExcelExportResult>("export_runtime_excel_to_desktop");
}

export function exportRuntimeExcelToPath(input: RuntimeExportFileInput) {
  return invoke<RuntimeExcelExportResult>("export_runtime_excel_to_path", {
    input,
  });
}

export type BackupEntry = { path: string; bytes: number; modified: number };

export function listBackups() {
  return invoke<BackupEntry[]>("list_backups");
}

export function saveBackup() {
  return invoke<string>("save_backup");
}

export function restoreBackup(path: string) {
  return invoke<string>("restore_backup", { path });
}
