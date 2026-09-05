// Discovery only. Watch a live Add Fingerprint enroll.
// sudo /tmp/ss2-frida-tools/bin/frida -p <pid> -l this.js
// Attach to Touch ID & Password appex or ss2-tidmgmt.
// Method-only. No XPC / notify (those crash the appex).

function log() {
  const parts = [];
  for (let i = 0; i < arguments.length; i++) {
    parts.push(String(arguments[i]));
  }
  console.log(new Date().toISOString() + " " + parts.join(" "));
}

function hookSel(klass, sel) {
  if (!klass || !klass[sel]) {
    return false;
  }
  try {
    Interceptor.attach(klass[sel].implementation, {
      onEnter(args) {
        let extra = "";
        if (sel.indexOf("evaluatePolicy") !== -1) {
          extra = " LAPolicy=" + args[2].toInt32();
        }
        if (sel.indexOf("comingFromApplePay") !== -1) {
          extra =
            " applePay=" +
            args[3].toInt32() +
            " afterKeyboard=" +
            args[4].toInt32();
        }
        if (sel.indexOf("enrollResult") !== -1) {
          extra = " result=" + args[2].toInt32() + " ident=" + args[3];
        }
        if (sel.indexOf("bundleName") !== -1 && args[3]) {
          try {
            extra = " bundle=" + new ObjC.Object(args[3]).toString();
          } catch (e) {
            extra = "";
          }
        }
        if (sel.toLowerCase().indexOf("progress") !== -1) {
          extra = " a2=" + args[2] + " i32=" + args[2].toInt32();
        }
        log(klass.$className, sel + extra);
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
    return;
  }
  sels.forEach((sel) => {
    if (!hookSel(klass, sel)) {
      log("missing", klassName, sel);
    }
  });
}

if (!ObjC.available) {
  log("ObjC not available");
} else {
  log("pid=" + Process.id);
  hookNamed("SecurityShared", [
    "- performEnrollmentInWindow:comingFromApplePay:enrollFingerAfterKeyboard:passwordChangeHandler:completionHandler:",
    "- performFingerprintAdditionChecksInWindow:passwordChangeHandler:completionHandler:",
    "- performKeyboardEnrollmentInWindow:thenEnrollFinger:passwordChangeHandler:completionHandler:",
    "- presentEnrollmentSheetInWindow:withData:completionHandler:",
    "- handlePasswordIfNecessary:withTitle:inWindow:completionHandler:",
    "- enrollResult:bkIdentity:",
    "- cancelTouchIDEnrollment",
    "- setParentWindowForEnrollment:",
    "- displayViewController:",
    "- updateEnrollmentState",
  ]);
  hookNamed("LAContext", [
    "- evaluatePolicy:localizedReason:reply:",
    "- evaluatePolicy:options:reply:",
  ]);
  hookNamed("PSBiometricIdentity", [
    "+ getCredentialsData:ctp:",
    "+ remainingIdentityCountForUser:",
    "+ identitiesForUID:",
    "+ setName:forIdentity:",
  ]);
  hookNamed("PasswordManager", [
    "- promptForPasswordInWindow:withTitle:completionHandler:",
  ]);
  hookNamed("BiometricKitUI", [
    "+ getEnrollUIViewController:bundleName:",
    "+ sharedInstance",
  ]);

  const want = /enroll|progress|finger|lift|place|phase|credential|authToken/i;
  let hooked = 0;
  ObjC.enumerateLoadedClasses({
    onMatch(name) {
      if (
        name.indexOf("Biometric") === -1 &&
        name.indexOf("BKUI") === -1 &&
        name.indexOf("BKDevice") === -1 &&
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
        if (want.test(sel) && hooked < 80) {
          if (hookSel(klass, sel)) {
            hooked++;
          }
        }
      }
    },
    onComplete() {
      log("dynamic enroll hooks=" + hooked);
      try {
        const sec = ObjC.classes.SecurityShared.sharedSecurityAccess();
        log(
          "shouldAllowTouchIDInteractions=" +
            sec.shouldAllowTouchIDInteractions()
        );
      } catch (e) {
        log("shouldAllow probe failed");
      }
      log("touchid-enroll-watch ready — start Add Fingerprint");
    },
  });
}
