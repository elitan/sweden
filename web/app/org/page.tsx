// "/org" moved to "/regeringen"; keep old links working.
import { useEffect } from "react";
import { navigate } from "northstack";

export default function OrgRedirect() {
  useEffect(() => {
    navigate("/regeringen", { replace: true });
  }, []);
  return null;
}
