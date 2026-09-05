const interesting = Object.keys(ObjC.classes).filter((name) =>
  /Hotspot|CWFScan|CWFUIScan|Continuity|Instant/i.test(name),
);
console.log("classes=" + interesting.join(","));
interesting.forEach((name) => {
  const methods = ObjC.classes[name].$ownMethods.filter((method) =>
    /hotspot|scan|network|ssid|cached|nearby|phone/i.test(method),
  );
  if (methods.length) {
    console.log(name + "\n  " + methods.join("\n  "));
  }
});

function dumpScan(label, collection) {
  if (collection === null || collection === undefined) {
    console.log(label + "=null");
    return;
  }
  try {
    const iterator = collection.objectEnumerator
      ? collection.objectEnumerator()
      : collection;
    let item;
    let count = 0;
    while ((item = iterator.nextObject()) !== null) {
      count += 1;
      let ssid = "";
      try {
        ssid = item.ssid ? item.ssid() : item;
      } catch (error) {
        ssid = item.toString();
      }
      let hotspot = "";
      try {
        hotspot = item.isPersonalHotspot ? item.isPersonalHotspot() : "";
      } catch (error) {
        hotspot = "";
      }
      console.log(label + " | " + ssid + " | hotspot=" + hotspot + " | " + item.$className);
    }
    console.log(label + "-count=" + count);
  } catch (error) {
    console.log(label + "-error=" + error);
  }
}

if (ObjC.classes.CWFUIScanManager) {
  const manager = ObjC.classes.CWFUIScanManager.alloc().init();
  console.log("scan-manager=" + manager);
  try {
    dumpScan("cached", manager.cachedScanResultsForInterface_("en0"));
  } catch (error) {
    console.log("cached-error=" + error);
  }
}

if (ObjC.classes.CWFHotspotClientManager) {
  const manager = ObjC.classes.CWFHotspotClientManager.alloc().init();
  console.log("hotspot-manager=" + manager);
  const methods = manager.$methods.filter((method) =>
    /hotspot|client|list|nearby/i.test(method),
  );
  console.log("hotspot-manager-methods=" + methods.join(","));
}
