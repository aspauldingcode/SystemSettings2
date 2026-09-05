const client = ObjC.classes.CWWiFiClient.sharedWiFiClient();
const iface = client.interface();
const error = Memory.alloc(Process.pointerSize);
error.writePointer(ptr(0));
const networks = iface.scanForNetworksWithName_error_(ptr(0), error);
if (networks === null) {
  console.log("scan-error=" + error.readPointer());
} else {
  const iterator = networks.objectEnumerator();
  let network;
  let hotspots = 0;
  while ((network = iterator.nextObject()) !== null) {
    const ssid = network.ssid();
    if (ssid === null) {
      continue;
    }
    const hotspot = network.isPersonalHotspot();
    if (hotspot) {
      hotspots += 1;
    }
    const record = network.scanRecord();
    const keys = record !== null ? record.allKeys().toString() : "";
    if (hotspot || /hotspot|PHONE|iPhone|iPad/i.test(ssid.toString() + keys)) {
      console.log(ssid + " | hotspot=" + hotspot + " | keys=" + keys);
    }
  }
  console.log("hotspot-count=" + hotspots);
}
