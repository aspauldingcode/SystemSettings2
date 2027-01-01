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
  if (o.respondsToSelector_("size")) {
    size = objStr(o.size());
  }
  let alt = "";
  if (o.respondsToSelector_("alternateIdentifier")) {
    alt = objStr(o.alternateIdentifier());
  }
  return `sidebar-item\ttitle=${title}\text=${ext}\tsize=${size}\talt=${alt}`;
}

function dumpSidebarArray(items, tag) {
  if (!items || items.isNull()) {
    console.log(`${tag} sidebar count=0`);
    return;
  }
  const arr = new ObjC.Object(items);
  const n = arr.count().valueOf();
  console.log(`${tag} sidebar count=${n}`);
  for (let i = 0; i < n; i++) {
    console.log(sidebarItemLine(arr.objectAtIndex_(i)));
  }
}

function hookResolver(query, tag) {
  const r = new ApiResolver("objc");
  let n = 0;
  for (const m of r.enumerateMatches(query)) {
    Interceptor.attach(m.address, {
      onEnter(args) {
        if (m.name.includes("sendSidebarItems:")) {
          dumpSidebarArray(args[2], `${tag} ${m.name}`);
        } else if (m.name.includes("sendRecommendations:")) {
          console.log(
            `${tag} recommendations complete=${objStr(args[2])} incomplete=${objStr(args[3])} subs=${objStr(args[4])}`,
          );
        } else if (m.name.includes("sendVolumeCategories:")) {
          console.log(`${tag} volumeCategories mount=${objStr(args[3])}`);
          dumpSidebarArray(args[2], `${tag} volume-cats`);
        }
      },
    });
    console.log(`hooked ${m.name}`);
    n++;
  }
  return n;
}

setImmediate(() => {
  const hooks = [];
  hooks.push(
    hookResolver("-[Storage.SizesController sendSidebarItems:]", "appex"),
  );
  hooks.push(
    hookResolver(
      "-[Storage.SizesController sendRecommendations:incompleteRecommendations:optimiseStorageSubRecommendations:]",
      "appex",
    ),
  );
  hooks.push(
    hookResolver("-[STMStorageController sendSidebarItems:]", "service"),
  );
  for (const m of new ApiResolver("objc").enumerateMatches(
    "-[STMInfoSidebarItem setSize:]",
  )) {
    Interceptor.attach(m.address, {
      onEnter(args) {
        const self = new ObjC.Object(args[0]);
        const title = self.respondsToSelector_("localizedTitle")
          ? objStr(self.localizedTitle())
          : "";
        const ext = self.respondsToSelector_("extensionIdentifier")
          ? objStr(self.extensionIdentifier())
          : "";
        console.log(
          `stm-setSize title=${title} ext=${ext} size=${objStr(args[2])}`,
        );
      },
    });
    console.log(`hooked ${m.name}`);
    hooks.push(1);
  }
  hooks.push(
    hookResolver("-[STMStorageController resetAndSendSidebarItems]", "service"),
  );
  console.log(
    `trace-storage-stm ready pid=${Process.id} hooks=${hooks.reduce((a, b) => a + b, 0)}`,
  );
  // Keep the agent alive while attached (batch mode otherwise exits immediately).
  setInterval(function () {}, 60_000);
});