// Both calls run in the page's isolated world. Remember the exact field that the user offered
// after their click, so changing focus or rebuilding the form while the server replies is safe.
(origin, address) => {
  if (location.origin !== origin || location.protocol !== "https:") return false;
  const field = document.activeElement;
  const email = field instanceof HTMLInputElement && (field.type === "email" ||
    (field.type === "text" && field.autocomplete.toLowerCase().split(/\s+/).includes("email")));
  if (address === null) {
    globalThis.__sidAliasField = email && !field.disabled && !field.readOnly ? field : null;
    return globalThis.__sidAliasField !== null;
  }
  const target = globalThis.__sidAliasField;
  globalThis.__sidAliasField = null;
  if (!email || target !== field || !field.isConnected || field.disabled || field.readOnly) return false;
  Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(field, address);
  field.dispatchEvent(new Event("input", {bubbles: true, composed: true}));
  field.dispatchEvent(new Event("change", {bubbles: true}));
  return true;
}
