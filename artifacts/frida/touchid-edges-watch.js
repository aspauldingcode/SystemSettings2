// Discovery only. Live Settings Add Fingerprint — edges / extend listen.
// sudo /tmp/ss2-frida-tools/bin/frida -p <appex-pid> -l this.js
// Method-only. No XPC / notify.

function log() {
  const parts = [new Date().toISOString()];
  for (let i = 0; i < arguments.length; i++) {
    parts.push(String(arguments[i]));
  }
  console.log(parts.join(" "));
}

function hookSel(klass, sel) {
  if (!klass || !klass[sel]) {
    return false;
  }
  try {
    Interceptor.attach(klass[sel].implementation, {
      onEnter(args) {
        let extra = "";
        try {
          if (sel.indexOf("percentCompleted") !== -1) {
            extra = " pct=" + args[3].toInt32();
          } else if (sel.indexOf("finishedWithIdentity") !== -1) {
            extra = " ident=" + args[3];
          } else if (sel.indexOf("failedWithReason") !== -1) {
            extra = " reason=" + args[3].toInt32();
          } else if (sel.indexOf("enrollResult") !== -1) {
            extra = " result=" + args[2].toInt32();
          } else if (sel.indexOf("setIdentity") !== -1) {
            extra = " ident=" + args[2];
          } else if (sel.indexOf("setUserID") !== -1 || sel.indexOf("setUserid") !== -1) {
            extra = " uid=" + args[2].toInt32();
          } else if (sel.indexOf("statusMessage") !== -1) {
            extra = " msg=" + args[2].toInt32();
          } else if (sel.indexOf("startWithError") !== -1) {
            extra = " op=" + this.context ? "" : "";
          }
        } catch (e) {}
        log(klass.$className, sel + extra);
      },
      onLeave(retval) {
        if (sel.indexOf("create") !== -1 || sel.indexOf("startWithError") !== -1) {
          log("  ->", sel, retval);
        }
      },
    });
    return true;
  } catch (e) {
    log("hook fail", klass.$className, sel, e);
    return false;
  }
}

function hookNamed(klassName, sels) {
  const klass = ObjC.classes[klassName];
  if (!klass) {
    log("missing class", klassName);
    return 0;
  }
  let n = 0;
  sels.forEach((sel) => {
    if (hookSel(klass, sel)) {
      n++;
    } else {
      log("missing", klassName, sel);
    }
  });
  return n;
}

if (!ObjC.available) {
  log("ObjC not available");
} else {
  log("pid=" + Process.id);
  hookNamed("BKDeviceTouchID", [
    "- createEnrollOperationWithError:",
    "- createExtendEnrollTouchIDOperationWithError:",
  ]);
  hookNamed("BKDevice", [
    "- createEnrollOperationWithError:",
    "- createExtendEnrollTouchIDOperationWithError:",
  ]);
  hookNamed("BKEnrollTouchIDOperation", [
    "- startWithError:",
    "- cancel",
    "- setIdentity:",
    "- setUserID:",
    "- setCredentialSet:",
    "- setDelegate:",
    "- setQueue:",
  ]);
  hookNamed("BKExtendEnrollTouchIDOperation", [
    "- startWithError:",
    "- cancel",
    "- setIdentity:",
    "- setUserID:",
    "- setCredentialSet:",
    "- setDelegate:",
    "- setQueue:",
  ]);
  hookNamed("BKUIFingerprintEnrollViewController", [
    "- startEnrollOperation",
    "- _startExtendEnrollOperation",
    "- _showEnrollmentPhaseTwo",
    "- _showEnrollmentPhaseOne",
    "- enrollOperation:percentCompleted:",
    "- enrollOperation:progressedWithTouchIDInfo:",
    "- enrollOperation:finishedWithIdentity:",
    "- enrollOperation:failedWithReason:",
    "- statusMessage:client:",
    "- statusMessage:details:client:",
    "- enrollResult:details:client:",
    "- enrollUpdate:client:",
    "- matchResult:details:client:",
    "- operationInterrupted",
  ]);
  hookNamed("SecurityShared", [
    "- enrollResult:bkIdentity:",
    "- updateEnrollmentState",
    "- cancelTouchIDEnrollment",
    "- presentEnrollmentSheetInWindow:withData:completionHandler:",
  ]);

  const extra =
    /extend|phaseTwo|phase_two|PhaseTwo|lift|rest|statusMessage|finishedWithIdentity|createEnroll|createExtend/i;
  let hooked = 0;
  ObjC.enumerateLoadedClasses({
    onMatch(name) {
      if (
        name.indexOf("BK") === -1 &&
        name.indexOf("Biometric") === -1 &&
        name.indexOf("Mesa") === -1
      ) {
        return;
      }
      const klass = ObjC.classes[name];
      if (!klass) {
        return;
      }
      const methods = klass.$ownMethods;
      for (let i = 0; i < methods.length; i++) {
        const sel = methods[i];
        if (extra.test(sel) && hooked < 60) {
          if (hookSel(klass, sel)) {
            hooked++;
          }
        }
      }
    },
    onComplete() {
      log("extra hooks=" + hooked);
      log("edges-watch ready — Add Fingerprint, then edges");
    },
  });

  const hookedImages = {};
  function hookImage(name) {
    if (hookedImages[name]) {
      return;
    }
    hookedImages[name] = true;
    log("image", name);
  }
  Process.enumerateModules().forEach((m) => {
    if (/Biometric|BKUI|Mesa|LocalAuthentication/i.test(m.name)) {
      hookImage(m.name);
    }
  });
}
