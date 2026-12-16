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

export interface DeviceDto {
  id: string;
  name: string;
  rssi: number | null;
}

export async function enableDemo(): Promise<string> {
  try {
    return await invoke<string>("enable_demo");
  } catch {
    return "demo: backend not available in browser";
  }
}

export async function listDevices(): Promise<DeviceDto[]> {
  try {
    return await invoke<DeviceDto[]>("list_devices");
  } catch {
    return [];
  }
}

export async function connectDevice(id: string): Promise<string> {
  try {
    return await invoke<string>("connect_device", { id });
  } catch (e) {
    return `connect failed: ${String(e)}`;
  }
}

export async function readSetting(address: number): Promise<number> {
  try {
    return await invoke<number>("read_setting", { address });
  } catch {
    return -1;
  }
}

export async function writeSetting(address: number, value: number): Promise<number> {
  try {
    return await invoke<number>("write_setting", { address, value });
  } catch {
    return -1;
  }
}

export async function readDeviceName(): Promise<string> {
  try {
    return await invoke<string>("read_device_name");
  } catch {
    return "";
  }
}

export interface UploadRoundTripDto {
  steps: number;
  acked: number;
  buttons: number;
  macros: number;
}

export async function uploadLayoutRoundTrip(): Promise<UploadRoundTripDto | null> {
  try {
    return await invoke<UploadRoundTripDto>("upload_layout_round_trip");
  } catch {
    return null;
  }
}
