function describe(pointer) {
  if (pointer.isNull()) return "null";
  try {
    return new ObjC.Object(pointer).toString();
  } catch (_) {
    return pointer.toString();
  }
}

[
  ["SecItemAdd", 1],
  ["SecItemUpdate", 2],
  ["SecItemDelete", 1],
  ["SCPreferencesSetValue", 3],
  ["CFPreferencesSetValue", 5],
].forEach(function (entry) {
  const name = entry[0];
  const count = entry[1];
  const target = Module.findGlobalExportByName(name);
  if (target === null) return;
  Interceptor.attach(target, {
    onEnter(args) {
      const values = [];
      for (let index = 0; index < count; index++) {
        values.push(describe(args[index]));
      }
      console.log(name + " " + values.join(" | "));
    },
    onLeave(result) {
      console.log(name + " => " + result.toInt32());
    },
  });
});
