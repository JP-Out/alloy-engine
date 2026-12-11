import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import type { ReleaseChannel } from "./contracts";

/** The channel is decided by the backend from the loaded configuration. A
 * failed read keeps the Stable presentation instead of guessing. */
export const loadReleaseChannel = () =>
  invoke<ReleaseChannel>("get_release_channel");

export function showsChannelBadge(channel: ReleaseChannel | null) {
  return channel === "development";
}

/** Name announced by the web document, matching the window title. */
export function channelTitle(channel: ReleaseChannel | null) {
  return channel === "development" ? "Alloy Engine Dev" : "Alloy Engine";
}

export function useReleaseChannel() {
  const [channel, setChannel] = useState<ReleaseChannel | null>(null);
  useEffect(() => {
    let active = true;
    loadReleaseChannel()
      .then((value) => {
        if (!active) return;
        setChannel(value);
        document.title = channelTitle(value);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, []);
  return channel;
}
