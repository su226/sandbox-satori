import { useMemo, type ReactNode } from "react";
import { Connector } from "../contexts";
import { Connector as ConnectorObject } from "../events";

export default function ConnectorProvider(props: { children: ReactNode }) {
  const connector = useMemo(() => new ConnectorObject(), []);
  return <Connector.Provider value={connector}>{props.children}</Connector.Provider>;
}
