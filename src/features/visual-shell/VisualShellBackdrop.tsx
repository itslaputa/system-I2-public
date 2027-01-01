import { Match, Switch, createMemo } from "solid-js";
import {
  activeVisualShellId,
  getVisualShell,
} from "./visualShellRegistry";

function VisualShellBackdrop() {
  const media = createMemo(() => getVisualShell(activeVisualShellId()).media);
  const videoMedia = createMemo(() => {
    const currentMedia = media();
    return currentMedia?.kind === "video" ? currentMedia : null;
  });
  const imageMedia = createMemo(() => {
    const currentMedia = media();
    return currentMedia?.kind === "image" ? currentMedia : null;
  });

  return (
    <div class="visual-shell-backdrop" aria-hidden="true">
      <Switch>
        <Match when={videoMedia()}>
          {(media) => (
            <video
              class="visual-shell-backdrop-media"
              src={media().src}
              poster={media().poster}
              autoplay
              muted
              loop
              playsinline
            />
          )}
        </Match>
        <Match when={imageMedia()}>
          {(media) => (
            <img
              class="visual-shell-backdrop-media"
              src={media().src}
              alt={media().alt ?? ""}
              draggable={false}
            />
          )}
        </Match>
      </Switch>
    </div>
  );
}

export default VisualShellBackdrop;
