const ssidText = "Bubbles";
const bytes = Memory.allocUtf8String(ssidText);
const ssid = ObjC.classes.NSData.dataWithBytes_length_(
  bytes,
  ssidText.length,
);
const output = Memory.alloc(Process.pointerSize);
output.writePointer(ptr(0));
const address = Module.findGlobalExportByName("CWKeychainFindWiFiPassword");
if (address === null) {
  console.log("lookup-symbol=missing");
} else {
  const lookup = new NativeFunction(address, "int", [
    "int",
    "pointer",
    "pointer",
  ]);
  const status = lookup(1, ssid.handle, output);
  const password = output.readPointer();
  let length = 0;
  if (!password.isNull()) {
    length = new ObjC.Object(password).length().valueOf();
  }
  console.log("lookup-status=" + status + " password-length=" + length);
}
