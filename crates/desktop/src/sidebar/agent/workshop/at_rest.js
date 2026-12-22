// Whether a page that is to be printed has all that it shows: its pictures, its style sheets and its letters. What it names and
// does not get is given once it does. It is asked again until then, in a world of its own: no script of the page runs.
() => {
  // Letters are asked for when the page is laid out.
  document.documentElement.getBoundingClientRect();
  for (const picture of document.images) {
    // One that waits until it is scrolled to would never come.
    if (picture.loading === "lazy") picture.loading = "eager";
  }
  const pictures = [...document.images].filter((picture) => picture.getAttribute("src") || picture.srcset);
  if (document.readyState !== "complete" || document.fonts.status !== "loaded" || pictures.some((picture) => !picture.complete)) return null;
  // A style sheet that did not come is one with nothing in it, and one of another site may not be looked into.
  const bare = (sheet) => {
    try {
      return !sheet.sheet?.cssRules.length;
    } catch {
      return true;
    }
  };
  const sheets = [...document.querySelectorAll('link[rel~="stylesheet" i][href]')].filter((sheet) => !sheet.disabled && !sheet.href.startsWith("data:"));
  const named = [
    ...pictures.filter((picture) => !picture.naturalWidth).map((picture) => picture.getAttribute("src") || picture.srcset),
    ...sheets.filter(bare).map((sheet) => sheet.getAttribute("href")),
    ...[...document.fonts].filter((font) => font.status === "error").map((font) => `the font ${font.family}`),
  ];
  return [...new Set(named)].map((name) => (name.length > 120 ? `${name.slice(0, 120)}…` : name));
}
