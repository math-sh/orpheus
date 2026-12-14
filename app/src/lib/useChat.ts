import { useCallback, useEffect, useRef, useState } from "react";
import { append, type Item } from "../store/chat";
import { api, type ChatCursor, type ChatSubagent } from "./ipc";

const EVERY = 700;

export interface Conversation {
  items: Item[];
  subagents: ChatSubagent[];
  /** Read at least once. */
  loaded: boolean;
  error: string;
  retry: () => void;
}

/**
 * Follows the transcript of an agent, or of one of its subagents, while
 * `active`. `onReset` says another session took its place. The component must
 * be keyed by the agent and subagent.
 */
export function useChat(id: string, subagent: string | null, active: boolean, onReset?: () => void): Conversation {
  const [state, setState] = useState({ items: [] as Item[], subagents: [] as ChatSubagent[], loaded: false, error: "" });
  const [attempt, setAttempt] = useState(0);
  const cursor = useRef<ChatCursor | null>(null);
  const reset = useRef(onReset);
  reset.current = onReset;

  useEffect(() => {
    if (!active) return;
    let stale = false;
    let timer: ReturnType<typeof setTimeout>;
    const poll = async () => {
      // A minimised window is not on screen either.
      if (document.hidden) {
        timer = setTimeout(poll, EVERY);
        return;
      }
      try {
        const chat = await api.chat(id, cursor.current, subagent);
        if (stale) return;
        cursor.current = chat.cursor;
        if (chat.reset) reset.current?.();
        setState((s) => {
          const items = append(chat.reset ? [] : s.items, chat.entries);
          const same = items === s.items && s.loaded && !s.error && JSON.stringify(s.subagents) === JSON.stringify(chat.subagents);
          // Nothing new: nothing to draw again.
          return same ? s : { items, subagents: chat.subagents, loaded: true, error: "" };
        });
      } catch (e) {
        if (!stale) setState((s) => ({ ...s, error: String(e) }));
      }
      if (!stale) timer = setTimeout(poll, EVERY);
    };
    void poll();
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [id, subagent, active, attempt]);

  const retry = useCallback(() => setAttempt((n) => n + 1), []);
  return { ...state, retry };
}
