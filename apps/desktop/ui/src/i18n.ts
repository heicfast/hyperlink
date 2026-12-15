export type Lang = "en" | "zh";

const en = {
  language: "Language",
  pingDevice: "Ping device",
  device: "Device",
  activity: "Protocol activity",
  noActivity: "No exchanges yet — ping the simulated device.",
  pingSent: "ping sent (demo)",
  demoNote:
    "Demo mode: running against the deterministic built-in device simulator.",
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
  demoNote: "演示模式：当前连接内置的确定性设备模拟器。",
  builtOn: "基于 KeyLinker 协议构建。",
  nonAffiliation:
    "Hyperlink 是独立项目，与深圳市智旭科技有限公司无隶属、合作或赞助关系。KeyLinker 是其各自所有者的商标。",
};

export const strings: Record<Lang, typeof en> = { en, zh };
