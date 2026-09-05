function dump(label, object) {
  if (object === null || object === undefined) {
    console.log(label + "=null");
    return;
  }
  console.log(label + "=" + object + " class=" + object.$className);
}

const hotspotClass = ObjC.classes["Wi_Fi.HotspotBrowser"];
const browsers = hotspotClass ? ObjC.chooseSync(hotspotClass) : [];
console.log("hotspot-browsers=" + browsers.length);
browsers.forEach((browser, index) => {
  dump("browser." + index, browser);
  browser.$ownMethods
    .filter((method) => /device|hotspot|ssid|name|start|stop/i.test(method))
    .forEach((method) => console.log("  " + method));
  try {
    const devices = browser.devices ? browser.devices() : null;
    console.log("devices=" + devices);
  } catch (error) {
    console.log("devices-error=" + error);
  }
});

const scanClass = ObjC.classes["Wi_Fi.ScanManager"];
const scanners = scanClass ? ObjC.chooseSync(scanClass) : [];
console.log("scan-managers=" + scanners.length);
scanners.forEach((manager, index) => {
  try {
    const results = manager.scanResults ? manager.scanResults() : null;
    console.log("scan-results=" + results);
    if (results) {
      const iterator = results.objectEnumerator();
      let item;
      while ((item = iterator.nextObject()) !== null) {
        const name = item.networkName ? item.networkName() : item.SSID();
        console.log(
          "scan | " +
            name +
            " | isHotspot=" +
            item.isHotspot() +
            " | isPersonalHotspot=" +
            item.isPersonalHotspot(),
        );
      }
    }
  } catch (error) {
    console.log("scan-error=" + error);
  }
});

const sessionClass = ObjC.classes.SFRemoteHotspotSession;
console.log(
  "session-methods=" +
    sessionClass.$ownMethods.filter((method) => /hotspot|device|start|browse/i.test(method)).join(","),
);
const deviceClass = ObjC.classes.SFRemoteHotspotDevice;
console.log(
  "device-methods=" +
    deviceClass.$ownMethods
      .filter((method) => /name|ssid|device|hotspot|identifier/i.test(method))
      .join(","),
);
const liveDevices = ObjC.chooseSync(deviceClass);
console.log("live-devices=" + liveDevices.length);
liveDevices.forEach((device) => {
  console.log(
    [
      device.deviceName ? device.deviceName() : "",
      device.model ? device.model() : "",
      device.networkName ? device.networkName() : "",
      device,
    ].join(" | "),
  );
});
