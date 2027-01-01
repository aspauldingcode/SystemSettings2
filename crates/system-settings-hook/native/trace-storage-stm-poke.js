"use strict";

function objStr(o) {
  if (o === null || o === undefined) return "<null>";
  try {
    return new ObjC.Object(o).toString();
  } catch (e) {
    return String(o);
  }
}

function sidebarItemLine(item) {
  const o = new ObjC.Object(item);
  const title = o.respondsToSelector_("localizedTitle")
    ? objStr(o.localizedTitle())
    : "";
  const ext = o.respondsToSelector_("extensionIdentifier")
    ? objStr(o.extensionIdentifier())
    : "";
  let size = "";
  if (o.respondsToSelector_("size")) size = objStr(o.size());
  let alt = "";
  if (o.respondsToSelector_("alternateIdentifier"))
    alt = objStr(o.alternateIdentifier());
  return `sidebar-item\ttitle=${title}\text=${ext}\tsize=${size}\talt=${alt}`;
}

function dumpSidebarArray(items, tag) {
  if (!items || items.isNull()) return;
  const arr = new ObjC.Object(items);
  const n = arr.count().valueOf();
  console.log(`${tag} sidebar count=${n}`);
  for (let i = 0; i < n; i++) console.log(sidebarItemLine(arr.objectAtIndex_(i)));
}

const r = new ApiResolver("objc");
for (const m of r.enumerateMatches("-[STMStorageController sendSidebarItems:]")) {
  Interceptor.attach(m.address, {
    onEnter(args) {
      dumpSidebarArray(args[2], "service");
    },
  });
  console.log(`hooked ${m.name}`);
}

const ctrl = ObjC.classes.STMStorageController;
if (!ctrl) {
  console.log("STMStorageController missing in this process");
} else {
  ObjC.schedule(ObjC.mainQueue, () => {
    try {
      const shared = ctrl.shared();
      console.log("poking resetAndSendSidebarItems on " + shared);
      shared.resetAndSendSidebarItems();
    } catch (e) {
      console.log("poke failed: " + e);
    }
  });
  setInterval(function () {}, 60_000);
}