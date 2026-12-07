if (!document.body || document.querySelector('input[type="password"]')) return '';
if (document.getElementsByTagName('*').length > 20000) return '';
const copy = document.cloneNode(true);
for (const element of copy.querySelectorAll('form, input, textarea, select, iframe, [hidden], [aria-hidden="true"], [contenteditable]')) {
  element.remove();
}
try {
  const article = new Readability(copy, {maxElemsToParse: 20000}).parse();
  return (article?.textContent || '').slice(0, 50000).replace(/\s+/g, ' ').trim();
} catch (_) {
  return '';
}
