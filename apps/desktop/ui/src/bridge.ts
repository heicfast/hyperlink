/**
 * Typed bridge to the Tauri backend commands.
 *
 * Every call degrades gracefully when the UI runs in a plain browser
 * (dev server, vitest): `invoke` rejects and the fallback keeps the
 * demo shell alive without pretending a device is connected.
 */
import { invoke } from "@tauri-apps/api/core";

export interface FrameLogDto {
  dir: "tx" | "rx";
  cmd: number;
  seq: number;
  payload: number[];
}

export async function pingDevice(): Promise<string> {
  try {
    return await invoke<string>("ping_device");
  } catch {
    return "demo: backend not available in browser";
  }
}

export async function fetchFrameLog(): Promise<FrameLogDto[]> {
  try {
    return await invoke<FrameLogDto[]>("frame_log");
  } catch {
    return [];
  }
}

export async function fetchButtonState(): Promise<number> {
  try {
    return await invoke<number>("button_state");
  } catch {
    return 0;
  }
}

export async function fetchAppVersion(): Promise<string> {
  try {
    return await invoke<string>("app_version");
  } catch {
    return "0.0.0-browser";
  }
}
