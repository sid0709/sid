(() => {
  // Runs first in the front-end's renderer (see renderer.rs). Chromium's own window would take
  // the front-end's calls to its host; here they go to Sid's engine, which carries them to the
  // page's DevTools session and back.
  const send = globalThis.sidInspectorSend;
  delete globalThis.sidInspectorSend;

  // The front-end's own modules, loaded by the front-end itself, for the few things Sid asks of
  // it from outside. They are looked up when needed, so a change to them only costs that thing.
  async function legacy() {
    return import('./ui/legacy/legacy.js');
  }

  globalThis.sidShowPanel = async (panel) => {
    try {
      const { InspectorView } = await legacy();
      await InspectorView.InspectorView.instance().showPanel(panel);
    } catch {
      // The panel stays where it was.
    }
  };

  // The front-end's "select an element in the page to inspect it" switch.
  globalThis.sidPickElement = async () => {
    try {
      const { ActionRegistry } = await legacy();
      await ActionRegistry.ActionRegistry.instance().getAction('elements.toggle-element-search').execute();
    } catch {
      // Nothing to pick with.
    }
  };

  function connect(host) {
    host.isHostedMode = () => false;
    host.sendMessageToBackend = send;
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
    } catch {
      // The keys above still close the tools when the bundled toolbar changes.
    }
  }

  if (globalThis.InspectorFrontendHost) {
    connect(globalThis.InspectorFrontendHost);
  } else {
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
