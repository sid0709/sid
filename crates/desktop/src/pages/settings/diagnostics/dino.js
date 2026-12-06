(() => {
  // What this page sets on the window ends with it (`settingsLife`, in settings.js).
  const life = settingsLife.signal;
  const canvas = document.getElementById('game');
  const score = document.getElementById('score');
  if (canvas) {
    const pen = canvas.getContext('2d');
    let y = 0, velocity = 0, tick = 0, alive = true;
    let obstacles = [520];
    const jump = () => { if (!alive) { restart(); return; } if (y === 0) velocity = 11; };
    const restart = () => { y = 0; velocity = 0; tick = 0; alive = true; obstacles = [520]; requestAnimationFrame(frame); };
    const frame = () => {
      if (life.aborted) return;
      tick += 1;
      if (y > 0 || velocity !== 0) { velocity -= 0.55; y = Math.max(0, y + velocity); if (y === 0) velocity = 0; }
      obstacles = obstacles.map((item) => item - 4).filter((item) => item > -30);
      if (obstacles[obstacles.length - 1] < 340) obstacles.push(680);
      pen.clearRect(0, 0, 640, 180);
      pen.fillStyle = '#8ea2ff';
      pen.fillRect(48, 132 - y, 28, 28);
      pen.fillStyle = '#3a3d4a';
      pen.fillRect(0, 162, 640, 2);
      pen.fillStyle = '#f2f2f4';
      for (const item of obstacles) {
        pen.fillRect(item, 134, 16, 28);
        if (item < 76 && item > 32 && y < 30) alive = false;
      }
      score.textContent = 'Score ' + Math.floor(tick / 8);
      if (alive) requestAnimationFrame(frame);
      else score.textContent += ' · click to try again';
    };
    window.addEventListener('keydown', (event) => {
      if (event.code === 'Space') { event.preventDefault(); jump(); }
    }, { signal: life });
    canvas.addEventListener('pointerdown', jump);
    requestAnimationFrame(frame);
  }
})();
