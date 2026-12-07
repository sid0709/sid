(() => {
  // Runs first in the front-end's renderer (see renderer.rs). Chromium's own window would take
  // the front-end's calls to its host; here they go to Sid's engine, which carries them to the
  // page's DevTools session and back.
  const send = globalThis.sidInspectorSend;
  delete globalThis.sidInspectorSend;

  // What the engine writes to Sid's Developer Tools log (inspector/log.rs): what the shim did and
  // what went wrong in the front-end, a few lines, never what a page holds.
  let noted = 0;
  function note(text) {
    if (noted++ < 30) {
      send('log:' + text);
    }
  }
  let sent = 0;
  const forward = (message) => {
    sent++;
    return send(message);
  };
  globalThis.addEventListener('error', (event) => {
    const file = String(event.filename).split('/').slice(-2).join('/');
    note(`error ${event.message} (${file}:${event.lineno})`);
  });
  globalThis.addEventListener('unhandledrejection', (event) => {
    const reason = event.reason;
    note(`rejection ${String(reason && reason.message ? reason.message : reason).slice(0, 160)}`);
  });

  // The front-end's own modules, loaded by the front-end itself, for the few things Sid asks of
  // it from outside. They are looked up when needed, so a change to them only costs that thing.
  async function legacy() {
    return import('./ui/legacy/legacy.js');
  }

  globalThis.sidShowPanel = async (panel) => {
    try {
      const { InspectorView } = await legacy();
      await InspectorView.InspectorView.instance().showPanel(panel);
    } catch (error) {
      // The panel stays where it was.
      note(`showPanel ${panel}: ${String(error).slice(0, 120)}`);
    }
  };

  // The front-end's "select an element in the page to inspect it" switch.
  globalThis.sidPickElement = async () => {
    try {
      const { ActionRegistry } = await legacy();
      await ActionRegistry.ActionRegistry.instance().getAction('elements.toggle-element-search').execute();
    } catch (error) {
      // Nothing to pick with.
      note(`pickElement: ${String(error).slice(0, 120)}`);
    }
  };

  // What the front-end holds a few seconds after it started, for the log: how many requests went
  // out through the hook, whether the hook is still the front-end's host, and what targets the
  // front-end has made. A front-end that has no target shows no page.
  async function snapshot(label) {
    const parts = [label, `sent=${sent}`];
    const host = globalThis.InspectorFrontendHost;
    parts.push(`hook=${Boolean(host) && host.sendMessageToBackend === forward}`);
    parts.push(`api=${typeof globalThis.DevToolsAPI}/${typeof globalThis.InspectorFrontendAPI}`);
    try {
      const sdk = await import('./core/sdk/sdk.js');
      const manager = sdk.TargetManager.TargetManager.instance();
      const root = manager.rootTarget();
      parts.push(`targets=${manager.targets().length}`);
      parts.push(`root=${root ? root.type() : 'none'}`);
    } catch (error) {
      parts.push(`sdk=${String(error).slice(0, 100)}`);
    }
    note(parts.join(' '));
  }

  function connect(host) {
    host.isHostedMode = () => false;
    host.sendMessageToBackend = forward;
    host.closeWindow = () => send('close');
    // A link of the front-end opens in a tab of the window the page is in.
    host.openInNewTab = (url) => send('open:' + String(url));
    // Chromium normally resolves this when its own DevTools window attaches.
    globalThis.DevToolsAPI?.setInitialTargetId?.(null);

    const ready = host.readyForTest?.bind(host);
    host.readyForTest = () => {
      ready?.();
      send('ready');
    };
    const loaded = host.loadCompleted?.bind(host);
    host.loadCompleted = () => {
      loaded?.();
      addCloseButton();
    };
    addKeys();
    note('host connected');
    setTimeout(() => snapshot('after 3s'), 3000);
    setTimeout(() => snapshot('after 10s'), 10000);
  }

  // The keys of Chrome's own DevTools that belong to the window around them: closing the tools
  // again with the key that opened them, and the console's.
  function addKeys() {
    const mac = /Mac/.test(navigator.platform);
    document.addEventListener('keydown', (event) => {
      const toggle = event.code === 'F12'
        || (mac ? event.metaKey && event.altKey && event.code === 'KeyI'
                : event.ctrlKey && event.shiftKey && event.code === 'KeyI');
      const showConsole = mac ? event.metaKey && event.altKey && event.code === 'KeyJ'
                          : event.ctrlKey && event.shiftKey && event.code === 'KeyJ';
      if (toggle) {
        event.preventDefault();
        event.stopPropagation();
        send('close');
      } else if (showConsole) {
        event.preventDefault();
        event.stopPropagation();
        globalThis.sidShowPanel('console');
      }
    }, true);
  }

  // Chrome's own close button is in the toolbar already, hidden because these tools are not
  // docked in a window of Chromium's; it closes through `closeWindow` above.
  async function addCloseButton() {
    try {
      const { DockController } = await legacy();
      DockController.DockController.instance().closeButton.setVisible(true);
      return;
    } catch {
      // Not found under that name: a button of ours below.
    }
    try {
      const { InspectorView, Toolbar } = await legacy();
      const button = new Toolbar.ToolbarButton('Close Developer Tools', 'cross');
      button.addEventListener(Toolbar.ToolbarButton.Events.CLICK, () => send('close'));
      const toolbar = InspectorView.InspectorView.instance().tabbedPane.rightToolbar();
      toolbar.appendToolbarItem(button);
    } catch (error) {
      // The keys above still close the tools when the bundled toolbar changes.
      note(`close button: ${String(error).slice(0, 120)}`);
    }
  }

  if (globalThis.InspectorFrontendHost) {
    note('shim installed, host already there');
    connect(globalThis.InspectorFrontendHost);
  } else {
    note('shim installed, host awaited');
    Object.defineProperty(globalThis, 'InspectorFrontendHost', {
      configurable: true,
      set(host) {
        Object.defineProperty(globalThis, 'InspectorFrontendHost', {
          configurable: true, writable: true, value: host,
        });
        connect(host);
      },
    });
  }
})();
