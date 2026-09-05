const managerClass = ObjC.classes.CWFUIScanManager;

ObjC.choose(managerClass, {
  onMatch(manager) {
    try {
      const results = manager.cachedScanResultsForInterface_("en0");
      const count = results.count().valueOf();
      console.log("scan-count=" + count);
      for (let index = 0; index < count; index++) {
        const result = results.objectAtIndex_(index);
        console.log(
          [
            result.networkName().toString(),
            "wifi6e=" + result.isWiFi6E().valueOf(),
            "flags=" + result.networkFlags().valueOf(),
          ].join(" | "),
        );
      }
    } catch (error) {
      console.log("scan-error=" + error);
    }
  },
  onComplete() {
    console.log("scan-complete");
  },
});
