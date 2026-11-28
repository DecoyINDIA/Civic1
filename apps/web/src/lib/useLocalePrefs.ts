"use client";

import { useEffect, useState } from "react";
import { getBundle, PAGE_COPY } from "@/lib/i18n";
import { DEFAULT_PREFS, loadPrefs, savePrefs, type A11yPrefs } from "@/lib/localStore";

export function useLocalePrefs() {
  const [prefs, setPrefs] = useState<A11yPrefs>(DEFAULT_PREFS);

  useEffect(() => {
    const sync = () => setPrefs(loadPrefs());
    sync();
    window.addEventListener("civic1-prefs-changed", sync);
    return () => window.removeEventListener("civic1-prefs-changed", sync);
  }, []);

  const updatePrefs = (patch: Partial<A11yPrefs>) => {
    const next = { ...prefs, ...patch };
    setPrefs(next);
    savePrefs(next);
  };

  return {
    prefs,
    updatePrefs,
    bundle: getBundle(prefs.locale),
    copy: PAGE_COPY[prefs.locale],
  };
}
