const session = ObjC.classes.SFRemoteHotspotSession;
console.log(session.$ownMethods.join("\n"));
console.log("---");
const proto = ObjC.protocols.SFRemoteHotspotClient;
console.log("client-proto=" + proto);
if (proto) {
  console.log(Object.keys(proto.methods || {}).join("\n"));
}
const instances = ObjC.chooseSync(session);
console.log("sessions=" + instances.length);
instances.forEach((item) => {
  console.log(item);
  try {
    console.log("delegate=" + item.delegate());
  } catch (error) {
    console.log("delegate-error=" + error);
  }
});
