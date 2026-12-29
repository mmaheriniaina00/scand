import { useCallback, useState } from "react";

/** Runs async actions, and keeps whether one is pending and the last error to show. */
export function useTask() {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const fail = useCallback((reason: unknown) => setError(String(reason)), []);
  const clearError = useCallback(() => setError(""), []);

  /** Resolves to whether the action succeeded. */
  const run = useCallback(
    async (action: () => Promise<unknown>) => {
      setBusy(true);
      setError("");
      try {
        await action();
        return true;
      } catch (reason) {
        fail(reason);
        return false;
      } finally {
        setBusy(false);
      }
    },
    [fail],
  );

  return { busy, error, run, fail, clearError };
}
