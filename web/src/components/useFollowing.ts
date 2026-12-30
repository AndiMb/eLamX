import { useEffect, useRef, useState } from "react";

/** What came of `key`: the value of the last calculation that worked, and why the
 *  latest one did not. */
export interface Followed<T> {
  key: string | null;
  value: T | null;
  error: unknown;
}

/**
 * Follows a changing question as fast as it can be answered.
 *
 * One calculation at a time; when it is done, the newest question is next and
 * those in between are never asked. So something dragged keeps moving instead of
 * waiting for the end of the drag, and each answer is known to belong to its
 * `key`. `compute` is only called for a new key; null asks nothing.
 */
export function useFollowing<T>(key: string | null, compute: () => Promise<T>): Followed<T> {
  const [followed, setFollowed] = useState<Followed<T>>({ key: null, value: null, error: null });
  const latest = useRef({ key, compute });
  const running = useRef(false);
  /** The question last answered: asked again after a pause it is not worked out again. */
  const answered = useRef<string | null>(null);

  useEffect(() => {
    latest.current = { key, compute };
  });

  const mounted = useRef(false);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  useEffect(() => {
    if (running.current || key === null || key === answered.current) return;
    running.current = true;
    void (async () => {
      let done: string | null = null;
      while (mounted.current && latest.current.key !== null && latest.current.key !== done && latest.current.key !== answered.current) {
        const asked = latest.current;
        done = asked.key;
        try {
          const value = await asked.compute();
          answered.current = asked.key;
          if (mounted.current) setFollowed({ key: asked.key, value, error: null });
        } catch (error) {
          answered.current = null;
          if (mounted.current) setFollowed((before) => ({ ...before, key: asked.key, error }));
        }
      }
      running.current = false;
    })();
  }, [key]);

  return followed;
}
