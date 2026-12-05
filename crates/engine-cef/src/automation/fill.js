(origin, values) => {
  if (window.top !== window || location.origin !== origin || location.protocol !== "https:") return 0;

  const visible = field => field.getClientRects().length && !field.disabled && !field.readOnly &&
    field.type !== "hidden" && field.getAttribute("aria-hidden") !== "true";
  const key = field => (field.autocomplete || "").toLowerCase().trim().split(/\s+/).at(-1);
  const get = (field, token) => {
    if (!Object.hasOwn(values, token) || !visible(field)) return null;
    if (token === "current-password" && field.type !== "password") return null;
    if (token !== "current-password" && field.type === "password") return null;
    if (token === "cc-exp" && field.type === "month") {
      return values["cc-exp-year"] + "-" + values["cc-exp-month"];
    }
    return values[token];
  };
  const fields = [...document.querySelectorAll("input, select, textarea")].slice(0, 2048);
  const explicit = fields.filter(field => get(field, key(field)) !== null);
  const active = document.activeElement;
  // A verification code goes to the focused field when no field names itself one.
  const code = Object.hasOwn(values, "one-time-code") && !explicit.length &&
    active instanceof HTMLInputElement && visible(active) ? active : null;
  if (code) explicit.push(code);
  const form = active?.form || explicit[0]?.form;
  const preferred = explicit.filter(field => field.form === form);
  if (form && new URL(form.action, location.href).origin !== origin) return 0;
  if (Object.hasOwn(values, "current-password")) {
    if (!form || [...form.elements].some(field => key(field) === "new-password")) return 0;
    const candidates = [...form.elements].filter(field => field.type === "password" && visible(field));
    const password = preferred.find(field => key(field) === "current-password") ||
      (candidates.length === 1 && key(candidates[0]) !== "off" && candidates[0]);
    if (!password) return 0;
    if (!preferred.includes(password)) preferred.push(password);
    const fields = [...form.elements].filter(field => ["text", "email"].includes(field.type) && visible(field));
    if (!preferred.some(field => key(field) === "username") && fields.length === 1 && key(fields[0]) !== "off") {
      preferred.push(fields[0]);
    }
  }
  let count = 0;
  for (const field of preferred) {
    const token = field === code ? "one-time-code" : field.type === "password" ? "current-password" :
      (Object.hasOwn(values, "username") && !get(field, key(field)) ? "username" : key(field));
    const value = get(field, token);
    if (value === null || (field.tagName === "SELECT" && ![...field.options].some(option => option.value === value))) continue;
    const setter = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(field), "value")?.set;
    if (!setter || !field.isConnected) continue;
    setter.call(field, value);
    field.dispatchEvent(new Event("input", {bubbles: true}));
    field.dispatchEvent(new Event("change", {bubbles: true}));
    count++;
  }
  return count;
}
