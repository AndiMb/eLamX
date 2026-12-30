import { useSearchParams, useNavigate } from "react-router-dom";

const PARAM = "raw";

/** Whether the raw data is open is part of the address: the phone's own back
 *  gesture then closes it, as it closes everything else there. */
export function useRawDataOpen() {
  const [params, setParams] = useSearchParams();
  const navigate = useNavigate();
  const isOpen = params.has(PARAM);
  return {
    isOpen,
    open: () => {
      if (!isOpen) setParams((now) => new URLSearchParams([...now, [PARAM, "1"]]));
    },
    close: () => {
      if (!isOpen) return;
      // Back to the entry it was opened from; a page opened with the raw data
      // already showing has none, and just drops the parameter.
      if ((window.history.state as { idx?: number } | null)?.idx) navigate(-1);
      else {
        setParams(
          (now) => {
            now.delete(PARAM);
            return now;
          },
          { replace: true },
        );
      }
    },
  };
}
