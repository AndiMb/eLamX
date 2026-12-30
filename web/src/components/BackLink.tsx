import { Link, useLocation } from "react-router-dom";
import { ArrowLeft } from "lucide-react";
import { useIsNarrow } from "../lib/useIsMobile";

// The way up from a page of the touch shell, which has no tree. A laminate's
// pages do without: their tabs and the bottom bar already lead everywhere a
// link back would, and it would cost a row above the first input.
export function BackLink({ to, label }: { to: string; label: string }) {
  const narrow = useIsNarrow();
  const { pathname } = useLocation();
  if (!narrow || pathname.startsWith("/laminates/")) return null;
  return (
    <Link to={to} className="back-link">
      <ArrowLeft size={16} strokeWidth={1.75} /> {label}
    </Link>
  );
}
