(origin, x, y, action) => {
  // The video or audio under the page menu, run the way its own controls would.
  if (window.top !== window || location.origin !== origin) return false;
  let media = document.elementFromPoint(x, y);
  while (media && !(media instanceof HTMLMediaElement)) media = media.parentElement;
  if (!media) {
    media = [...document.querySelectorAll("video, audio")].find((each) => {
      const box = each.getBoundingClientRect();
      return x >= box.left && x <= box.right && y >= box.top && y <= box.bottom;
    });
  }
  if (!media) return false;
  switch (action) {
    case "play": media.play().catch(() => {}); break;
    case "pause": media.pause(); break;
    case "mute": media.muted = !media.muted; break;
    case "loop": media.loop = !media.loop; break;
    case "controls": media.controls = !media.controls; break;
    case "pip":
      if (document.pictureInPictureElement === media) document.exitPictureInPicture().catch(() => {});
      else if (media instanceof HTMLVideoElement) media.requestPictureInPicture().catch(() => {});
      break;
    default: return false;
  }
  return true;
}
