// Discovery-only: trace StorageManagement XPC + sidebar callbacks in Settings.
// Usage (when frida installed):
//   frida -n "StorageManagementService" -l trace-storage.js
//   frida -p <Storage.appex pid> -l trace-storage.js
"use strict";

const sidebarSels = [
  "sendSidebarItems:",
  "sendVolumeCategories:forVolumeMountPath:",
  "sendRecommendations:incompleteRecommendations:optimiseStorageSubRecommendations:",
];

function tryHookObjc() {
  if (!ObjC.available) return;
  const candidates = [
    "SizesController",
    "_TtC7Storage15SizesController",
    "STMStorageController",
  ];
  for (const name of candidates) {
    const cls = ObjC.classes[name];
    if (!cls) continue;
    for (const sel of sidebarSels) {
      if (!cls[sel]) continue;
      Interceptor.attach(cls[sel].implementation, {
        onEnter(args) {
          console.log(`[${name} ${sel}]`, ObjC.Object(args[2]));
        },
      });
      console.log(`hooked ${name} ${sel}`);
    }
  }
}

tryHookObjc();

if (Module.findExportByName(null, "CFPreferencesSetValue")) {
  const prefs = Module.findExportByName(null, "CFPreferencesSetValue");
  Interceptor.attach(prefs, {
    onEnter(args) {
      const key = new ObjC.Object(args[0]).toString();
      const app = new ObjC.Object(args[2]).toString();
      if (
        app.indexOf("bird") >= 0 ||
        app.indexOf("cloudd") >= 0 ||
        app.indexOf("Finder") >= 0 ||
        key.indexOf("optimize") >= 0 ||
        key.indexOf("iCloud") >= 0 ||
        key.indexOf("Trash") >= 0
      ) {
        console.log(`CFPreferencesSetValue ${app} ${key}`);
      }
    },
  });
}