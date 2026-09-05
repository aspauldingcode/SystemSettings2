const clientClass = ObjC.classes.CWWiFiClient;
if (clientClass === undefined) {
  console.log("CWWiFiClient unavailable");
} else {
  const client = clientClass.sharedWiFiClient();
  const iface = client.interface();
  console.log("interface=" + iface);
  console.log(
    iface.$methods.filter((method) => /scanForNetworks/.test(method)).join("\n"),
  );
  const error = Memory.alloc(Process.pointerSize);
  error.writePointer(ptr(0));
  try {
    const networks = iface.scanForNetworksWithName_error_(ptr(0), error);
    if (networks === null) {
      console.log("scan-error=" + error.readPointer());
    } else {
      const iterator = networks.objectEnumerator();
      let network;
      let count = 0;
      while ((network = iterator.nextObject()) !== null) {
        const ssid = network.ssid();
        if (ssid === null) {
          continue;
        }
        const security = [];
        for (let mode = 0; mode <= 15; mode++) {
          if (network.supportsSecurity_(mode)) {
            security.push(mode);
          }
        }
        console.log(
          [
            ssid.toString(),
            "rssi=" + network.rssiValue().valueOf(),
            "channel=" + network.wlanChannel().channelNumber().valueOf(),
            "security=" + security.join(","),
          ].join(" | "),
        );
        count++;
      }
      console.log("scan-count=" + count);
    }
  } catch (exception) {
    console.log("scan-exception=" + exception);
  }
}
