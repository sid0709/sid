async snapshot => {
    const start = performance.now();
    const tick = await new Promise(resolve => {
        const frame = requestAnimationFrame(() => { clearTimeout(timeout); resolve(true); });
        const timeout = setTimeout(() => { cancelAnimationFrame(frame); resolve(false); }, 180);
    });
    const frame = {
        visible: document.visibilityState === "visible",
        focused: document.hasFocus(),
        rafMs: tick ? Math.round(performance.now() - start) : null,
        timedOut: !tick
    };
    return Object.assign(snapshot(), {frame});
}
