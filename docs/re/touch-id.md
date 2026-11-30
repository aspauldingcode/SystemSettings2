# Touch ID & Password

Status: **password + fingerprint + Use Touch ID + Apple Watch** on macOS
Tahoe 26.5.1 (25F80), 2026-09-04.

## Live pane

appex: `/System/Library/ExtensionKit/Extensions/Touch ID & Password.appex`  
bundle: `com.apple.Touch-ID-Settings.extension`

Settings home (this host, AX + inject):

- **Password** — “A login password has been set for this user.” / **Change…**
- **Touch ID** — Finger 1, Add Fingerprint, then five Use Touch ID toggles
- **Apple Watch** — “Use Apple Watch to unlock your applications and your Mac.” / Alex's Apple Watch **off**

English from the live pane (loctable `en` is empty; `en_GB` / `en_AU` agree):

- A login password has been set for this user.
- Change…
- Add Fingerprint / Remove Fingerprint
- Use Touch ID to unlock your Mac
- Use Touch ID for Apple Pay
- Use Touch ID for purchases in iTunes Store, App Store, and Apple Books
- Use Touch ID for autofilling passwords
- Use Touch ID for fast user switching
- Use Apple Watch to unlock your applications and your Mac.

## Write path (same classes Settings uses)

Unsigned `BiometricKit identities:` is nil. A helper signed with the appex
entitlements (`com.apple.private.biometrickit.allow-id-mgmt`,
`allow-config`, `allow-enroll`, Safari autofill, `admin.writeconfig`)
reaches:

| Control | API |
| --- | --- |
| Login password set/change | `ADMUser setPassword:oldPassword:` |
| Login password unset | `ADMUser setNoLoginPassword` + `commitChanges` (FileVault usually refuses) |
| Fingerprint list | `PSBiometricIdentity identitiesForUID:` |
| Delete / rename | `handlePasswordIfNecessary` then `removeIdentity:` / `setName:forIdentity:` |
| Unlock / Apple Pay | Settings UI: `setCanUseTouchIDForComputerUnlock/ApplePay:inWindow:` → `handlePasswordIfNecessary` (username + password sheet) then `PSBiometricIdentity setUnlockEnabled/setApplePayEnabled:forUserId:data:error:`. Proto / `ss2` public token is `on`/`off`; helper writes that store (empty `data` when no password). Do not send proto through the password sheet. |
| Stores / autofill / FUS | `SecurityShared setCanUseTouchIDForStores/Autofill/FastUserSwitching:inWindow:completionHandler:` |
| Apple Watch | `SFAutoUnlockManager eligibleAutoUnlockDevicesWithCompletionHandler:` / `SecurityShared toggleAutoUnlockState:forDevice:usingManager:inWindow:statusUpdate:` / `disableAutoUnlockForDevice:`. Optional CLI `on,password` still calls `enableAutoUnlockWithDevice:passcode:`. |
| Enroll | Settings `startAddingFingerprint(forApplePay:enrollFingerAfterKeyboard:)` → `SecurityShared performEnrollmentInWindow:comingFromApplePay:enrollFingerAfterKeyboard:` (`NO`, `YES` on this MBA). Then checks, password sheet, skip Magic Keyboard when no `AppleMesaAccessory`, `presentEnrollmentSheetInWindow:withData:` → `BiometricKitUI` (`com.apple.preferences.touchid`). Helper hosts that setup; it does **not** open System Settings. |

This host: login password **set**, **Finger 1**
(`5BEA8D7B-C0A6-485C-889E-D7845BDB6A32`), unlock/Apple Pay/autofill/FUS/stores
**on**, Alex's Apple Watch **off**, 2 slots remaining. `bioutil -c` reports 1
template for uid 503.

`bioutil -w` prompts for the login password (not a silent store). Do not
purge the only fingerprint, change the login password, or turn Watch unlock
on in tests.

## Add Fingerprint setup (Apple Silicon, built-in Mesa)

Trapped 2026-09-04 on this MBA (Tahoe 26.5.1). Frida on
`Touch ID & Password` pid, then AX click **Add Fingerprint**. Cancelled
the password sheet. Finger 1 unchanged.

Live call order (Frida):

1. `-[SecurityShared performEnrollmentInWindow:comingFromApplePay:enrollFingerAfterKeyboard:passwordChangeHandler:completionHandler:]`
   `comingFromApplePay=0` `enrollFingerAfterKeyboard=1`
2. `-[SecurityShared performFingerprintAdditionChecksInWindow:passwordChangeHandler:completionHandler:]`
   (slots / password-set / “Fingerprint Add Throttle NOT allowed”)
3. `+[PSBiometricIdentity remainingIdentityCountForUser:]`
4. Password sheet (AX): **Enter the password for “8amps” to add a fingerprint.**
   User field disabled (`8amps`), secure Password field. Settings shows
   Cancel / OK. Bundled helper hosts the same title on
   `LACUIAuthenticationAlert` with Cancel / **Unlock**. AX tap on Cancel
   did not dismiss that alert; Escape did. Binary:
   `handlePasswordIfNecessary:withTitle:inWindow:` then
   `PasswordManager getAuthContextWithCompletionHandler:` →
   `evaluatePolicy:options:reply:` with **`LAPolicyTouchIDEnrollment`
   `0x3ef` (1007)** (Ghidra `getAuthContext` `mov w2,#0x3ef`). After OK
   the reply calls `-[LAContext externalizedContext]` (not
   `generateAuthToken` — that selector is a string only). The sheet
   injects the login password with
   `setCredential:forProcessedEvent:2 credentialType:-1`. Public
   `LAPolicy` max is companion/watch.
5. Built-in path: **no external devices attached, skipping to enrollment**
   (`AppleBiometricSensor` present, `AppleMesaAccessory` instance count 0).
   Desktops with Magic Keyboard Touch ID instead run
   `performKeyboardEnrollmentInWindow:thenEnrollFinger:` /
   `presentPairingSheetInWindow:` / `BKUIMagicKeyboardEnrollmentPrepUIDelegate`.
6. `presentEnrollmentSheetInWindow:withData:` →
   `BiometricKitUI getEnrollUIViewController:bundleName:`
   (`com.apple.preferences.touchid`). Live complete enroll 2026-09-05
   (user typed password; Finger 2
   `A6D0229F-C5C9-4F20-A819-DDD23EA4A805`; Finger 1 unchanged):

   | AX | Copy |
   | --- | --- |
   | Title | Place Your Finger |
   | First detail | Lift and rest your finger on Touch ID repeatedly. |
   | First progress | First enrollment phase, 67% completed |
   | Second detail | Keep going to capture the edges of your fingerprint. |
   | Second progress | Second enrollment phase, 67% then 100% completed |
   | Ready title | Touch ID is Ready |
   | Ready detail | Your fingerprint can be used to unlock your Mac. |
   | Ready button | Done |

   Finger 2 rows (name field + Remove) appeared on the pane during the
   second phase, before Done. Rename is `PSBiometricIdentity
   setName:forIdentity:` — public key `rename-fingerprint:<uuid-or-name>`.
7. `enrollResult:bkIdentity:` +
   `LibCall_ACMSecCredentialProviderEnrollmentStateChangedForUser`.
   Escape after the password sheet hit `updateEnrollmentState`.

Templates stay in the Secure Enclave (`AppleMesaSEPDriver` / SEP `sbio`).
Userland never sees ridge data. `AppleMesaSEPDriver` is on every Apple
Silicon Mac and is **not** a “sensor present” signal.

Crate apply is **headless**. Apple’s sheet was a host for
`BKUIFingerprintEnrollViewController startEnrollOperation`. That VC
uses `+[PSBiometricIdentity touchIDDevice]` (a live `BKDeviceTouchID`).
`+[BKDeviceManager availableDevices]` returns `BKDeviceDescriptor`
rows — wrap with `+[BKDevice deviceWithDescriptor:error:]` before
`createEnrollOperationWithError:`. Passing the descriptor itself is
an unrecognized selector (nil op, no `NSError`). Then
`BKEnrollTouchIDOperation` (`userID` is `unsigned int` / `getuid()`,
not `NSNumber` — boxing the uid made `startWithError:` return
`com.apple.BiometricKit error 1`; `credentialSet` from
`LAContext externalizedContext` after `evaluatePolicy:0x3ef`. Bare
`getCredentialsData:ctp:` + password `NSString` still calls
`aks_verify_password(-3, pass, user)` once ACM supplies the short name
(`ADMUser name`); an empty ACM user is `kIOReturnBadArgument`
`0xe00002c2`) → `startWithError:`.
Progress is `enrollOperation:percentCompleted:` /
`progressedWithTouchIDInfo:` / `finishedWithIdentity:`. First
`finishedWithIdentity:` is the center pass — then
`createExtendEnrollTouchIDOperationWithError:` + `setCredentialSet:` +
`setIdentity:` (no `setUserID:`). Live Frida 2026-09-05 (user enroll):
`finishedWithIdentity:` → `_cancelEnrollmentAndRestart:` → ~400ms →
`_showEnrollmentPhaseTwo` / `_startExtendEnrollOperation` →
`startWithError:` 1 → `updateEnrollmentState`. Edges progress is
`extendEnroll:hasUpdated:` plus `statusMessage:` 74/73 (sample),
63 (finger-on), 64/90 (lift) — not `percentCompleted:`. Helper waits
400ms after cancel, ignores center-op cancel fail, implements
`extendEnroll:hasUpdated:` (`v@:@c`). `statusMessage:client:` is
`(unsigned, Q)` not two objects.
Live Settings 2026-09-05: **6** `extendEnroll:hasUpdated:` YES, then
Settings **cancels** the extend op and `_finishEnrollmentPhaseTwo`.
Extend does **not** send `finishedWithIdentity:` or
`percentCompleted:`. Waiting for those left the helper in `edges`
forever (percent capped 95). Helper counts YES updates; at 6 it
cancels and enters phase `name`. Result `8` after that cancel is
cleanup, not fail.
Then phase `name`: unique default `Finger n` (`nextIdentityName` /
lowest free n), prompt **Name your fingerprint**, `enroll-name` +
`enroll=done`.
Duplicate names refused. Done with empty/default keeps `Finger n`.
Helper `ss2-tidmgmt.app` (`LSUIElement`, `dev.ss2.tidmgmt`)
runs that operation only — no `performEnrollmentInWindow`, no BKUI, no
LA sheet. Password is stdin (proto `auth` field). Status file is written
from those callbacks. Windowed enroll must implement
`EnrollFocusHost` (`start_graphical_enroll`); unfocus during
`place`/`edges` writes BiometricKitUI `en.ENROLL_INTERRUPTED`
(“Touch ID enrollment was interrupted.”) and cancels the helper —
same as Settings `appDidResignActive:`. Name stage does not interrupt
on unfocus. `enroll=run` via
`apply_field` is rejected so a GUI cannot skip that host.
`cancel` kills the helper (`SIGTERM` → `[op cancel]`). `enroll=done`
dismisses the name stage.

Remove Fingerprint: Settings `handlePasswordIfNecessary` title
**Enter the password for “user” to remove this fingerprint.** then
`removeIdentity:`. Crate + `ss2-tidmgmt` require that login password
(`ADMUser verifyPassword:`). `remove` / `run` are not a password.
Proto opens the same username + password sheet. Do not purge Finger 1.

Do not enter the login password in RE logs. Delete any probe print
before finishing. Finger 1 + Watch **off** stay restored.

`shouldAllowTouchIDInteractions` is a **read** of
`AlwaysAllowAutologin` (`com.apple.loginwindow`, AnyUser / CurrentHost)
OR’d with `_isTouchIDModificationRestricted` and
`managedPrefsPreventsTouchIDModification` (`allowFingerprintModification`).
Settings never writes that flag before enroll. Ghidra analysis HTTP
(`:8089`) stayed refused; arm64e IMPs from `nm` + `otool -tV`:

| Symbol | IMP |
| --- | --- |
| `shouldAllowTouchIDInteractions` | `0x100002c84` |
| `handlePasswordIfNecessary:withTitle:inWindow:` | `0x10000fb58` |
| `performEnrollmentInWindow:…` | `0x1000102c8` |
| `performFingerprintAdditionChecksInWindow:…` | `0x100010608` |
| `performKeyboardEnrollmentInWindow:thenEnrollFinger:` | `0x100010470` |
| `presentEnrollmentSheetInWindow:withData:` | `0x100009dd4` |
| `enrollResult:bkIdentity:` | `0x10000a12c` |

`performEnrollmentInWindow` (remaining > 0): preload
`+[BiometricKitUI sharedInstance]`, then
`performFingerprintAdditionChecksInWindow:`. Checks: remaining count,
optional “Fingerprint Add Throttle” `NSAlert`, then
`handlePasswordIfNecessary:` → `PasswordManager
promptForPasswordInWindow:withTitle:completionHandler:`. After OK the
continuation builds the “Enter the password for…” title, then
`presentEnrollmentSheetInWindow:withData:`:

1. `BiometricKitUI getEnrollUIViewController:` type `1`
2. set `credset` + `userid` (`setUserid:` / op `setUserID:` are
   `unsigned int` `getuid`, not `NSNumber`)
3. host the VC on an `NSWindow` (`Displaying sheet`)
4. bundle `com.apple.preferences.touchid`

`enrollResult:` treats `3` as success (`BiometricKit` +
`setName:forIdentity:` + `updateEnrollmentState` on main). `1`/`2` are
progress; `6`–`8` are failure/cancel. No IMP in that chain calls
`shouldAllowTouchIDInteractions`, so a `0` return does **not** block the
scan sheet. Live 2026-09-05: helper Frida printed
`shouldAllowTouchIDInteractions=false` while AX showed **Place Your
Finger** / First enrollment phase 84%. Cancel mid-scan still finished
**Finger 2** (`DEDD9A85-38BB-4186-B807-24FB488C75E4`); deleted
immediately. Finger 1 + Watch **off** restored. `generateAuthToken` is
not an `LAContext` instance method (Frida `missing`); string only.
Ghidra 2026-09-05 (analysis HTTP, thinned appex): after
`evaluatePolicy:0x3ef` the reply stub is `externalizedContext`. Helper
`credentials()` now follows that path (`interactionNotAllowed`,
credential type `-1`) instead of inventing an AKS pack.

Magic Keyboard pairing is the `performKeyboardEnrollmentInWindow:`
branch (`AppleMesaAccessory` count 0 on this MBA). Do not invent a
pairing apply.

Frida method-only attach to the live helper (`dev.ss2.tidmgmt`) succeeds
as root. `PasswordManager promptForPasswordInWindow:withTitle:` (no
completion) and `BiometricKitUI getEnrollUIViewController:bundleName:`
are missing until after OK. A second `enroll` while the first holds
`/tmp/ss2-tidmgmt-enroll.lock` prints `enroll already running` and
exits 0.

Do not enter the login password in RE. Delete any probe print before
finishing. Helper `enroll` reads the login password from stdin.

## ss2

```
ss2 set touch-id auth '<current>'
ss2 set touch-id new-password '<new>'
ss2 set touch-id verify '<new>'
ss2 set touch-id password run
ss2 set touch-id password '<current>,<new>'
ss2 set touch-id unlock on
ss2 set touch-id applepay off
ss2 set touch-id stores on
ss2 set touch-id autofill on
ss2 set touch-id fast-user-switching on
ss2 set touch-id apple-watch:<id> on
ss2 set touch-id apple-watch:<id> off
ss2 set touch-id enroll
ss2 set touch-id rename-fingerprint:<uuid-or-name> 'Index'
ss2 set touch-id delete-fingerprint 'Finger 1,<password>'
```

Home stays **password set + Finger 1 + Watch off**. Do not leave the login
password empty or the last print deleted.
