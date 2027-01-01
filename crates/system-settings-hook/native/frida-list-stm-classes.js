"use strict";
if (!ObjC.available) {
  console.log("no ObjC");
} else {
  const patterns = [
    /^STM/,
    /^SPInfo/,
    /SizesController/,
    /StorageManagement/,
    /^_TtC7Storage/,
    /STMInfo/,
    /SidebarItem/,
    /MainReply/,
  ];
  const names = Object.keys(ObjC.classes).filter((n) =>
    patterns.some((re) => re.test(n)),
  );
  names.sort();
  console.log(`count=${names.length}`);
  for (const n of names) {
    const C = ObjC.classes[n];
    const methods = [];
    for (const k of Object.keys(C)) {
      if (
        k.includes("Sidebar") ||
        k.includes("Recommendation") ||
        k.includes("sendVolume") ||
        k.includes("startMonitoring")
      ) {
        methods.push(k);
      }
    }
    if (methods.length) {
      console.log(`${n}: ${methods.join(", ")}`);
    } else {
      console.log(n);
    }
  }
}