export type Lang = "en" | "zh";

const en = {
  language: "Language",
  pingDevice: "Ping device",
  device: "Device",
  activity: "Protocol activity",
  noActivity: "No exchanges yet — ping the simulated device.",
  pingSent: "ping sent (demo)",
  keyTest: "Key test",
  keyTestNote:
    "Live button bitmap from the device (bit numbers; sim shape until hardware capture, UNKNOWNS U-6).",
  bit: "Bit",
  inspector: "Protocol inspector",
  noFrames: "No frames yet — ping the device or wait for telemetry.",
  direction: "Dir.",
  connect: "Connect",
  scan: "Scan",
  demoMode: "Demo simulator",
  demoActive: "Demo simulator active — no hardware involved.",
  noDevices: "No devices found (scanning requires the desktop build with BLE).",
  demoNote:
    "Demo mode: running against the deterministic built-in device simulator.",
  settings: "Settings",
  settingsNote:
    "Read/write the device settings store (cmd 0x93 read, 0xB0 write — the evidenced round-trip) and the device name (cmd 0x90).",
  readName: "Read name",
  unnamed: "(unnamed)",
  address: "Address",
  value: "Value",
  readSetting: "Read",
  writeSetting: "Write",
  written: "device stored {v}",
  noDevice: "no device connected",
  uploadLayout: "Apply layout (round-trip)",
  uploadDone: "{s} upload steps, {a} acked",
  builtOn: "Built on the KeyLinker Protocol.",
  nonAffiliation:
    "Hyperlink is an independent project and is not affiliated with, endorsed by, or sponsored by ShenZhen ZhiXu Technology Co., Ltd. KeyLinker is a trademark of its respective owner.",
};

const zh: typeof en = {
  language: "语言",
  pingDevice: "测试设备",
  device: "设备",
  activity: "协议活动",
  noActivity: "暂无通信记录 — 先测试模拟设备。",
  pingSent: "已发送 ping（演示）",
  keyTest: "按键测试",
  keyTestNote: "来自设备的实时按键位图（位编号；模拟数据形态，待硬件抓包验证，U-6）。",
  bit: "位",
  inspector: "协议检查器",
  noFrames: "暂无帧 — 测试设备或等待遥测数据。",
  direction: "方向",
  connect: "连接",
  scan: "扫描",
  demoMode: "演示模拟器",
  demoActive: "演示模拟器已启用 — 未连接任何硬件。",
  noDevices: "未发现设备（扫描需要桌面版 BLE 构建）。",
  demoNote: "演示模式：当前连接内置的确定性设备模拟器。",
  settings: "设置",
  settingsNote:
    "读写设备设置存储（0x93 读取、0xB0 写入 — 证据完备的往返）与设备名称（0x90）。",
  readName: "读取名称",
  unnamed: "（未命名）",
  address: "地址",
  value: "数值",
  readSetting: "读取",
  writeSetting: "写入",
  written: "设备已存储 {v}",
  noDevice: "未连接设备",
  uploadLayout: "应用布局（完整往返）",
  uploadDone: "{s} 个上传步骤，{a} 个已确认",
  builtOn: "基于 KeyLinker 协议构建。",
  nonAffiliation:
    "Hyperlink 是独立项目，与深圳市智旭科技有限公司无隶属、合作或赞助关系。KeyLinker 是其各自所有者的商标。",
};

export const strings: Record<Lang, typeof en> = { en, zh };
