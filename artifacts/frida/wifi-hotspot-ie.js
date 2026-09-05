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
  while ((network = iterator.nextObject()) !== null) {
    const ssid = network.ssid();
    if (ssid === null) {
      continue;
    }
    const methods = network.$methods.filter((method) =>
      /hotspot|ibss|scanRecord/i.test(method),
    );
    const ie = network.informationElementData();
    const types = [];
    if (ie !== null) {
      const bytes = new Uint8Array(ie.bytes().readByteArray(ie.length()));
      let offset = 0;
      while (offset + 2 <= bytes.length) {
        const id = bytes[offset];
        const length = bytes[offset + 1];
        offset += 2;
        if (offset + length > bytes.length) {
          break;
        }
        if (id === 221 && length >= 4) {
          const oui = [bytes[offset], bytes[offset + 1], bytes[offset + 2]]
            .map((value) => value.toString(16).padStart(2, "0"))
            .join(":");
          types.push(oui + "/" + bytes[offset + 3]);
        }
        offset += length;
      }
    }
    console.log(
      [
        ssid.toString(),
        "ibss=" + network.ibss(),
        "methods=" + methods.join(","),
        "vendor-ie=" + types.join(","),
      ].join(" | "),
    );
  }
}
