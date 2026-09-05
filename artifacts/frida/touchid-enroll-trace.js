// Discovery only. Hook Settings or ss2-tidmgmt Add Fingerprint setup.
// Attach as root: sudo /tmp/ss2-frida-tools/bin/frida -p <pid> -l this.js
// Helper: ss2-tidmgmt.app  Settings: Touch ID & Password appex
// Do not complete enrollment. Cancel the password sheet (or mid-scan).
// Keep this script small: XPC / notify / backtrace hooks crash the appex.
// Post-OK hooks (evaluatePolicy / getCredentialsData / presentEnrollmentSheet)
// only fire if someone clicks OK — do not type the login password.

function hook(klassName, sel) {
  const klass = ObjC.classes[klassName];
  if (!klass || !klass[sel]) {
    console.log("missing " + klassName + " " + sel);
    return;
  }
  Interceptor.attach(klass[sel].implementation, {
    onEnter(args) {
      console.log(sel);
      if (sel.indexOf("evaluatePolicy") !== -1) {
        console.log("  LAPolicy=" + args[2].toInt32());
      }
      if (sel.indexOf("comingFromApplePay") !== -1) {
        console.log("  comingFromApplePay=" + args[3].toInt32() +
          " enrollFingerAfterKeyboard=" + args[4].toInt32());
      }
    },
  });
}

if (!ObjC.available) {
  console.log("ObjC not available");
} else {
  console.log("pid=" + Process.id);
  hook("SecurityShared", "- performEnrollmentInWindow:comingFromApplePay:enrollFingerAfterKeyboard:passwordChangeHandler:completionHandler:");
  hook("SecurityShared", "- performFingerprintAdditionChecksInWindow:passwordChangeHandler:completionHandler:");
  hook("SecurityShared", "- performKeyboardEnrollmentInWindow:thenEnrollFinger:passwordChangeHandler:completionHandler:");
  hook("SecurityShared", "- presentEnrollmentSheetInWindow:withData:completionHandler:");
  hook("SecurityShared", "- presentPairingSheetInWindow:completionHandler:");
  hook("SecurityShared", "- handlePasswordIfNecessary:withTitle:inWindow:completionHandler:");
  hook("SecurityShared", "- enrollResult:bkIdentity:");
  hook("SecurityShared", "- cancelTouchIDEnrollment");
  hook("SecurityShared", "- setParentWindowForEnrollment:");
  hook("SecurityShared", "- displayViewController:");
  hook("SecurityShared", "- updateEnrollmentState");
  hook("LAContext", "- evaluatePolicy:localizedReason:reply:");
  hook("LAContext", "- generateAuthToken");
  hook("PSBiometricIdentity", "+ getCredentialsData:ctp:");
  hook("PSBiometricIdentity", "+ remainingIdentityCountForUser:");
  hook("PasswordManager", "- promptForPasswordInWindow:withTitle:completionHandler:");
  hook("PasswordManager", "- promptForPasswordInWindow:withTitle:");
  hook("BiometricKitUI", "+ getEnrollUIViewController:bundleName:");
  const sec = ObjC.classes.SecurityShared;
  if (sec && sec["- shouldAllowTouchIDInteractions"]) {
    try {
      const inst = sec.sharedSecurityAccess();
      console.log("shouldAllowTouchIDInteractions=" + inst.shouldAllowTouchIDInteractions());
    } catch (e) {
      console.log("shouldAllowTouchIDInteractions probe failed: " + e);
    }
  }
  console.log("touchid-enroll-trace ready");
}
