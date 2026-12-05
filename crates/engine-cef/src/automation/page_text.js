() => {
  // A page's words for the agent to read as reference: its title, address and visible text.
  const text = (document.body?.innerText || "").replace(/\n{3,}/g, "\n\n").trim();
  return { title: document.title || "", url: location.href, text: text.slice(0, 8000) };
}
