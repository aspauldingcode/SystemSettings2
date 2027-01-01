"use strict";
const targets = [
  "__NSXPCInterfaceProxy_STMServiceMainReplyHandler",
  "Storage.SizesController",
  "STMStorageController",
  "STMInfoSidebarItem",
];
for (const name of targets) {
  const C = ObjC.classes[name];
  if (!C) {
    console.log(`${name}: missing`);
    continue;
  }
  const keys = Object.keys(C).filter((k) => !k.startsWith("+"));
  keys.sort();
  console.log(`\n${name} (${keys.length} inst methods)`);
  for (const k of keys) {
    if (/sidebar|Sidebar|Recommend|send|monitor|category|Category|start/i.test(k)) {
      console.log(`  ${k}`);
    }
  }
}