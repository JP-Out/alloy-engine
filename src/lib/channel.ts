import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import type { ReleaseChannel } from "./contracts";

/** Identity of the running build as the page knows it. `pending` and
 * `unavailable` are explicit: the page never assumes Stable without the
 * backend saying so (review of PR #10). */
export type ChannelState = ReleaseChannel | "pending" | "unavailable";

declare global {
  interface Window {
    __ALLOY_RELEASE_CHANNEL__?: unknown;
  }
}

export function parseChannel(value: unknown): ReleaseChannel | null {
  return value === "stable" || value === "development" ? value : null;
}

/** Fallback when the init script did not run. */
export const loadReleaseChannel = () =>
  invoke<ReleaseChannel>("get_release_channel");

export interface ChannelBadge {
  text: string;
  title: "Canal de desenvolvimento" | "Canal não identificado";
  tone: "development" | "unknown";
}

export function channelBadge(state: ChannelState): ChannelBadge | null {
  switch (state) {
    case "stable":
      return null;
    case "development":
      return {
        text: "DEV",
        title: "Canal de desenvolvimento",
        tone: "development",
      };
    default:
      return { text: "?", title: "Canal não identificado", tone: "unknown" };
  }
}

/** Name announced by the web document, matching the window title. */
export function channelTitle(state: ChannelState) {
  switch (state) {
    case "stable":
      return "Alloy Engine";
    case "development":
      return "Alloy Engine Dev";
    default:
      return "Alloy Engine · canal não identificado";
  }
}

export function initialChannel(): ChannelState {
  const injected =
    typeof window === "undefined"
      ? null
      : parseChannel(window.__ALLOY_RELEASE_CHANNEL__);
  return injected ?? "pending";
}

export function useReleaseChannel() {
  const [channel, setChannel] = useState<ChannelState>(initialChannel);
  useEffect(() => {
    if (channel !== "pending") return;
    let active = true;
    loadReleaseChannel()
      .then((value) => {
        if (active) setChannel(parseChannel(value) ?? "unavailable");
      })
      .catch(() => {
        if (active) setChannel("unavailable");
      });
    return () => {
      active = false;
    };
  }, [channel]);
  useEffect(() => {
    document.title = channelTitle(channel);
  }, [channel]);
  return channel;
}
