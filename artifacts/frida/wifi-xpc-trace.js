const describeAddress = Module.findGlobalExportByName("xpc_copy_description");
const freeAddress = Module.findGlobalExportByName("free");
const describe =
  describeAddress === null
    ? null
    : new NativeFunction(describeAddress, "pointer", ["pointer"]);
const free =
  freeAddress === null ? null : new NativeFunction(freeAddress, "void", ["pointer"]);
const interesting = /(proxy|credential|password|127\\.0\\.0\\.1|8001|networkservice)/i;

function describeXpc(value) {
  if (describe === null || value.isNull()) return "";
  const text = describe(value);
  if (text.isNull()) return "";
  const result = text.readUtf8String();
  if (free !== null) free(text);
  return result;
}

[
  "xpc_connection_send_message",
  "xpc_connection_send_message_with_reply",
  "xpc_connection_send_message_with_reply_sync",
].forEach((name) => {
  const target = Module.findGlobalExportByName(name);
  if (target === null) return;
  Interceptor.attach(target, {
    onEnter(args) {
      const message = describeXpc(args[1]);
      if (interesting.test(message)) {
        console.log(name + "\n" + message);
      }
    },
  });
});
