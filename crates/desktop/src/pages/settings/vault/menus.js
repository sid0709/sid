  // Menus, drawn as the Mac's.

  let menus = [];

  function closeMenus() {
    for (const menu of menus) menu.remove();
    menus = [];
  }

  /** A menu at `left`, `top`. A submenu with no room there opens on the other side of its parent,
      whose left edge is `before`. */
  function menu(items, left, top, level = 0, before = null) {
    while (menus.length > level) menus.pop().remove();
    const box = el('div', 'vc-menu');
    box.setAttribute('role', 'menu');
    for (const item of items) {
      if (item === null) {
        box.append(el('div', 'vc-separator'));
        continue;
      }
      const choice = button('vc-choice', '');
      choice.setAttribute('role', 'menuitem');
      choice.append(el('span', '', item.label));
      choice.disabled = !!item.disabled;
      if (item.items) {
        const arrow = el('span', 'vc-arrow');
        arrow.innerHTML = icon('chevron', 10);
        choice.append(arrow);
        const unfold = () => {
          if (choice.disabled || choice.classList.contains('vc-open')) return;
          const bounds = choice.getBoundingClientRect();
          choice.classList.add('vc-open');
          menu(item.items, bounds.right + 2, bounds.top - 5, level + 1, bounds.left - 2);
        };
        choice.addEventListener('pointerenter', unfold);
        choice.addEventListener('click', unfold);
      } else {
        choice.addEventListener('pointerenter', () => {
          while (menus.length > level + 1) menus.pop().remove();
          box.querySelector('.vc-open')?.classList.remove('vc-open');
        });
        choice.addEventListener('click', () => {
          closeMenus();
          item.run();
        });
      }
      box.append(choice);
    }
    document.body.append(box);
    menus.push(box);
    const { width, height } = box.getBoundingClientRect();
    if (before !== null && left + width > innerWidth - 8) left = before - width - 5;
    box.style.left = `${Math.max(8, Math.min(left, innerWidth - width - 8))}px`;
    box.style.top = `${Math.max(8, Math.min(top, innerHeight - height - 8))}px`;
    return box;
  }

  function dropDown(anchor, items) {
    const bounds = anchor.getBoundingClientRect();
    const box = menu(items, bounds.left, bounds.bottom + 4);
    box.querySelector('.vc-choice:not(:disabled)')?.focus({ preventScroll: true });
  }

  document.addEventListener('pointerdown', event => {
    if (menus.length && !event.target.closest('.vc-menu')) closeMenus();
  }, { capture: true, signal: life });
  document.addEventListener('keydown', event => {
    if (!menus.length) return;
    const box = menus[menus.length - 1];
    const choices = Array.from(box.querySelectorAll('.vc-choice:not(:disabled)'));
    const at = choices.indexOf(document.activeElement);
    if (event.key === 'Escape') closeMenus();
    else if (event.key === 'ArrowDown') choices[(at + 1) % choices.length]?.focus();
    else if (event.key === 'ArrowUp') choices[(at + choices.length - 1) % choices.length]?.focus();
    else if (event.key === 'ArrowRight' && choices[at]?.querySelector('.vc-arrow')) {
      choices[at].click();
      menus[menus.length - 1].querySelector('.vc-choice:not(:disabled)')?.focus();
    } else if (event.key === 'ArrowLeft' && menus.length > 1) menus.pop().remove();
    else return;
    event.preventDefault();
    event.stopPropagation();
  }, { capture: true, signal: life });
  document.querySelector('.scroll')?.addEventListener('scroll', closeMenus, { passive: true, signal: life });
  addEventListener('resize', closeMenus, { signal: life });
  addEventListener('blur', closeMenus, { signal: life });
  life.addEventListener('abort', closeMenus);

  importButton.addEventListener('click', () => {
    const others = state?.others ?? [];
    dropDown(importButton, [
      { label: 'Files…', run: () => send({ op: 'import-files' }) },
      { label: 'Folder…', run: () => send({ op: 'import-folder' }) },
      null,
      {
        label: 'From Another Profile',
        disabled: !others.length,
        items: others.map(other => ({ label: other.label, disabled: other.empty, run: () => copyProfile(other) })),
      },
    ]);
  });

  function fileMenu(anchor, item) {
    const { id } = item.dataset;
    dropDown(anchor, [
      { label: 'Analyze again', disabled: item.dataset.locked === 'true' || state.busy, run: () => send({ op: 'analyze-again', id }) },
      null,
      { label: 'Open', run: () => send({ op: 'open', id }) },
      { label: root.dataset.reveal, run: () => send({ op: 'reveal', id }) },
      null,
      { label: 'Remove from the vault', run: () => send({ op: 'remove', id }) },
    ]);
  }

