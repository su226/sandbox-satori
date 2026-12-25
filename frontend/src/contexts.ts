import { createContext, useContext, useEffect, useRef } from "react";
import type { Channel, DialogUser, Member } from "./types";
import { Connector as ConnectorObject } from "./events";
import { useLocation, useNavigate } from "react-router";

export interface Store<T> {
  sortedByName: T[];
  byId: Record<number, T>;
}

export function createStore<T>(sortedByName?: T[], byId?: Record<number, T>): Store<T> {
  return { sortedByName: sortedByName ?? [], byId: byId ?? {} };
}

export const EMPTY_STORE = createStore<never>();

export const Users = createContext<Store<DialogUser>>(EMPTY_STORE);
export const Members = createContext<Store<Member>>(EMPTY_STORE);
export const Channels = createContext<Store<Channel>>(EMPTY_STORE);
export const Connector = createContext<ConnectorObject | null>(null);

export function useConnector() {
  const connector = useContext(Connector);
  if (connector === null) {
    throw new Error("Connector not provided.");
  }
  const location = useLocation();
  const navigate = useNavigate();
  useEffect(() => {
    if (connector.status === "disconnected" && location.pathname !== "/") {
      navigate("/", {
        state: { back: location },
      });
    }
  }, [connector, location, navigate]);
  return connector;
}

function randomId() {
  return Math.random().toString(36).slice(2);
}

export function useFullFetch<T>(
  fetchFn: (connector: ConnectorObject) => Promise<T>,
  consumeFn: (data: T) => void,
  key: string | number,
  deps: unknown[],
) {
  const fetchId = useRef<string | null>(null);
  const fetchKey = useRef<string | number | null>(null);
  const connector = useConnector();
  useEffect(() => {
    const fetchOnce = () => {
      const currentId = randomId();
      fetchId.current = currentId;
      fetchFn(connector).then((data) => {
        if (fetchId.current === currentId && fetchKey.current === key) {
          consumeFn(data);
        }
      });
    };
    if (connector.status === "connected" && fetchKey.current !== key) {
      fetchOnce();
      fetchKey.current = key;
    }
    connector.on("connect", fetchOnce);
    return () => {
      connector.off("connect", fetchOnce);
    };
  }, [connector, fetchFn, consumeFn, key, deps]);
}
