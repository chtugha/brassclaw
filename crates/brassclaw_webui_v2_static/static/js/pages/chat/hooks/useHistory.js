import { React } from "../../../lib/html.js";
import { fetchTimeline } from "../../../lib/api.js";
import { messagesFromTimeline } from "../lib/history-messages.js";

const PAGE_SIZE = 50;

export function useHistory(threadId, options = {}) {
  const { getPendingMessages, setPendingMessages } = options;
  const [state, setState] = React.useState({
    threadId,
    messages: [],
    nextCursor: null,
    isLoading: false,
  });
  // Each selection owns its requests, even when navigating A -> B -> A.
  // A late response or finally from an older selection must not write into
  // the current thread or release its in-flight guard.
  const ownerRef = React.useRef(null);
  if (!ownerRef.current || ownerRef.current.threadId !== threadId) {
    ownerRef.current = { threadId, active: true, loading: false, refresh: false };
  }
  const owner = ownerRef.current;
  const isCurrent = () => ownerRef.current === owner && owner.active;

  const loadHistory = React.useCallback(
    async function load(cursor) {
      if (!isCurrent()) return;
      if (!threadId) {
        setState({ threadId, messages: [], nextCursor: null, isLoading: false });
        return;
      }
      if (owner.loading) {
        // A terminal event during a page load needs a fresh latest window
        // after that load; dropping it can leave the final reply invisible.
        if (!cursor) owner.refresh = true;
        return;
      }
      owner.loading = true;
      setState((s) => ({ ...s, isLoading: true }));
      try {
        const data = await fetchTimeline({
          threadId,
          limit: PAGE_SIZE,
          cursor,
        });
        if (!isCurrent()) return;

        const pendingMessages = cursor ? [] : getPendingMessages?.() || [];
        const renderable = messagesFromTimeline(data.messages || [], pendingMessages);

        // RebornTimelineResponse.next_cursor === null means we reached
        // the start of the thread.
        if (!cursor) setPendingMessages?.([]);

        setState((prev) => {
          const merged = cursor
            ? mergePage(renderable, prev.messages)
            : renderable;
          return {
            threadId,
            messages: merged,
            nextCursor: data.next_cursor || null,
            isLoading: false,
          };
        });
      } catch (err) {
        if (!isCurrent()) return;
        setState((s) => ({ ...s, isLoading: false }));
        // Stay loud — surface to the SPA error boundary rather than
        // silently masking timeline outages.
        console.error("Failed to load timeline:", err);
      } finally {
        owner.loading = false;
        if (isCurrent() && owner.refresh) {
          owner.refresh = false;
          await load();
        }
      }
    },
    [owner, getPendingMessages, setPendingMessages],
  );

  React.useEffect(() => {
    owner.active = true;
    setState({
      threadId,
      messages: [],
      nextCursor: null,
      isLoading: Boolean(threadId),
    });
    if (threadId) loadHistory();
    return () => { owner.active = false; };
  }, [owner, loadHistory]);

  const visible = state.threadId === threadId
    ? state
    : { messages: [], nextCursor: null, isLoading: Boolean(threadId) };

  return {
    messages: visible.messages,
    hasMore: Boolean(visible.nextCursor),
    nextCursor: visible.nextCursor,
    isLoading: visible.isLoading,
    loadHistory,
    setMessages: (updater) =>
      isCurrent() && setState((s) => {
        const current = s.threadId === threadId ? s : {
          threadId, messages: [], nextCursor: null, isLoading: Boolean(threadId),
        };
        return { ...current, messages: typeof updater === "function"
          ? updater(current.messages) : updater };
      }),
  };
}

function mergePage(older, current) {
  const ids = new Set(current.map((m) => m.id));
  return [...older.filter((m) => !ids.has(m.id)), ...current];
}
