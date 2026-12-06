// The task manager keeps its list current: once a second it asks for its own page again and swaps
// the list in. What this page does ends with it (`settingsLife`, in settings.js).
(() => {
  const life = settingsLife.signal;
  async function refresh() {
    if (life.aborted) return;
    try {
      if (!document.hidden) {
        const response = await fetch(location.href, {cache: 'no-store', signal: life});
        if (response.ok) {
          const doc = new DOMParser().parseFromString(await response.text(), 'text/html');
          const next = doc.getElementById('tasks-list');
          const list = document.getElementById('tasks-list');
          // Not while a row's button is being pressed: the press would land on a new button.
          if (next && list && !life.aborted && !list.matches(':active') && !list.querySelector(':active')) {
            list.innerHTML = next.innerHTML;
          }
        }
      }
    } catch {}
    if (!life.aborted) setTimeout(refresh, 1000);
  }
  setTimeout(refresh, 1000);
})();
