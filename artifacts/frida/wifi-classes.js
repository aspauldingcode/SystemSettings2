const pattern = /(wifi|scan|proxy|network|profile)/i;

Object.keys(ObjC.classes)
  .filter((name) => pattern.test(name))
  .sort()
  .forEach((name) => {
    const methods = ObjC.classes[name].$ownMethods.filter((method) =>
      pattern.test(method),
    );
    if (methods.length > 0) {
      console.log(name + "\n  " + methods.join("\n  "));
    }
  });
