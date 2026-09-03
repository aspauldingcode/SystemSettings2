// Discovery-only Frida hooks for the live Wi-Fi Settings extension.
// Attach as root when ExtensionKit denies the normal user:
// sudo frida -p <wifi-appex-pid> -l trace-wifi.js

function describeXpc(value) {
  const copyDescription = new NativeFunction(
    Module.getGlobalExportByName("xpc_copy_description"),
    "pointer",
    ["pointer"],
  );
  const free = new NativeFunction(Module.getGlobalExportByName("free"), "void", ["pointer"]);
  const description = copyDescription(value);
  if (description.isNull()) return "<null>";
  const text = description.readUtf8String();
  free(description);
  return text;
}

function hookExport(name) {
  const address = Module.findGlobalExportByName(name);
  if (address === null) return;
  Interceptor.attach(address, {
    onEnter(args) {
      const caller = DebugSymbol.fromAddress(this.returnAddress);
      console.log(`[xpc] ${name} caller=${caller}`);
      try {
        console.log(describeXpc(args[1]));
      } catch (error) {
        console.log(`[xpc-description-error] ${error}`);
      }
    },
  });
}

if (ObjC.available) {
  const resolver = new ApiResolver("objc");
  for (const match of resolver.enumerateMatches("-[* setLowDataMode:]")) {
    console.log(`[hook] ${match.name} @ ${match.address}`);
    Interceptor.attach(match.address, {
      onEnter(args) {
        console.log(`[objc] ${match.name} value=${args[2].toInt32()}`);
        console.log(
          Thread.backtrace(this.context, Backtracer.ACCURATE)
            .map(DebugSymbol.fromAddress)
            .join("\n"),
        );
      },
    });
  }
}

const xpc = Process.findModuleByName("libxpc.dylib");
const hooked = new Set();
if (xpc !== null) {
  for (const symbol of xpc.enumerateExports()) {
    if (
      symbol.type === "function" &&
      symbol.name.includes("xpc_connection_send_message") &&
      !hooked.has(symbol.address.toString())
    ) {
      hooked.add(symbol.address.toString());
      hookExport(symbol.name);
    }
  }
}
console.log(`[ready] wifi tracer pid=${Process.id}`);
