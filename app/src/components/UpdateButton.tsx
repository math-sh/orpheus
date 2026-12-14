import { Download } from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "../lib/ipc";
import { useApp } from "../store/app";

/** Shows up once a new release is downloaded. Agents keep running through it. */
export function UpdateButton() {
  const [version, setVersion] = useState<string | null>(null);
  const [installing, setInstalling] = useState(false);

  useEffect(() => {
    const listening = api.onUpdateReady(setVersion);
    // It may have been downloaded before this window was listening.
    void listening.then(() => api.updateReady()).then((ready) => ready && setVersion(ready));
    return () => void listening.then((stop) => stop());
  }, []);

  if (!version) return null;
  return (
    <button
      className="btn"
      style={{ width: "100%", justifyContent: "center", flex: "none" }}
      disabled={installing}
      title={`Orpheus ${version} is downloaded. Running agents are not stopped.`}
      onClick={() => {
        setInstalling(true);
        api.installUpdate().catch((e) => {
          setInstalling(false);
          useApp.getState().fail(e, "The update was not installed");
        });
      }}
    >
      <Download size={16} />
      {installing ? "Updating…" : `Restart to update to ${version}`}
    </button>
  );
}
