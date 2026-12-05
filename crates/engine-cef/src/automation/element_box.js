(origin, x, y) => {
  // The picture under the page menu, in page coordinates, for a capture of what shows.
  if (window.top !== window || location.origin !== origin) return null;
  let element = document.elementFromPoint(x, y);
  const picture = (node) =>
    node instanceof HTMLImageElement || node instanceof HTMLCanvasElement ||
    node instanceof HTMLVideoElement || node instanceof SVGSVGElement ||
    (node instanceof Element && getComputedStyle(node).backgroundImage !== "none");
  while (element && !picture(element)) element = element.parentElement;
  if (!element) return null;
  const box = element.getBoundingClientRect();
  const left = Math.max(box.left, 0);
  const top = Math.max(box.top, 0);
  const width = Math.min(box.right, innerWidth) - left;
  const height = Math.min(box.bottom, innerHeight) - top;
  if (width < 8 || height < 8) return null;
  return { x: left + scrollX, y: top + scrollY, width, height, alt: element.getAttribute?.("alt") || "" };
}
