(() => {
  const send = globalThis.sidInspectorSend;
  delete globalThis.sidInspectorSend;

  function connect(host) {
    host.isHostedMode = () => false;
    host.sendMessageToBackend = send;
    host.closeWindow = () => send('close');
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
  }

  async function addCloseButton() {
    try {
      const { InspectorView, Toolbar } = await import('./ui/legacy/legacy.js');
      const button = new Toolbar.ToolbarButton('Close Developer Tools', 'cross');
      button.addEventListener(Toolbar.ToolbarButton.Events.CLICK, () => send('close'));
      const toolbar = InspectorView.InspectorView.instance().tabbedPane.rightToolbar();
      toolbar.appendToolbarItem(button);
    } catch {
      // Keep the pane dismissible if the bundled toolbar changes.
      document.addEventListener('keydown', (event) => {
        if (event.metaKey && event.altKey && event.code === 'KeyI') {
          event.preventDefault();
          send('close');
        }
      }, true);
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
