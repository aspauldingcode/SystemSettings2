// Observe Settings toggling "Share media with guests"; never call the setter.
'use strict';

if (!ObjC.available) throw new Error('Objective-C runtime unavailable');
const prefs = ObjC.classes.AMPSPublicSharingPrefs;
if (!prefs) throw new Error('AMPSPublicSharingPrefs class unavailable');

for (const selector of ['- setEnabled:', '- setEnabled:withReply:']) {
  const method = prefs[selector];
  if (!method) throw new Error(`Missing method: ${selector}`);
  Interceptor.attach(method.implementation, {
    onEnter(args) {
      console.log(`sharing-guests ${selector} value=${args[2].toInt32() & 1}`);
    },
  });
}
console.log(`sharing-guests ready pid=${Process.id}`);
