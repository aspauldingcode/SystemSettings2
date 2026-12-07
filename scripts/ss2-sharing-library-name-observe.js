// Observe the Settings-driven Library Name commit without reading names or invoking setters.
'use strict';

if (!ObjC.available) throw new Error('Objective-C runtime unavailable');
const selector = '- setSharedLibraryName:withReply:';
const method = ObjC.classes.AMPSSharingPrefs?.[selector];
if (!method) throw new Error(`Missing AMPSSharingPrefs ${selector}`);

Interceptor.attach(method.implementation, {
  onEnter(args) {
    console.log(`sharing-library-name ${selector} hasName=${!args[2].isNull()}`);
  },
});
console.log(`sharing-library-name ready pid=${Process.id}`);
