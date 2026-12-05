(origin, password) => {
  if (window.top !== window || location.origin !== origin || location.protocol !== "https:") return null;
  const field = document.activeElement;
  const usable = (each) =>
    each instanceof HTMLInputElement && !each.disabled && !each.readOnly && each.getClientRects().length > 0;
  if (!usable(field) || field.type !== "password") return null;
  const token = (each) => String(each.autocomplete || "").toLowerCase();
  const scope = field.form ? [...field.form.elements] : [...document.querySelectorAll("input")].slice(0, 512);
  // The new password's field and its repeat; a change form keeps its current password as it is.
  const targets = scope.filter(
    (each) =>
      usable(each) &&
      each.type === "password" &&
      !token(each).includes("current-password") &&
      (each === field || !each.value),
  );
  let count = 0;
  for (const target of targets) {
    const setter = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(target), "value")?.set;
    if (!setter || !target.isConnected) continue;
    setter.call(target, password);
    target.dispatchEvent(new Event("input", { bubbles: true }));
    target.dispatchEvent(new Event("change", { bubbles: true }));
    count++;
  }
  const texts = scope.filter((each) => usable(each) && ["text", "email", "tel"].includes(each.type) && each.value);
  const named = texts.find((each) => /username|email/.test(token(each)));
  const before = texts.filter((each) => scope.indexOf(each) < scope.indexOf(field));
  const user = String((named || before[before.length - 1])?.value ?? "").slice(0, 256);
  return { count, user };
}
