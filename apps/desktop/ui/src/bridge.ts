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

export interface ButtonRecordDto {
  index: number;
  key: number;
  hex: string;
}

export interface MacroSlotDto {
  slot: number;
  points: number;
}

export interface LayoutRecordsDto {
  buttons: ButtonRecordDto[];
  geometry: number;
  turbo: number;
  slide_screen: number;
  macros: MacroSlotDto[];
  press_gun: number;
}

export async function loadLayoutRecords(): Promise<LayoutRecordsDto | null> {
  try {
    return await invoke<LayoutRecordsDto>("load_layout_records");
  } catch {
    return null;
  }
}

export interface OtaCheckDto {
  update_available: boolean;
  product: string | null;
  version: string | null;
  current_version: string | null;
  vid: string | null;
  pid: string | null;
  file_name: string | null;
  mdf: string | null;
  status: string;
}

export async function otaCheck(): Promise<OtaCheckDto | null> {
  try {
    return await invoke<OtaCheckDto>("ota_check");
  } catch {
    return null;
  }
}

export interface DeviceProfileDto {
  vid: string;
  pid: string;
  device_id: number;
  version: string;
  original_version: string;
  model: number | null;
  sensor: number | null;
  device_class: number | null;
  is_new_2_ver: number;
  demo: boolean;
}

export async function readDeviceProfile(): Promise<DeviceProfileDto | null> {
  try {
    return await invoke<DeviceProfileDto>("read_device_profile");
  } catch {
    return null;
  }
}

export interface AppUpdateDto {
  found: boolean;
  product: string;
  version_name: string;
  version_code: string;
  description: string;
}

export async function appUpdateCheck(lang: string): Promise<AppUpdateDto | null> {
  try {
    return await invoke<AppUpdateDto>("app_update_check", { lang });
  } catch {
    return null;
  }
}

export interface CloudRowDto {
  id: number;
  game_name: string;
  game_name_en: string;
  share_code: string;
  version: string;
  vid: string;
  pid: string;
  size: string;
  lang: string;
}

export async function browseCloudLayouts(
  search: string,
  limit: number,
): Promise<CloudRowDto[]> {
  try {
    return await invoke<CloudRowDto[]>("browse_cloud_layouts", { search, limit });
  } catch {
    return [];
  }
}

export interface CloudBundleDto {
  name: string;
  resolution: string;
  button_chunks: number;
  geometry_chunks: number;
  turbo_chunks: number;
  slide_chunks: number;
  macro_slots: number;
  press_gun_bytes: number;
  background: string | null;
  mdf: string;
}

export async function fetchCloudLayout(id: number): Promise<CloudBundleDto | null> {
  try {
    return await invoke<CloudBundleDto>("fetch_cloud_layout", { id });
  } catch {
    return null;
  }
}
